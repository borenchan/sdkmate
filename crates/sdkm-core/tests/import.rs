// import 集成测试：三种导入方式 + 拒绝路径 + Link 生命周期（list/switch/uninstall）
//
// 参照 uninstall.rs 粒度：SDKM_HOME 注入临时 home + mock env + in-process。
// 串行执行（SDKM_HOME 是全局环境变量，set_var 需串行避免竞态）。

use anyhow::Result;
use sdkm_core::config::{NetworkConfig, SdkConfig, SdkmConfig};
use sdkm_core::env::{EnvAction, EnvOperation};
use sdkm_core::import::ImportMode;
use sdkm_core::manager::SdkManager;
use sdkm_core::report::null_sink;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::{
    Mutex, MutexGuard,
    atomic::{AtomicU64, Ordering},
};

// 串行锁：env::set_var("SDKM_HOME") 是全局状态，多线程并行会竞态
static LOCK: Mutex<()> = Mutex::new(());
static COUNTER: AtomicU64 = AtomicU64::new(0);

struct MockEnv;

impl EnvOperation for MockEnv {
    fn set_sdk_envs(&self, _envs: &HashMap<String, String>) -> Result<Vec<EnvAction>> {
        Ok(Vec::new())
    }
    fn add_sdk_path(&self, _sdk_path: &str) -> Result<Vec<EnvAction>> {
        Ok(Vec::new())
    }
    fn get_path(&self) -> Result<String> {
        Ok(String::new())
    }
    fn remove_sdk_path(&self, _sdk_path: &str) -> Result<Vec<EnvAction>> {
        Ok(Vec::new())
    }
    fn get_env_value(&self, _key: &str) -> Result<Option<String>> {
        Ok(None)
    }
    fn unset_sdk_env(&self, _key: &str) -> Result<Vec<EnvAction>> {
        Ok(Vec::new())
    }
    fn restore_sdk_envs(&self, _old_envs: &HashMap<String, Option<String>>) -> Result<Vec<EnvAction>> {
        Ok(Vec::new())
    }
}

/// 测试环境：持有串行锁 + 临时 home，Drop 时恢复 SDKM_HOME 并清理临时目录。
/// Link 测试可能在 store 里留下指向 temp 外的链接，清理用不跟随链接的删除，防误删外部目录。
struct TestEnv {
    temp: PathBuf,
    _lock: MutexGuard<'static, ()>,
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        unsafe {
            env::remove_var("SDKM_HOME");
        }
        remove_tree_nofollow(&self.temp);
    }
}

/// 不跟随链接的目录树删除（链接条目只删链接本身）
fn remove_tree_nofollow(dir: &Path) {
    let Ok(meta) = fs::symlink_metadata(dir) else {
        return;
    };
    if meta.file_type().is_symlink() {
        let _ = fs::remove_file(dir).or_else(|_| fs::remove_dir(dir));
        return;
    }
    if meta.is_dir() {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                remove_tree_nofollow(&entry.path());
            }
        }
        let _ = fs::remove_dir(dir);
    } else {
        let _ = fs::remove_file(dir);
    }
}

/// 建临时 home 并注入 SDKM_HOME，预建 store/links 目录，写出 config.toml
fn setup(config: &SdkmConfig) -> TestEnv {
    let lock = LOCK.lock().unwrap();
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = env::temp_dir().join(format!("sdkm_import_{}_{}", process::id(), id));
    remove_tree_nofollow(&temp);
    fs::create_dir_all(temp.join("store")).unwrap();
    fs::create_dir_all(temp.join("links")).unwrap();
    fs::write(temp.join("config.toml"), toml::to_string(config).unwrap()).unwrap();
    let temp_str = temp.to_str().unwrap().to_string();
    unsafe {
        env::set_var("SDKM_HOME", &temp_str);
    }
    TestEnv { temp, _lock: lock }
}

/// 构造 java SdkConfig（本地 switch-only 自定义形态即可覆盖导入路径）
fn java_sdk() -> SdkConfig {
    SdkConfig {
        name: "java".to_string(),
        version_url: None,
        version_fallback_url: None,
        download_url: Some("http://fake/java".to_string()),
        download_fallback_url: None,
        current_version: None,
        bin_dir: Some("bin".to_string()),
        extra_vars: HashMap::new(),
        extra_paths: Vec::new(),
        os_style: None,
        arch_style: None,
        add_to_path: None,
    }
}

fn base_config() -> SdkmConfig {
    SdkmConfig {
        log_level: "info".to_string(),
        symlink_dir: None,
        env_file: None,
        network: NetworkConfig::default(),
        sdks: vec![java_sdk()],
    }
}

