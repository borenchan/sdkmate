// 导入本地版本目录：三种方式把用户已有的 SDK 目录纳入版本管理
//
// - Copy：复制进 store（源目录保留，非破坏性）
// - Move：移动进 store（同卷 rename；跨卷 copy+delete，删除前复核目标完整性）
// - Link：store 槽位放软链/junction 指向源目录（零拷贝；uninstall 只删链接，源目录不动）。
//   前端默认方式（2026-12-08 用户裁定，mise/vfox 哲学）；mode 由调用端显式传入，core 无默认
//
// 三种方式产物都落在 store/<sdk>/<version>，switch/PATH/env 全链路统一；Link 版本的
// 生命周期归外部（源目录被移走/删除后显示 broken，仍可卸载清除记录）。
// 复制/移动统一先落 staging 再 rename 就位：目标槽位要么完整要么不存在，失败只清理
// staging，不触碰已存在目标（吸取 mise：目标存在性检查与写入之间的竞态会误删用户数据）。
// 复制不跟随任何链接（mise 教训：copy 跟随软链会展开甚至死循环）；目录内部布局不改动，
// bin_dir 不可见只发软警告（同 install Phase 9b）。

use crate::install::extractor::locate_bin_dir;
use crate::manager::SdkManager;
use crate::report::ProgressKind;
use crate::runtime::run_blocking;
use anyhow::{Context, Result, bail};
use sdkm_util::path::{get_installed_sdks_dir, strip_verbatim};
use sdkm_util::sdk::SdkId;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use tracing::{info, instrument};

/// 导入方式（调用端确认后传入；core 不做交互）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    /// 复制到 store，源目录保留
    Copy,
    /// 移动到 store，源目录删除（破坏性，调用端负责确认）
    Move,
    /// store 槽位软链指向源目录，零拷贝；卸载只删链接
    Link,
}

/// staging 目录名计数器：同进程内多次导入不冲突（目标名 + pid + 进程内序号）
static STAGING_SEQ: AtomicU64 = AtomicU64::new(0);

impl SdkManager {
    /// 导入本地版本目录（async：复制/移动走阻塞线程池；Link 毫秒级内联）。
    ///
    /// - 版本名直接成为 store 目录名：挡路径穿越与隐藏名；目标已存在（含断链）拒绝
    /// - Copy/Move 源必须是真实目录（软链源请改用 Link）；Link 接受真实目录或指向目录的链接
    /// - 源与 store 互相包含一律拒绝（防自吞/防把 store 链进自己）
    /// - 进度：Copy/Move 按文件计数（总数预扫描），支持取消（取消即回滚 staging）
    #[instrument(skip(self), err(Debug), fields(sdk = %sdk, version, src = %src_dir.display(), mode = ?mode))]
    pub async fn import_local_version_async(
        &self,
        sdk: &SdkId,
        src_dir: &Path,
        version: &str,
        mode: ImportMode,
    ) -> Result<()> {
        // SDK 必须已注册（与 switch/install 同门槛）
        let bin_dir = self.config.find_sdk_ok(sdk)?.bin_dir.clone();
        let version = validate_import_version(version)?;
        let target_dir = get_installed_sdks_dir()?.join(sdk.to_string()).join(version);
        let source = inspect_import_source(src_dir, mode)?;
        // 目标唯一性：symlink_metadata 不跟随，断链槽位也算已占用
        if fs::symlink_metadata(&target_dir).is_ok() {
            bail!(
                "`{}` version `{}` already exists at `{}`; choose another version name or uninstall it first",
                sdk,
                version,
                target_dir.display()
            );
        }
        check_import_overlap(&source.canonical, &target_dir)?;
        if mode == ImportMode::Move {
            check_move_source_safety(&source.canonical)?;
        }

        let verb = match mode {
            ImportMode::Copy => "copying",
            ImportMode::Move => "moving",
            ImportMode::Link => "linking",
        };
        // 展示用路径剥 `\\?\` verbatim 前缀（canonicalize 产物，用户看着像乱码）
        let source_display = strip_verbatim(source.canonical.clone());
        self.sink.info(format!(
            "importing `{}` `{}` from `{}` ({verb})...",
            sdk,
            version,
            source_display.display()
        ));

        match mode {
            ImportMode::Link => {
                create_import_link(&source.canonical, &target_dir)?;
            }
            ImportMode::Copy | ImportMode::Move => {
                let pb = self
                    .sink
                    .progress(ProgressKind::Import, format!("Importing {} {}...", sdk, version));
                let src = source.canonical.clone();
                let dst = target_dir.clone();
                let delete_source = mode == ImportMode::Move;
                let (res, pb) = run_blocking(move || {
                    let r = import_dir_staged(&src, &dst, delete_source, pb.as_ref());
                    (r, pb)
                })
                .await?;
                res?;
                pb.finish_with_message(format!("✅ Imported {} {}", sdk, version));
            }
        }

        self.warn_bin_dir_layout(sdk, &target_dir, bin_dir.as_deref());
        let done = match mode {
            ImportMode::Link => format!(
                "linked `{}` version `{}` → `{}` (external install; uninstall removes only the link)",
                sdk,
                version,
                source_display.display()
            ),
            ImportMode::Move => format!("imported `{}` version `{}` to store (source removed)", sdk, version),
            ImportMode::Copy => format!("imported `{}` version `{}` to store (source kept)", sdk, version),
        };
        info!(target = %target_dir.display(), ?mode, "local version imported");
        self.sink.success(done);
        Ok(())
    }

