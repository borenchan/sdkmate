use crate::i18n;
use crate::report::{ProgressHandle, err, lctx};
use anyhow::Result;
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use tracing::debug;
use xz_native::compat::read::XzDecoder;

/// 解压下载的压缩包到指定目录，支持进度反馈
/// - Windows / .zip → 使用 zip crate，逐文件进度
/// - .tar.gz → 使用 flate2 + tar crate，spinner 动画（gzip 流不支持 Seek，无法手动迭代文件）
/// - .tar.xz → 使用 xz-native + tar crate，spinner 动画（xz 流同样不支持 Seek）
pub fn extract_archive(archive_path: &Path, dest_dir: &Path, pb: &dyn ProgressHandle) -> Result<()> {
    let locale = i18n::context_locale();
    if pb.is_cancelled() {
        return Err(err(i18n::install_cancelled(), locale));
    }
    let ext = archive_path.extension().and_then(|e| e.to_str()).unwrap_or("");

    lctx(fs::create_dir_all(dest_dir), i18n::extract_dir_create_failed(), locale)?;

    if ext == "zip"
        || archive_path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".zip"))
    {
        extract_zip(archive_path, dest_dir, pb)
    } else if archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.ends_with(".tar.gz"))
    {
        extract_tar_gz(archive_path, dest_dir, pb)
    } else if archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.ends_with(".tar.xz"))
    {
        extract_tar_xz(archive_path, dest_dir, pb)
    } else {
        Err(err(i18n::unsupported_archive(&archive_path.display().to_string()), locale))
    }
}

/// 解压 .zip 文件，逐文件更新进度条
fn extract_zip(archive_path: &Path, dest_dir: &Path, pb: &dyn ProgressHandle) -> Result<()> {
    let locale = i18n::context_locale();
    let file = lctx(
        fs::File::open(archive_path),
        i18n::open_archive_failed("zip", &archive_path.display().to_string()),
        locale,
    )?;

    let mut archive = lctx(zip::ZipArchive::new(file), i18n::read_zip_failed(), locale)?;

    // zip 支持随机访问，可以预知文件总数
    let total = archive.len() as u64;
    pb.set_length(total);

    for i in 0..archive.len() {
        if pb.is_cancelled() {
            return Err(err(i18n::install_cancelled(), locale));
        }
        let mut entry = lctx(archive.by_index(i), i18n::read_zip_entry_failed(i), locale)?;

        let entry_path = lctx(entry.enclosed_name(), i18n::invalid_zip_entry_path(i), locale)?;

        let out_path = dest_dir.join(entry_path);

        let is_symlink = entry.is_symlink();

        if is_symlink {
            extract_zip_symlink(&mut entry, &out_path, dest_dir, i)?;
        } else if entry.is_dir() {
            lctx(
                fs::create_dir_all(&out_path),
                i18n::create_dir_failed(&out_path.display().to_string()),
                locale,
            )?;
        } else {
            if let Some(parent) = out_path.parent() {
                lctx(
                    fs::create_dir_all(parent),
                    i18n::create_parent_failed(&parent.display().to_string()),
                    locale,
                )?;
            }
            let mut out_file = lctx(
                fs::File::create(&out_path),
                i18n::create_file_failed(&out_path.display().to_string()),
                locale,
            )?;
            lctx(
                io::copy(&mut entry, &mut out_file),
                i18n::write_zip_entry_failed(&out_path.display().to_string()),
                locale,
            )?;
            drop(out_file);

            // 恢复 zip entry 记录的 Unix 权限位（bun/deno 等 mac/Linux zip 分发的可执行文件
            // 打包时即 755；不恢复则 fs::create 默认 644，运行时 permission denied）
            #[cfg(unix)]
            if let Some(mode) = entry.unix_mode() {
                use std::os::unix::fs::PermissionsExt;
                lctx(
                    fs::set_permissions(&out_path, fs::Permissions::from_mode(mode & 0o7777)),
                    i18n::restore_permissions_failed(&out_path.display().to_string()),
                    locale,
                )?;
            }
        }

        pb.inc(1);
    }

    Ok(())
}