fn make_manager(config: SdkmConfig) -> SdkManager {
    SdkManager {
        config,
        env_operation: Box::new(MockEnv),
        sink: null_sink(),
    }
}

/// 在 temp 下造一个"外部 SDK 版本目录"：bin/java.cmd + lib/tool.jar + README
fn make_source(env: &TestEnv, name: &str) -> PathBuf {
    let src = env.temp.join("external").join(name);
    fs::create_dir_all(src.join("bin")).unwrap();
    fs::create_dir_all(src.join("lib")).unwrap();
    fs::write(src.join("bin").join("java.cmd"), "@echo off\r\necho java").unwrap();
    fs::write(src.join("lib").join("tool.jar"), b"fake jar bytes").unwrap();
    fs::write(src.join("README"), "readme").unwrap();
    src
}

fn store_slot(env: &TestEnv, ver: &str) -> PathBuf {
    env.temp.join("store").join("java").join(ver)
}

/// 断言槽位内容与 make_source 一致（真实目录形态）
fn assert_slot_complete(slot: &Path) {
    assert!(slot.join("bin").join("java.cmd").is_file(), "bin/java.cmd missing");
    assert!(slot.join("lib").join("tool.jar").is_file(), "lib/tool.jar missing");
    assert!(slot.join("README").is_file(), "README missing");
}

fn run_import(manager: &SdkManager, src: &Path, ver: &str, mode: ImportMode) -> Result<()> {
    let sdk = manager.match_valid_sdk("java").unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(manager.import_local_version_async(&sdk, src, ver, mode))
}

/// 尝试建目录软链；无权限（非开发者模式 Windows）返回 false，测试自行跳过
fn try_dir_symlink(target: &Path, link: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::symlink_dir;
        symlink_dir(target, link).is_ok()
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink(target, link).is_ok()
    }
}

// ── Copy ─────────────────────────────────────────────────────────

/// Copy：目标完整、源保留、list 视为普通版本（无 link 标记）
#[test]
fn copy_imports_and_keeps_source() {
    let env = setup(&base_config());
    let src = make_source(&env, "jdk-21");
    let manager = make_manager(base_config());
    run_import(&manager, &src, "21.0.1", ImportMode::Copy).unwrap();

    let slot = store_slot(&env, "21.0.1");
    assert_slot_complete(&slot);
    assert!(src.join("README").is_file(), "copy must keep source");
    assert!(
        fs::symlink_metadata(&slot).unwrap().file_type().is_dir(),
        "copy slot must be a real dir"
    );

    let items = manager
        .list_local_sdk_versions(&manager.match_valid_sdk("java").unwrap())
        .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].sdk_version, "21.0.1");
    assert!(items[0].link_target.is_none());
    assert!(!items[0].is_broken);
}

// ── Move ─────────────────────────────────────────────────────────

/// Move：目标完整、源目录被删除
#[test]
fn move_imports_and_removes_source() {
    let env = setup(&base_config());
    let src = make_source(&env, "jdk-17");
    let manager = make_manager(base_config());
    run_import(&manager, &src, "17.0.2", ImportMode::Move).unwrap();

    assert_slot_complete(&store_slot(&env, "17.0.2"));
    assert!(!src.exists(), "move must remove source");
}

// ── Link ─────────────────────────────────────────────────────────

/// Link：槽位是链接（symlink/junction 均可）、list 标记 link_target、源保留；
/// uninstall 只删链接，源不动
#[test]
fn link_import_list_and_unlink() {
    let env = setup(&base_config());
    let src = make_source(&env, "ext-jdk");
    let mut manager = make_manager(base_config());
    run_import(&manager, &src, "ext-21", ImportMode::Link).unwrap();

    let slot = store_slot(&env, "ext-21");
    assert!(
        fs::symlink_metadata(&slot).unwrap().file_type().is_symlink(),
        "link slot must be a reparse entry"
    );
    assert_slot_complete(&slot); // 穿透可见内容

    let sdk = manager.match_valid_sdk("java").unwrap();
    let items = manager.list_local_sdk_versions(&sdk).unwrap();
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert!(item.link_target.is_some(), "list must mark link target");
    assert!(!item.is_broken);
    let target = item.link_target.as_ref().unwrap();
    assert!(
        target.join("README").is_file(),
        "link target should resolve to source: {}",
        target.display()
    );

    // resolve_uninstall_target 应带 link_target（前端确认文案依据）
    let resolved = manager.resolve_uninstall_target(&sdk, "ext-21").unwrap();
    assert!(resolved.link_target.is_some());

    manager.uninstall_sdk(&sdk, "ext-21").unwrap();
    assert!(fs::symlink_metadata(&slot).is_err(), "unlink must remove slot");
    assert!(src.join("README").is_file(), "unlink must keep external install");
    assert!(src.join("bin").join("java.cmd").is_file());
}