    /// bin_dir 布局软警告：与 install Phase 9b / 原 import 同口径，只提示不阻断
    fn warn_bin_dir_layout(&self, sdk: &SdkId, target_dir: &Path, bin_dir: Option<&str>) {
        let Some(d) = bin_dir else {
            return;
        };
        if target_dir.join(d).is_dir() {
            return;
        }
        match locate_bin_dir(target_dir, d) {
            // 前缀 "bin dir mismatch for `<sdk>`" 与 install Phase 9b 同口径（GUI 解析锚点）
            Some(rel) => self.sink.warning(format!(
                "bin dir mismatch for `{}`: '{}' not at version root (found at '{}') — fix: sdkm config set sdk.{}.bin_dir {}",
                sdk,
                d,
                rel.display(),
                sdk,
                rel.display()
            )),
            None => self.sink.warning(format!(
                "bin dir mismatch for `{}`: '{}' not found in '{}' — unexpected layout, SDK may be unusable",
                sdk,
                d,
                target_dir.display()
            )),
        }
    }
}

/// 版本名校验（会成为 store 目录名）：非空、无路径分隔符、不以 '.' 开头
fn validate_import_version(version: &str) -> Result<&str> {
    let version = version.trim();
    if version.is_empty() {
        bail!("version name must not be empty");
    }
    if version.contains('/') || version.contains('\\') || version == "." || version == ".." || version.starts_with('.')
    {
        bail!(
            "invalid version name `{}`: must not contain path separators or start with '.'",
            version
        );
    }
    Ok(version)
}

/// 通过校验的导入源（canonical 已解析链接与 `..`，用作复制起点/链接目标/包含性判定）
struct ImportSource {
    canonical: PathBuf,
}

/// 源目录检查：存在性 + 目录判定 + 按模式对链接的取舍。
/// Copy/Move 拒绝链接源（move 链接会搬走激活环境；copy 链接语义含混），Link 接受并解析到真实目标。
fn inspect_import_source(src_dir: &Path, mode: ImportMode) -> Result<ImportSource> {
    let meta = fs::symlink_metadata(src_dir)
        .with_context(|| format!("source directory `{}` is not accessible", src_dir.display()))?;
    let is_link = meta.file_type().is_symlink();
    if is_link && mode != ImportMode::Link {
        bail!(
            "source `{}` is a link/junction; choose the real version directory, or use link mode to reference it",
            src_dir.display()
        );
    }
    // canonicalize 跟随全部链接并解析 `..`：Link 借此登记真实目标（避免链套链），
    // 同时保证源存在且最终是目录（Windows 返回 `\\?\` 前缀，交给 is_within 归一）
    let canonical = fs::canonicalize(src_dir)
        .with_context(|| format!("source directory `{}` is not accessible (broken link?)", src_dir.display()))?;
    if !canonical.is_dir() {
        bail!("source `{}` does not resolve to a directory", src_dir.display());
    }
    Ok(ImportSource { canonical })
}