/// 解压 zip 中的符号链接条目。
///
/// Flutter macOS 归档的 `FlutterMacOS.framework` 内含 symlink；按普通文件写出会生成
/// 只包含目标路径文本的损坏文件。Unix 上恢复真实链接，非 Unix 明确报错而不是静默破坏。
fn extract_zip_symlink(
    entry: &mut zip::read::ZipFile<'_>,
    out_path: &Path,
    dest_dir: &Path,
    index: usize,
) -> Result<()> {
    const MAX_LINK_TARGET: u64 = 8192;
    let locale = i18n::context_locale();

    if let Some(parent) = out_path.parent() {
        lctx(
            fs::create_dir_all(parent),
            i18n::create_parent_failed(&parent.display().to_string()),
            locale,
        )?;
    }

    let mut target = Vec::new();
    lctx(
        entry.take(MAX_LINK_TARGET).read_to_end(&mut target),
        i18n::read_zip_symlink_target_failed(index),
        locale,
    )?;
    if target.len() as u64 == MAX_LINK_TARGET {
        return Err(err(
            i18n::zip_symlink_target_too_long(index, &out_path.display().to_string()),
            locale,
        ));
    }
    let target = lctx(String::from_utf8(target), i18n::zip_symlink_not_utf8(index), locale)?;

    // 防止恶意归档用 `../` 或绝对路径把后续写入带出解压目录。
    let resolved_target = normalize_link_path(&out_path.parent().unwrap_or(dest_dir).join(&target));
    if target.is_empty() || !resolved_target.starts_with(dest_dir) {
        return Err(err(
            i18n::zip_symlink_escapes(index, &out_path.display().to_string(), &target),
            locale,
        ));
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        lctx(
            symlink(&target, out_path),
            i18n::create_symlink_failed(&out_path.display().to_string(), &target),
            locale,
        )?;
        Ok(())
    }

    #[cfg(not(unix))]
    {
        Err(err(
            i18n::zip_symlink_unsupported_platform(&out_path.display().to_string(), &target),
            locale,
        ))
    }
}

fn normalize_link_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

/// 解压 .tar.gz 文件
/// 注意：gzip 解码流不支持 Seek，无法使用 tar::Archive::entries() 手动迭代
/// 只能使用 archive.unpack() 整体解压，进度由外部 spinner 动画表示
fn extract_tar_gz(archive_path: &Path, dest_dir: &Path, pb: &dyn ProgressHandle) -> Result<()> {
    let locale = i18n::context_locale();
    if pb.is_cancelled() {
        return Err(err(i18n::install_cancelled(), locale));
    }
    let file = lctx(
        fs::File::open(archive_path),
        i18n::open_archive_failed("tar.gz", &archive_path.display().to_string()),
        locale,
    )?;

    let gz_decoder = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(gz_decoder);

    lctx(archive.unpack(dest_dir), i18n::extract_archive_failed("tar.gz"), locale)?;
    if pb.is_cancelled() {
        return Err(err(i18n::install_cancelled(), locale));
    }

    Ok(())
}

/// 解压 .tar.xz 文件（流式解压，与 tar.gz 一样由外部 spinner 表示进度）
fn extract_tar_xz(archive_path: &Path, dest_dir: &Path, pb: &dyn ProgressHandle) -> Result<()> {
    let locale = i18n::context_locale();
    if pb.is_cancelled() {
        return Err(err(i18n::install_cancelled(), locale));
    }
    let file = lctx(
        fs::File::open(archive_path),
        i18n::open_archive_failed("tar.xz", &archive_path.display().to_string()),
        locale,
    )?;

    let xz_decoder = XzDecoder::new(file);
    let mut archive = tar::Archive::new(xz_decoder);

    lctx(archive.unpack(dest_dir), i18n::extract_archive_failed("tar.xz"), locale)?;
    if pb.is_cancelled() {
        return Err(err(i18n::install_cancelled(), locale));
    }

    Ok(())
}