/// Link 版本可正常 switch（links/java 指向 store 槽位，PATH/env 全链路统一）
#[test]
fn link_version_switchable() {
    let env = setup(&base_config());
    let src = make_source(&env, "ext-jdk2");
    let mut manager = make_manager(base_config());
    run_import(&manager, &src, "ext-22", ImportMode::Link).unwrap();

    let sdk = manager.match_valid_sdk("java").unwrap();
    match manager.switch_sdk_to_version(&sdk, "ext-22") {
        Ok(()) => {}
        // switch 的 links/ 建链走既有 symlink 机制（需开发者模式/管理员）；
        // 本机无特权时验证拒绝语义即可，Link 导入本身已由 junction 回退覆盖
        Err(e) if format!("{e:#}").contains("1314") || format!("{e:#}").contains("特权") => {
            eprintln!("skip switch assertion: no symlink privilege on this machine");
            return;
        }
        Err(e) => panic!("switch to linked version failed: {e:#}"),
    }
    let links_java = env.temp.join("links").join("java");
    assert!(
        links_java.join("bin").join("java.cmd").is_file(),
        "switch must expose bin via links"
    );
}

/// broken link：源被删后仍可列出（is_broken）、不可 switch/resolve、可卸载清除记录
#[test]
fn broken_link_listed_not_switchable_unlinkable() {
    let env = setup(&base_config());
    let src = make_source(&env, "gone-jdk");
    let mut manager = make_manager(base_config());
    run_import(&manager, &src, "gone-1", ImportMode::Link).unwrap();
    remove_tree_nofollow(&src);

    let sdk = manager.match_valid_sdk("java").unwrap();
    let items = manager.list_local_sdk_versions(&sdk).unwrap();
    assert_eq!(items.len(), 1, "broken link must still be listed");
    assert!(items[0].is_broken);
    assert!(items[0].link_target.is_some());

    assert!(
        manager.switch_sdk_to_version(&sdk, "gone-1").is_err(),
        "broken link must not switch"
    );
    assert!(
        manager.resolve_installed_version(&sdk, "gone-1").is_err(),
        "broken link must not resolve"
    );

    manager.uninstall_sdk(&sdk, "gone-1").unwrap();
    assert!(fs::symlink_metadata(store_slot(&env, "gone-1")).is_err());
}

// ── 拒绝路径 ─────────────────────────────────────────────────────

/// 非法版本名（路径穿越 / 隐藏名 / 空）一律拒绝，且不留任何目录
#[test]
fn invalid_version_names_rejected() {
    let env = setup(&base_config());
    let src = make_source(&env, "jdk-x");
    let manager = make_manager(base_config());
    for bad in ["", "  ", "../evil", "a/b", "a\\b", ".hidden", ".", ".."] {
        assert!(
            run_import(&manager, &src, bad, ImportMode::Copy).is_err(),
            "version `{bad}` must be rejected"
        );
    }
    assert!(src.join("README").is_file());
    let java_store = env.temp.join("store").join("java");
    assert!(!java_store.exists() || fs::read_dir(&java_store).unwrap().next().is_none());
}

/// 目标槽位已存在（真实目录 / 断链）都拒绝，不覆盖
#[test]
fn duplicate_target_rejected() {
    let env = setup(&base_config());
    let src = make_source(&env, "jdk-dup");
    let manager = make_manager(base_config());
    let slot = store_slot(&env, "dup");
    fs::create_dir_all(&slot).unwrap();
    fs::write(slot.join("marker"), "existing").unwrap();

    assert!(run_import(&manager, &src, "dup", ImportMode::Copy).is_err());
    assert!(run_import(&manager, &src, "dup", ImportMode::Link).is_err());
    assert_eq!(
        fs::read_to_string(slot.join("marker")).unwrap(),
        "existing",
        "existing slot untouched"
    );

    // 断链槽位也算占用
    let broken_slot = store_slot(&env, "dup-broken");
    if try_dir_symlink(&env.temp.join("no-such-dir"), &broken_slot) {
        assert!(run_import(&manager, &src, "dup-broken", ImportMode::Copy).is_err());
        assert!(fs::symlink_metadata(&broken_slot).is_ok(), "broken slot untouched");
    }
}

/// 源在 store 内（已托管版本）拒绝再导入
#[test]
fn source_inside_store_rejected() {
    let env = setup(&base_config());
    let src = make_source(&env, "jdk-in");
    let manager = make_manager(base_config());
    run_import(&manager, &src, "managed", ImportMode::Copy).unwrap();
    let managed = store_slot(&env, "managed");
    assert!(run_import(&manager, &managed, "again", ImportMode::Copy).is_err());
    assert!(run_import(&manager, &managed, "again-link", ImportMode::Link).is_err());
}