/// 源与目标的包含性检查（双向）：
/// - 目标在源内：copy 会自我复制（死循环），move 会把源连同目标一起搬走
/// - 源在 store 内：不允许把 store 已托管目录再导入/链接一遍
fn check_import_overlap(source: &Path, target_dir: &Path) -> Result<()> {
    if is_within(target_dir, source) {
        bail!(
            "source directory `{}` contains the sdkm store; choose the version directory itself",
            source.display()
        );
    }
    let store = get_installed_sdks_dir()?;
    let store_canonical = fs::canonicalize(&store).unwrap_or(store);
    if is_within(source, &store_canonical) {
        bail!(
            "source `{}` is inside the sdkm store; managed versions cannot be imported again",
            source.display()
        );
    }
    Ok(())
}

/// Link 模式建链：优先 symlink_dir（与 links/ 同机制）；Windows 无符号链接权限（1314）时
/// 回退 junction（无需特权，mise 同款做法）。目标槽位此前已校验不存在。
fn create_import_link(source: &Path, target_dir: &Path) -> Result<()> {
    if let Some(parent) = target_dir.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create store directory `{}`", parent.display()))?;
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(source, target_dir)
            .with_context(|| format!("failed to link `{}` → `{}`", target_dir.display(), source.display()))?;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::symlink_dir;
        match symlink_dir(source, target_dir) {
            Ok(()) => {}
            Err(e) if e.raw_os_error() == Some(1314) => {
                create_junction(source, target_dir).with_context(|| {
                    format!("failed to create junction `{}` → `{}`", target_dir.display(), source.display())
                })?;
            }
            Err(e) => {
                return Err(e)
                    .with_context(|| format!("failed to link `{}` → `{}`", target_dir.display(), source.display()));
            }
        }
    }
    Ok(())
}