/// 解压后目录调整（布局归一化）：确保版本目录直接包含 SDK 文件、bin_dir 可见。
/// 依次处理三种已知包形态：
/// 1. 单层包装目录（node/go/maven...）：顶层子目录内容提升到版本目录
/// 2. macOS JDK bundle（jdk-x/Contents/Home）：直接取 Home 内容，残壳随 Contents 整体删除
/// 3. 双层包装目录（python-build-standalone full 包的 cpython-.../python/）：再提升一次
///
/// 使用 move_dir 而非直接 fs::rename，确保跨卷/父目录不存在时也能成功
pub fn normalize_extracted_dir(extracted_dir: &Path, target_dir: &Path, bin_dir: Option<&str>) -> Result<()> {
    let locale = i18n::context_locale();
    let entries: Vec<fs::DirEntry> = lctx(
        lctx(fs::read_dir(extracted_dir), i18n::read_extracted_dir_failed(), locale)?.collect::<io::Result<Vec<_>>>(),
        i18n::list_extracted_entries_failed(),
        locale,
    )?;

    if entries.len() == 1 && entries[0].path().is_dir() {
        let single_subdir = entries[0].path();
        debug!(inner = %single_subdir.display(), "lifting single wrapper directory");
        move_dir(&single_subdir, target_dir)?;
        let _ = fs::remove_dir(extracted_dir);
    } else {
        move_dir(extracted_dir, target_dir)?;
    }

    // macOS JDK bundle 摊平（bin_dir 锚点驱动；趁 Contents 尚未被提升时处理，
    // 须在单子目录提升之后、双层提升之前）
    flatten_macos_bundle(target_dir, bin_dir)?;

    // 双层提升：处理双层嵌套（如 cpython-...-install_only/python/）
    // 如果 target_dir 仍只有一个子目录，提升其内容到 target_dir
    lift_single_inner_dir(target_dir)?;

    Ok(())
}

/// 如果 target_dir 内只有一个子目录，将其内容提升到 target_dir 本身。
/// 处理双层嵌套的归档（如 python-build-standalone install_only）。
fn lift_single_inner_dir(target_dir: &Path) -> Result<()> {
    let locale = i18n::context_locale();
    let entries: Vec<fs::DirEntry> = lctx(
        lctx(fs::read_dir(target_dir), i18n::read_inner_lift_dir_failed(), locale)?.collect::<io::Result<Vec<_>>>(),
        i18n::list_inner_lift_entries_failed(),
        locale,
    )?;

    if entries.len() != 1 || !entries[0].path().is_dir() {
        return Ok(()); // 不是单子目录，无需提升
    }

    let inner_dir = entries[0].path();

    debug!(inner = %inner_dir.display(), "lifting double-wrapped inner directory");

    // 使用临时 staging 目录避免移动冲突：inner_dir 在 target_dir 内，
    // 不能直接 rename inner_dir → target_dir（target_dir 是 inner_dir 的父目录）
    let staging_dir = target_dir.parent().unwrap_or(target_dir).join(format!(
        "{}_staging",
        target_dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));

    // 将 inner_dir 移到 staging
    move_dir(&inner_dir, &staging_dir)?;

    // target_dir 现已清空，将 staging（即原 inner_dir 内容）移回 target_dir
    move_dir(&staging_dir, target_dir)?;

    Ok(())
}

