//! core 消息 i18n：编译期双语文案表（zh/en 同文件对照，编译器强制同步）
//!
//! 边界约定（issue #53 收窄版）：
//! - 语言由前端装配时经 [`EventSink::locale`] 声明（GUI 传 gui.toml 偏好，CLI 恒英文），
//!   core 不做 OS 语言探测、不引入全局状态、不新增 config 键。
//! - 每条消息一个函数，返回 [`Msg`]；调用点 `msg::xxx(args).at(sink.locale())` 渲染。
//!   英文文案与历史输出逐字节一致（CLI 金样依赖），中文为对照翻译。
//! - 翻译只发生在 core 产出侧；前端禁止按关键字匹配翻译 core 文本（见 development-notes）。
//! - 第三方错误原文（IO/HTTP/reqwest）不翻译，作为参数原样嵌入。
//! - CLI 专属路径（use_cmd / shell env 诊断 / doctor 文本报告 / clap help）不在本表内。

mod config;
mod env;
mod init;
mod install;
mod manager;
mod network;
mod self_cmd;
mod shell;
mod version;

pub use config::*;
pub use env::*;
pub use init::*;
pub use install::*;
pub use manager::*;
pub use network::*;
pub use self_cmd::*;
pub use shell::*;
pub use version::*;

/// 消息语言（Copy 值，随 sink 传递，无全局状态）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Locale {
    #[default]
    En,
    Zh,
}

/// 双语文案对：en 与历史输出逐字节一致，zh 为对照翻译
#[derive(Debug, Clone)]
pub struct Msg {
    pub en: String,
    pub zh: String,
}

impl Msg {
    /// 按语言渲染成最终字符串
    pub fn at(self, locale: Locale) -> String {
        match locale {
            Locale::En => self.en,
            Locale::Zh => self.zh,
        }
    }
}

/// 无参双语消息
pub(crate) fn msg(en: &str, zh: &str) -> Msg {
    Msg {
        en: en.to_string(),
        zh: zh.to_string(),
    }
}

thread_local! {
    /// 无 sink 可用的自由函数（config 读写 / 快照 / 项目配置）的错误语言上下文。
    /// 由 [`with_locale`] 在操作边界设置；未设置时默认英文（CLI 与测试路径零改动）。
    static CONTEXT_LOCALE: std::cell::Cell<Locale> = const { std::cell::Cell::new(Locale::En) };
}

/// 当前线程的语言上下文（仅供无 sink 的自由函数取错误文案语言）
pub fn context_locale() -> Locale {
    CONTEXT_LOCALE.get()
}

/// 在指定语言上下文中执行闭包（同步段有效；跨 spawn_blocking 需在新线程内重新包裹）
pub fn with_locale<R>(locale: Locale, f: impl FnOnce() -> R) -> R {
    struct Reset(Option<Locale>);
    impl Drop for Reset {
        fn drop(&mut self) {
            if let Some(prev) = self.0 {
                CONTEXT_LOCALE.set(prev);
            }
        }
    }
    let prev = CONTEXT_LOCALE.replace(locale);
    let _reset = Reset(Some(prev));
    f()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{CoreEvent, EventSink, ProgressHandle, ProgressKind, err, lctx};
    use std::sync::{Arc, Mutex};

    #[test]
    fn msg_renders_per_locale() {
        let m = msg("hello", "你好");
        assert_eq!(m.clone().at(Locale::En), "hello");
        assert_eq!(m.at(Locale::Zh), "你好");
    }

    #[test]
    fn with_locale_sets_and_restores_context() {
        assert_eq!(context_locale(), Locale::En);
        with_locale(Locale::Zh, || {
            assert_eq!(context_locale(), Locale::Zh);
            with_locale(Locale::En, || assert_eq!(context_locale(), Locale::En));
            assert_eq!(context_locale(), Locale::Zh);
        });
        assert_eq!(context_locale(), Locale::En);
    }

    #[test]
    fn lctx_localizes_both_result_and_option() {
        let io_err: Result<(), std::io::Error> = Err(std::io::Error::other("disk on fire"));
        let e = lctx(io_err, msg("read failed", "读取失败"), Locale::Zh).unwrap_err();
        assert!(format!("{e:#}").contains("读取失败"));
        assert!(format!("{e:#}").contains("disk on fire"));
        let none: Option<u32> = None;
        let e = lctx(none, msg("missing", "缺失"), Locale::Zh).unwrap_err();
        assert_eq!(format!("{e}"), "缺失");
        assert_eq!(format!("{}", err(msg("boom", "炸了"), Locale::En)), "boom");
    }

    struct CollectSink {
        locale: Locale,
        events: Mutex<Vec<CoreEvent>>,
    }

    impl EventSink for CollectSink {
        fn emit(&self, ev: CoreEvent) {
            self.events.lock().expect("collect sink lock").push(ev);
        }
        fn progress(&self, _kind: ProgressKind, _title: String) -> Box<dyn ProgressHandle> {
            Box::new(crate::report::NullProgress)
        }
        fn locale(&self) -> Locale {
            self.locale
        }
    }

    #[test]
    fn sink_convenience_renders_declared_locale() {
        let sink = CollectSink {
            locale: Locale::Zh,
            events: Mutex::new(Vec::new()),
        };
        sink.warning_msg(msg("slow mirror", "镜像较慢"));
        sink.info_msg(msg("slow mirror", "镜像较慢"));
        let events = sink.events.lock().expect("collect sink lock");
        assert!(matches!(&events[0], CoreEvent::Warning(s) if s == "镜像较慢"));
        assert!(matches!(&events[1], CoreEvent::Info(s) if s == "镜像较慢"));
        let arc: Arc<dyn EventSink> = Arc::new(CollectSink {
            locale: Locale::En,
            events: Mutex::new(Vec::new()),
        });
        assert_eq!(arc.locale(), Locale::En);
    }

    #[test]
    fn migrated_en_messages_match_historical_strings() {
        assert_eq!(
            unregistered_sdk_check("java").at(Locale::En),
            "Unregistered SDK:`java` please check config!"
        );
        assert_eq!(
            version_not_found_suggest("13", "v14.16.0").at(Locale::En),
            "version '13' not found in available versions, did you mean 'v14.16.0'?"
        );
        assert_eq!(
            switch_success("node", "v18.12.0").at(Locale::En),
            "switch sdk `node` to version `v18.12.0` success!"
        );
        assert_eq!(
            uninstall_success("go", "1.26.8").at(Locale::En),
            "uninstall `go` version `1.26.8` success!"
        );
        assert_eq!(write_rolling_back().at(Locale::En), "Failed to write config, rolling back...");
    }
}