/// Windows junction 创建（symlink 权限不足时的回退）。
/// junction 无需 SeCreateSymbolicLinkPrivilege；仅支持本地绝对路径目标（canonicalize 产物满足）。
#[cfg(windows)]
fn create_junction(source: &Path, target_dir: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;
    use windows_sys::Win32::System::Ioctl::FSCTL_SET_REPARSE_POINT;

    // junction（mount point）的 SubstituteName 走 NT 对象管理器命名空间：`\??\C:\...`；
    // `\\?\` 是 Win32 前缀，内核不做翻译，写进去链接无法穿透。
    // canonicalize 产物剥掉 `\\?\` 后加 `\??\`；UNC 用 `\??\UNC\server\share\...`
    let src = source.to_string_lossy().into_owned();
    let nt_target = if let Some(rest) = src.strip_prefix(r"\\?\UNC\") {
        format!(r"\??\UNC\{}", rest)
    } else if let Some(rest) = src.strip_prefix(r"\\?\") {
        format!(r"\??\{}", rest)
    } else {
        format!(r"\??\{}", src)
    };
    if !src.starts_with(r"\\?\") {
        bail!("junction target must be a local absolute path, got `{}`", source.display());
    }
    // 先建普通空目录，再以 GENERIC_WRITE + BACKUP_SEMANTICS|OPEN_REPARSE_POINT 打开：
    // CreateFileW 的 CREATE_NEW 不支持创建目录，目录句柄必须走 OPEN_EXISTING（mise 同款两步法）
    fs::create_dir(target_dir).with_context(|| format!("failed to create junction slot `{}`", target_dir.display()))?;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const OPEN_EXISTING: u32 = 3;
    let wide: Vec<u16> = target_dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: wide 以 NUL 结尾且在调用期间存活；CreateFileW 只读取该字符串。
    // 返回句柄经 INVALID_HANDLE_VALUE 判定后，所有路径（成功/失败）都会 CloseHandle。
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            GENERIC_WRITE,
            0,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        let e = std::io::Error::last_os_error();
        let _ = fs::remove_dir(target_dir);
        return Err(e).context("failed to open junction slot directory");
    }

    // REPARSE_DATA_BUFFER（Mount Point）：头部 16 字节 + Substitute/Print 两个 UTF-16 串。
    // SubstituteName = NT 路径（系统解析用）；PrintName = 用户可见路径（剥 `\\?\`）。
    let substitute: Vec<u16> = nt_target.encode_utf16().collect();
    let print_src = src
        .strip_prefix(r"\\?\UNC\")
        .map(|rest| format!(r"\\{}", rest))
        .unwrap_or_else(|| src.strip_prefix(r"\\?\").unwrap_or(&src).to_string());
    let print: Vec<u16> = print_src.encode_utf16().collect();
    let sub_bytes = (substitute.len() * 2) as u16;
    let print_bytes = (print.len() * 2) as u16;
    // PathBuffer 含两个串各自的 NUL 终止符；ReparseDataLength 按 MS-FSCC 从
    // SubstituteNameOffset 字段起算 = 四个偏移/长度字段(8) + PathBuffer 全长，
    // 不含 ReparseTag/Length/Reserved 的 8 字节公共头
    let path_buffer_len = sub_bytes + 2 + print_bytes + 2;
    let reparse_data_len = path_buffer_len + 8;
    let mut buf: Vec<u8> = vec![0u8; 16 + path_buffer_len as usize];
    // ReparseTag = IO_REPARSE_TAG_MOUNT_POINT (0xA0000003)
    buf[0..4].copy_from_slice(&0xA000_0003u32.to_le_bytes());
    buf[4..6].copy_from_slice(&reparse_data_len.to_le_bytes());
    // buf[6..8] reserved = 0
    buf[8..10].copy_from_slice(&0u16.to_le_bytes()); // SubstituteNameOffset
    buf[10..12].copy_from_slice(&sub_bytes.to_le_bytes());
    buf[12..14].copy_from_slice(&(sub_bytes + 2).to_le_bytes()); // PrintNameOffset
    buf[14..16].copy_from_slice(&print_bytes.to_le_bytes());
    let mut off = 16usize;
    for unit in substitute
        .iter()
        .chain(std::iter::once(&0))
        .chain(print.iter())
        .chain(std::iter::once(&0))
    {
        buf[off..off + 2].copy_from_slice(&unit.to_le_bytes());
        off += 2;
    }

    let mut returned = 0u32;
    // SAFETY: handle 是刚打开的有效目录句柄；buf 是完整构造的 REPARSE_DATA_BUFFER，
    // 长度与传入一致；输出缓冲为空且长度为 0；returned 在调用期间有效；无 overlapped。
    let ok = unsafe {
        DeviceIoControl(
            handle,
            FSCTL_SET_REPARSE_POINT,
            buf.as_ptr() as *const std::ffi::c_void,
            buf.len() as u32,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    let io_result = if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    };
    // SAFETY: handle 来自上方 CreateFileW 且非 INVALID_HANDLE_VALUE，仅在此关闭一次。
    unsafe { CloseHandle(handle) };
    if let Err(e) = io_result {
        // 失败清理空槽位（此时还未成为 junction，是普通空目录）
        let _ = fs::remove_dir(target_dir);
        return Err(e).context("DeviceIoControl(FSCTL_SET_REPARSE_POINT) failed");
    }
    Ok(())
}

/// 复制/移动统一实现：staging → 校验 → rename 就位 →（Move）删源。
/// 全程只在 staging 与源上操作，目标槽位由最终 rename 原子产生；
/// 任何失败只清理 staging，绝不 remove 已存在的目标（防竞态误删）。
fn import_dir_staged(
    src: &Path,
    dst: &Path,
    delete_source: bool,
    pb: &dyn crate::report::ProgressHandle,
) -> Result<()> {
    // 兜底自查：执行段不信任调用端预检查（core 契约）。Move 删源前再验一次安全路径。
    if delete_source {
        check_move_source_safety(src)?;
    }
    let parent = dst.parent().context("import target has no parent directory")?;
    fs::create_dir_all(parent).with_context(|| format!("failed to create store directory `{}`", parent.display()))?;
    let seq = STAGING_SEQ.fetch_add(1, Ordering::Relaxed);
    let name = dst.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let staging = parent.join(format!(".import-{}-{}-{}", name, std::process::id(), seq));
    // staging 以 '.' 开头：list_local_sdk_versions 会跳过隐藏条目，中断残留不会污染版本列表
    if staging.exists() {
        fs::remove_dir_all(&staging)
            .with_context(|| format!("failed to clean stale staging `{}`", staging.display()))?;
    }

    let result = (|| -> Result<()> {
        // 预扫描文件总数（不跟随链接；只读，失败按未知总量处理）
        let total = count_files(src).unwrap_or(0);
        if total > 0 {
            pb.set_length(total);
        }
        copy_tree_nofollow(src, &staging, pb)?;
        if delete_source {
            // 删源前复核：staging 条目数（文件+链接各计 1）必须与源当前一致
            // （复制被截断/静默丢文件时，宁可什么都不导入也不删源）
            let staged = count_files(&staging)?;
            let source_now = count_files(src)?;
            if staged != source_now {
                bail!(
                    "copy verification failed: source has {} files but staging has {}; source kept, nothing imported",
                    source_now,
                    staged
                );
            }
        }
        // 就位：目标此刻必须仍不存在（并发导入同名版本时后到者失败，不覆盖先到者）
        if fs::symlink_metadata(dst).is_ok() {
            bail!("target `{}` appeared during import; choose another version name", dst.display());
        }
        fs::rename(&staging, dst)
            .with_context(|| format!("failed to move imported directory into store slot `{}`", dst.display()))?;
        Ok(())
    })();

    if let Err(e) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(e.context(format!(
            "import failed, nothing imported (source `{}` untouched)",
            src.display()
        )));
    }

    if delete_source {
        // 目标已完整就位，删源失败不算导入失败：警告告知残留，用户手动清理
        if let Err(e) = remove_tree_nofollow(src) {
            pb.finish_and_clear();
            return Err(e.context(format!(
                "imported to store, but failed to remove source `{}`; the store copy is complete, remove the source manually",
                src.display()
            )));
        }
    }
    Ok(())
}

/// Move 模式源路径安全检查：拒绝盘符根（`C:\`、`/`）与 Windows 系统目录及其子树。
/// 误把整个盘/系统目录选成"版本目录"时，Move 的删源阶段不可挽回，必须硬挡。
fn check_move_source_safety(source: &Path) -> Result<()> {
    let stripped = normalize_for_compare(source);
    if stripped.parent().is_none() {
        bail!(
            "refusing to move a drive/root directory `{}`; choose the SDK version directory itself",
            source.display()
        );
    }
    #[cfg(windows)]
    {
        let win_dir = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let win_norm = normalize_for_compare(&win_dir);
        if normalize_for_compare(&stripped).starts_with(&win_norm) {
            bail!(
                "refusing to move `{}`: it is inside the Windows system directory",
                source.display()
            );
        }
        let lower = stripped.to_string_lossy().into_owned();
        for marker in [r"\program files\", r"\program files (x86)\"] {
            if lower.contains(marker) {
                bail!(
                    "refusing to move `{}`: Program Files installs are system-managed; use copy or link mode instead",
                    source.display()
                );
            }
        }
    }
    #[cfg(unix)]
    {
        for sys in [
            "/usr", "/bin", "/sbin", "/lib", "/lib64", "/etc", "/var", "/opt", "/System", "/Library",
        ] {
            if stripped.starts_with(sys) {
                bail!(
                    "refusing to move `{}`: system-managed location; use copy or link mode instead",
                    source.display()
                );
            }
        }
    }
    Ok(())
}

/// 统计目录下条目总数（普通文件 + 链接各计 1，不跟随链接；
/// 与 copy_tree_nofollow 产物一一对应：链接重建后仍计 1，Windows 文件链降级为文件也计 1）
fn count_files(dir: &Path) -> Result<u64> {
    let mut count = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in
            fs::read_dir(&current).with_context(|| format!("failed to read directory `{}`", current.display()))?
        {
            let entry = entry?;
            let ft = entry.file_type()?;
            if ft.is_symlink() {
                count += 1;
                continue;
            }
            if ft.is_dir() {
                stack.push(entry.path());
            } else {
                count += 1;
            }
        }
    }
    Ok(count)
}

/// 递归复制（显式栈迭代，无递归深度限制；不跟随任何链接——软链按链接重建，junction 展开有死循环风险）。
/// 每复制一个文件推进进度并检查取消；取消返回 Err 由上层清理 staging。
fn copy_tree_nofollow(src: &Path, dst: &Path, pb: &dyn crate::report::ProgressHandle) -> Result<()> {
    fs::create_dir_all(dst).with_context(|| format!("failed to create directory `{}`", dst.display()))?;
    let mut stack = vec![(src.to_path_buf(), dst.to_path_buf())];
    while let Some((from, to)) = stack.pop() {
        for entry in fs::read_dir(&from).with_context(|| format!("failed to read directory `{}`", from.display()))? {
            if pb.is_cancelled() {
                bail!("import cancelled");
            }
            let entry = entry?;
            let ft = entry.file_type()?;
            let src_path = entry.path();
            let dst_path = to.join(entry.file_name());
            if ft.is_symlink() {
                recreate_symlink(&src_path, &dst_path)?;
            } else if ft.is_dir() {
                fs::create_dir_all(&dst_path)
                    .with_context(|| format!("failed to create directory `{}`", dst_path.display()))?;
                stack.push((src_path, dst_path));
            } else {
                fs::copy(&src_path, &dst_path)
                    .with_context(|| format!("failed to copy file: {} → {}", src_path.display(), dst_path.display()))?;
                pb.inc(1);
            }
        }
    }
    Ok(())
}

/// 按原样重建符号链接（读目标原样写入，相对链接保持相对——C 盘 JDK 的 lib 相对链常见）。
/// Windows 无权限时文件软链降级为复制目标内容；目录软链无法降级（展开有环风险），明确报错。
fn recreate_symlink(src_path: &Path, dst_path: &Path) -> Result<()> {
    let link_target =
        fs::read_link(src_path).with_context(|| format!("failed to read link `{}`", src_path.display()))?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&link_target, dst_path)
            .with_context(|| format!("failed to recreate link `{}`", dst_path.display()))?;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::{symlink_dir, symlink_file};
        // canonicalize 解析相对/多级链接到真实终点（跟随全部层级；悬空链在此报错，
        // 与 count_files 的"链接计 1"口径在 Move 复核时会被拦下，不会静默删源）
        let resolved = if link_target.is_absolute() {
            fs::canonicalize(&link_target)
        } else {
            fs::canonicalize(src_path.parent().unwrap_or(Path::new("")).join(&link_target))
        };
        match resolved {
            Ok(real) if real.is_dir() => {
                symlink_dir(&link_target, dst_path).with_context(|| {
                    format!(
                        "failed to recreate directory link `{}` (run as administrator or enable Developer Mode)",
                        dst_path.display()
                    )
                })?;
            }
            Ok(real) => match symlink_file(&link_target, dst_path) {
                Ok(()) => {}
                // 无符号链接权限：文件链降级为复制内容
                Err(_) => {
                    fs::copy(&real, dst_path)
                        .with_context(|| format!("failed to copy link target `{}`", real.display()))?;
                }
            },
            Err(e) => {
                return Err(e).with_context(|| format!("link `{}` points to a missing target", src_path.display()));
            }
        }
    }
    Ok(())
}