/// macOS JDK bundle 摊平。
/// macOS JDK 包是 .app bundle（jdk-x/Contents/Home）：单子目录提升 jdk-x 后版本目录 = [Contents]，
/// 直接取 Contents/Home 的子项提升到版本根，bundle 元数据（MacOS/_CodeSignature/Info.plist）
/// 随 Contents 整体删除——残壳从不进入版本目录。
/// 以 bin_dir 为锚点：Contents/Home 内 bin_dir 可见才动作，其余形态零动作。
/// 不做平台 gate：Windows/Linux 包不会出现该布局，结构检测天然安全
fn flatten_macos_bundle(target_dir: &Path, bin_dir: Option<&str>) -> Result<()> {
    let Some(dir) = bin_dir else {
        return Ok(()); // 无锚点（根二进制 SDK）不动作
    };
    let contents = target_dir.join("Contents");
    let home = contents.join("Home");
    if !home.join(dir).is_dir() {
        return Ok(()); // 非 bundle 形态（含正常包 bin 已在版本根），交给后续步骤/校验
    }

    debug!(home = %home.display(), "flattening macOS bundle Contents/Home");

    // Home 子项（bin/lib/conf...）与 Contents 不同名，逐项提升安全
    let locale = i18n::context_locale();
    let entries: Vec<fs::DirEntry> = lctx(
        lctx(fs::read_dir(&home), i18n::read_macos_home_failed(), locale)?.collect::<io::Result<Vec<_>>>(),
        i18n::list_macos_home_failed(),
        locale,
    )?;
    for entry in entries {
        let src = entry.path();
        let dst = target_dir.join(entry.file_name());
        if src.is_dir() {
            move_dir(&src, &dst)?;
        } else {
            // 普通文件（如 JDK 的 release）：move_dir 的 copy 回退仅支持目录，单独处理
            if fs::rename(&src, &dst).is_ok() {
                continue;
            }
            lctx(fs::copy(&src, &dst), i18n::copy_file_failed(&src.display().to_string()), locale)?;
            lctx(
                fs::remove_file(&src),
                i18n::remove_source_after_copy_failed(&src.display().to_string()),
                locale,
            )?;
        }
    }

    // bundle 元数据随 Contents 整体删除
    lctx(
        fs::remove_dir_all(&contents),
        i18n::remove_macos_contents_failed(&contents.display().to_string()),
        locale,
    )?;

    Ok(())
}

/// 限深递归搜索 bin_dir 实际所在目录（相对 version_dir 的路径）。
/// 供安装校验的软警告做诊断提示（bin_dir 不在版本根时给出实际位置与修正命令）
pub fn locate_bin_dir(version_dir: &Path, bin_dir: &str) -> Option<PathBuf> {
    fn search(dir: &Path, rel: &Path, bin_dir: &str, depth: usize) -> Option<PathBuf> {
        if depth == 0 {
            return None;
        }
        let entries: Vec<fs::DirEntry> = fs::read_dir(dir).ok()?.flatten().collect();
        // 本层优先：先扫同名目录再深入，bin 通常在浅层
        for entry in &entries {
            if entry.file_name() == bin_dir && entry.path().is_dir() {
                return Some(rel.join(bin_dir));
            }
        }
        for entry in &entries {
            let name = entry.file_name();
            if name != bin_dir
                && entry.path().is_dir()
                && let Some(hit) = search(&entry.path(), &rel.join(&name), bin_dir, depth - 1)
            {
                return Some(hit);
            }
        }
        None
    }
    search(version_dir, Path::new(""), bin_dir, 4)
}

/// 移动目录：优先 fs::rename（快速），失败则回退到 copy + remove（慢但可靠）
/// 处理 Windows 特有问题：
///   1. 目标父目录不存在时 rename 失败 → 先 create_dir_all
///   2. 文件被锁/跨卷 rename 失败 → 回退 copy_dir_recursive + remove_dir_all
/// 移动目录（同卷 rename，跨卷/失败回退递归拷贝；目标已存在则先删除）
pub(crate) fn move_dir(src: &Path, dst: &Path) -> Result<()> {
    let locale = i18n::context_locale();
    // 1. 确保目标父目录存在（Windows rename 要求目标父目录必须存在）
    if let Some(parent) = dst.parent() {
        lctx(
            fs::create_dir_all(parent),
            i18n::create_target_parent_failed(&parent.display().to_string()),
            locale,
        )?;
    }

    // 2. 目标已存在则先删除
    if dst.exists() {
        lctx(
            fs::remove_dir_all(dst),
            i18n::remove_existing_target_failed(&dst.display().to_string()),
            locale,
        )?;
    }

    // 3. 优先 rename（同卷时是原子操作，极快）
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }

    // 4. rename 失败（跨卷 / Windows 文件锁），回退到 copy + remove
    debug!(src = %src.display(), dst = %dst.display(), "rename failed, falling back to copy+delete");
    copy_dir_recursive(src, dst)?;
    lctx(
        fs::remove_dir_all(src),
        i18n::remove_source_after_move_failed(&src.display().to_string()),
        locale,
    )?;

    Ok(())
}