/// 目标在源内（把 store 父目录当版本目录）拒绝：防自我复制死循环
#[test]
fn target_inside_source_rejected() {
    let env = setup(&base_config());
    let manager = make_manager(base_config());
    // temp 本身包含 store/java/<ver>：把它当源必拒
    assert!(run_import(&manager, &env.temp, "self", ImportMode::Copy).is_err());
    assert!(run_import(&manager, &env.temp, "self-m", ImportMode::Move).is_err());
    assert!(env.temp.join("config.toml").is_file(), "temp home untouched");
}

/// Copy/Move 拒绝链接源（提示改用 Link）；Link 接受链接源并解析到真实目标
#[test]
fn link_source_only_allowed_for_link_mode() {
    let env = setup(&base_config());
    let real = make_source(&env, "real-jdk");
    let alias = env.temp.join("external").join("alias");
    if !try_dir_symlink(&real, &alias) {
        eprintln!("skip: no symlink privilege on this machine");
        return;
    }
    let manager = make_manager(base_config());
    assert!(run_import(&manager, &alias, "via-copy", ImportMode::Copy).is_err());
    assert!(run_import(&manager, &alias, "via-move", ImportMode::Move).is_err());
    assert!(real.join("README").is_file(), "rejected modes must keep source");

    run_import(&manager, &alias, "via-link", ImportMode::Link).unwrap();
    let sdk = manager.match_valid_sdk("java").unwrap();
    let items = manager.list_local_sdk_versions(&sdk).unwrap();
    let item = items.iter().find(|v| v.sdk_version == "via-link").unwrap();
    let target = item.link_target.as_ref().unwrap();
    assert!(target.join("README").is_file(), "link must resolve through alias to real dir");
}

/// Move 拒绝危险源：盘符根 / 系统目录（不可恢复的删源必须硬挡）
#[test]
fn move_rejects_dangerous_sources() {
    let env = setup(&base_config());
    let manager = make_manager(base_config());
    #[cfg(windows)]
    {
        let windir = env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
        assert!(run_import(&manager, Path::new(r"C:\"), "root", ImportMode::Move).is_err());
        assert!(run_import(&manager, Path::new(&windir), "sys", ImportMode::Move).is_err());
    }
    #[cfg(unix)]
    {
        assert!(run_import(&manager, Path::new("/"), "root", ImportMode::Move).is_err());
        assert!(run_import(&manager, Path::new("/usr"), "sys", ImportMode::Move).is_err());
    }
    assert!(env.temp.join("config.toml").is_file());
}

/// 源不存在 / 未注册 SDK 拒绝
#[test]
fn missing_source_and_unregistered_sdk_rejected() {
    let env = setup(&base_config());
    let manager = make_manager(base_config());
    let missing = env.temp.join("no-such-source");
    assert!(run_import(&manager, &missing, "v1", ImportMode::Copy).is_err());

    let src = make_source(&env, "jdk-unreg");
    let sdk = manager.match_valid_sdk("definitely-not-registered");
    assert!(sdk.is_err(), "unregistered sdk must not resolve");
    assert!(src.join("README").is_file());
}

// ── 复制健壮性 ───────────────────────────────────────────────────

/// 源内含目录软链（含指向祖先的环）：Copy 不死循环，链接按原样重建（有权限时）
#[test]
fn copy_with_symlinks_no_recursion_loop() {
    let env = setup(&base_config());
    let src = make_source(&env, "jdk-links");
    let loop_link = src.join("lib").join("loop");
    if !try_dir_symlink(&src, &loop_link) {
        eprintln!("skip: no symlink privilege on this machine");
        return;
    }
    let manager = make_manager(base_config());
    run_import(&manager, &src, "with-links", ImportMode::Copy).unwrap();
    let slot = store_slot(&env, "with-links");
    assert_slot_complete(&slot);
    assert!(
        fs::symlink_metadata(slot.join("lib").join("loop"))
            .unwrap()
            .file_type()
            .is_symlink(),
        "symlink must be recreated as link, not expanded"
    );
}

/// 成功路径不残留 staging 目录（失败回滚由 import_dir_staged 统一清理，此处验证正常收尾）
#[test]
fn no_staging_residue_after_import() {
    let env = setup(&base_config());
    let src = make_source(&env, "jdk-clean");
    let manager = make_manager(base_config());
    run_import(&manager, &src, "clean", ImportMode::Copy).unwrap();
    run_import(&manager, &src, "clean-mv", ImportMode::Move).unwrap();
    let java_store = env.temp.join("store").join("java");
    for entry in fs::read_dir(&java_store).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        assert!(!name.starts_with(".import-"), "staging residue: {name}");
    }
}