/// 删除目录树（不跟随链接：链接条目只删链接本身）。Move 模式删源用，
/// 防源里恰有外链时被 std remove_dir_all 的平台差异行为误伤。
fn remove_tree_nofollow(dir: &Path) -> Result<()> {
    let mut stack = vec![dir.to_path_buf()];
    let mut dirs_bottom_up: Vec<PathBuf> = Vec::new();
    while let Some(current) = stack.pop() {
        dirs_bottom_up.push(current.clone());
        for entry in
            fs::read_dir(&current).with_context(|| format!("failed to read directory `{}`", current.display()))?
        {
            let entry = entry?;
            let ft = entry.file_type()?;
            let path = entry.path();
            if ft.is_symlink() {
                remove_link_entry(&path)?;
            } else if ft.is_dir() {
                stack.push(path);
            } else {
                fs::remove_file(&path).with_context(|| format!("failed to remove file `{}`", path.display()))?;
            }
        }
    }
    for dir_path in dirs_bottom_up.into_iter().rev() {
        fs::remove_dir(&dir_path).with_context(|| format!("failed to remove directory `{}`", dir_path.display()))?;
    }
    Ok(())
}

/// 删除单个链接条目（symlink/junction 通用；Windows junction 是带 reparse 的目录，
/// remove_file 会拒绝，需 remove_dir——只摘链接不触碰目标）
pub(crate) fn remove_link_entry(path: &Path) -> Result<()> {
    fs::remove_file(path)
        .or_else(|_| fs::remove_dir(path))
        .with_context(|| format!("failed to remove link `{}`", path.display()))
}

/// child 是否位于 parent 之内（含相等）：先归一化路径形态再按组件比较
fn is_within(child: &Path, parent: &Path) -> bool {
    normalize_for_compare(child).starts_with(normalize_for_compare(parent))
}

/// 路径归一化（比较/展示专用）：Windows 剥 verbatim 前缀（含 UNC 还原）+ 统一分隔符 + 小写（大小写不敏感）；
/// Unix 原样返回（大小写敏感，仅 canonicalize 结果即可）
fn normalize_for_compare(p: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let s = p.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{}", rest).replace('/', "\\").to_lowercase());
        }
        let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
        PathBuf::from(s.replace('/', "\\").to_lowercase())
    }
    #[cfg(not(windows))]
    p.to_path_buf()
}