/// 递归复制目录（用于 rename 失败时的回退方案）
fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<()> {
    let locale = i18n::context_locale();
    lctx(
        fs::create_dir_all(dst),
        i18n::create_dir_failed(&dst.display().to_string()),
        locale,
    )?;

    for entry in lctx(fs::read_dir(src), i18n::read_dir_failed(&src.display().to_string()), locale)? {
        let entry = lctx(entry, i18n::read_dir_entry_failed(), locale)?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            lctx(
                fs::copy(&src_path, &dst_path),
                i18n::copy_file_between_failed(&src_path.display().to_string(), &dst_path.display().to_string()),
                locale,
            )?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::NullProgress;
    use std::env;
    use std::io::Write;
    use std::process;
    use std::sync::atomic::{AtomicU64, Ordering};
    use xz_native::compat::write::XzEncoder;

    #[cfg(unix)]
    use std::io::Cursor;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = env::temp_dir().join(format!("sdkm_extractor_{}_{}_{}", tag, process::id(), id));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn append_tar_file<W: Write>(tar: &mut tar::Builder<W>, name: &str, data: &[u8], mode: u32) {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(mode);
        header.set_cksum();
        tar.append_data(&mut header, name, data).unwrap();
    }

    #[test]
    fn extract_tar_xz_reads_files() {
        let temp = TempDir::new("tar_xz");
        let archive_path = temp.path().join("demo.tar.xz");
        let mut tar = tar::Builder::new(XzEncoder::new(Vec::new(), 6));
        append_tar_file(&mut tar, "bin/demo", b"payload", 0o755);
        let xz = tar.into_inner().unwrap();
        fs::write(&archive_path, xz.finish().unwrap()).unwrap();

        let dest = temp.path().join("out");
        extract_archive(&archive_path, &dest, &NullProgress).unwrap();
        assert_eq!(fs::read(dest.join("bin/demo")).unwrap(), b"payload");
    }

    #[cfg(unix)]
    #[test]
    fn extract_zip_preserves_symlink_entries() {
        let temp = TempDir::new("zip_symlink");
        let archive_path = temp.path().join("demo.zip");
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.add_symlink("bin/tool-link", "tool", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.start_file("bin/tool", zip::write::SimpleFileOptions::default().unix_permissions(0o755))
            .unwrap();
        zip.write_all(b"payload").unwrap();
        fs::write(&archive_path, zip.finish().unwrap().into_inner()).unwrap();

        let dest = temp.path().join("out");
        extract_archive(&archive_path, &dest, &NullProgress).unwrap();
        let link = dest.join("bin/tool-link");
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(fs::read_link(&link).unwrap(), PathBuf::from("tool"));
        assert_eq!(fs::read(dest.join("bin/tool")).unwrap(), b"payload");
    }

    #[cfg(unix)]
    #[test]
    fn extract_zip_rejects_symlink_escape() {
        let temp = TempDir::new("zip_symlink_escape");
        let archive_path = temp.path().join("demo.zip");
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.add_symlink("bin/evil", "../../outside", zip::write::SimpleFileOptions::default())
            .unwrap();
        fs::write(&archive_path, zip.finish().unwrap().into_inner()).unwrap();

        let dest = temp.path().join("out");
        let error = extract_archive(&archive_path, &dest, &NullProgress).unwrap_err();
        assert!(
            format!("{error}").contains("escapes extraction directory"),
            "unexpected error: {error}"
        );
    }
}

/// 验证解压结果：完整性硬校验（目录存在且非空）。
/// bin_dir 布局校验归 install 流程（软警告诊断，不回滚）
pub fn verify_extraction(target_dir: &Path) -> Result<()> {
    let locale = i18n::context_locale();
    if !target_dir.exists() {
        return Err(err(i18n::verify_dir_missing(&target_dir.display().to_string()), locale));
    }

    let entries = lctx(fs::read_dir(target_dir), i18n::verify_read_target_failed(), locale)?;
    if entries.count() == 0 {
        return Err(err(i18n::verify_empty_dir(&target_dir.display().to_string()), locale));
    }

    Ok(())
}
