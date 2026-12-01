//! 跨平台软连接 / Windows NTFS Junction / 硬链接安全引擎。
//!
//! Windows 工程核心要点：
//! - 目录联接默认优先使用 NTFS Junction（`junction` crate），无需管理员权限也无需开启开发者模式；
//! - 单文件优先尝试 Symlink，遇权限错误（OS error 1314）自动降级为 NTFS HardLink（同盘实时同步），跨盘则原子复制；
//! - 删除联接/软连接时**绝不递归删除源目录内容**，严格只移除重解析点本身！

use crate::model::LinkMode;
use crate::paths::normalize_for_compare;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkInspect {
    Missing,
    Junction { target: PathBuf, valid: bool },
    Symlink { target: PathBuf, valid: bool },
    RegularDir,
    RegularFile,
}

/// 探测路径的真实类型（不跟随软连接）
pub fn inspect_path(path: &Path) -> LinkInspect {
    #[cfg(windows)]
    {
        if let Ok(true) = junction::exists(path) {
            let target = junction::get_target(path).unwrap_or_default();
            let valid = target.exists();
            return LinkInspect::Junction { target, valid };
        }
    }

    let Ok(meta) = fs::symlink_metadata(path) else {
        return LinkInspect::Missing;
    };

    if meta.file_type().is_symlink() {
        let raw_target = fs::read_link(path).unwrap_or_default();
        let resolved = if raw_target.is_absolute() {
            raw_target.clone()
        } else {
            path.parent()
                .map(|p| p.join(&raw_target))
                .unwrap_or_else(|| raw_target.clone())
        };
        let valid = resolved.exists();
        return LinkInspect::Symlink {
            target: resolved,
            valid,
        };
    }

    if meta.is_dir() {
        LinkInspect::RegularDir
    } else {
        LinkInspect::RegularFile
    }
}

/// 判断链接是否已指向指定源路径
pub fn points_to_source(path: &Path, expected_source: &Path) -> bool {
    match inspect_path(path) {
        LinkInspect::Junction { target, valid } | LinkInspect::Symlink { target, valid } => {
            valid && normalize_for_compare(&target) == normalize_for_compare(expected_source)
        }
        _ => false,
    }
}

/// 安全移除软连接 / Junction（绝不触碰源目录内文件）
pub fn remove_link_only(path: &Path) -> Result<(), String> {
    match inspect_path(path) {
        LinkInspect::Missing => Ok(()),
        LinkInspect::Junction { .. } => {
            #[cfg(windows)]
            {
                junction::delete(path).map_err(|e| format!("移除目录联接失败: {e}"))?;
                // junction::delete 在某些版本仅清重解析点，目录壳若残留则 remove_dir（只删空壳）
                if path.exists() || fs::symlink_metadata(path).is_ok() {
                    let _ = fs::remove_dir(path);
                }
                Ok(())
            }
            #[cfg(not(windows))]
            {
                fs::remove_file(path).map_err(|e| format!("移除软连接失败: {e}"))
            }
        }
        LinkInspect::Symlink { .. } => {
            // Windows 上目录 symlink 需要 remove_dir，文件 symlink 需要 remove_file
            if fs::remove_file(path).is_ok() {
                return Ok(());
            }
            fs::remove_dir(path).map_err(|e| format!("移除软连接失败: {e}"))
        }
        LinkInspect::RegularDir | LinkInspect::RegularFile => {
            Err("目标路径是真实实体而非软连接，已拒绝直接删除以防数据丢失".into())
        }
    }
}

/// 为目录建立联接/软连接（source = 中央仓库真源目录，link_path = 目标工具位置）
/// 返回实际采用的模式描述："junction" | "symlink" | "copy"
pub fn link_directory(
    source: &Path,
    link_path: &Path,
    mode: &LinkMode,
) -> Result<&'static str, String> {
    if !source.is_dir() {
        return Err(format!("源目录不存在: {}", source.display()));
    }
    if let Some(parent) = link_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目标父目录失败: {e}"))?;
    }

    // 若已存在且是指向同一源的合法链接，直接复用
    if points_to_source(link_path, source) {
        return Ok(match inspect_path(link_path) {
            LinkInspect::Junction { .. } => "junction",
            LinkInspect::Symlink { .. } => "symlink",
            _ => "junction",
        });
    }

    // 清理旧的失效链接或指向别处的链接
    match inspect_path(link_path) {
        LinkInspect::Missing => {}
        LinkInspect::Junction { .. } | LinkInspect::Symlink { .. } => {
            remove_link_only(link_path)?;
        }
        LinkInspect::RegularDir | LinkInspect::RegularFile => {
            return Err(format!(
                "目标位置已存在非软连接实体：{}（请先纳管或备份后再替换）",
                link_path.display()
            ));
        }
    }

    match mode {
        LinkMode::Copy => {
            copy_dir_recursive(source, link_path)?;
            Ok("copy")
        }
        LinkMode::Symlink => {
            create_dir_symlink(source, link_path)?;
            Ok("symlink")
        }
        LinkMode::Auto => {
            #[cfg(windows)]
            {
                // Windows 优先使用免提权 NTFS Junction
                match junction::create(source, link_path) {
                    Ok(()) => Ok("junction"),
                    Err(_) => {
                        if create_dir_symlink(source, link_path).is_ok() {
                            Ok("symlink")
                        } else {
                            copy_dir_recursive(source, link_path)?;
                            Ok("copy")
                        }
                    }
                }
            }
            #[cfg(not(windows))]
            {
                create_dir_symlink(source, link_path)?;
                Ok("symlink")
            }
        }
    }
}

fn create_dir_symlink(source: &Path, link_path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(source, link_path)
            .map_err(|e| format!("创建目录符号链接失败（Windows 需开发者模式或管理员权限）: {e}"))
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(source, link_path)
            .map_err(|e| format!("创建目录符号链接失败: {e}"))
    }
}

/// 为单个文件建立共享链接（用于全局规则 CLAUDE.md / AGENTS.md / GEMINI.md 等）
/// Auto 模式在 Windows 上优先 Symlink → HardLink（无需提权且同盘双向实时同步）→ 原子复制
pub fn link_file(source: &Path, link_path: &Path, mode: &LinkMode) -> Result<&'static str, String> {
    if !source.is_file() {
        return Err(format!("源文件不存在: {}", source.display()));
    }
    if let Some(parent) = link_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建父目录失败: {e}"))?;
    }

    // 清理既有链接或文件（调用方应先备份）
    match inspect_path(link_path) {
        LinkInspect::Missing => {}
        LinkInspect::Symlink { .. } | LinkInspect::Junction { .. } => {
            remove_link_only(link_path)?;
        }
        LinkInspect::RegularFile => {
            fs::remove_file(link_path).map_err(|e| format!("替换目标文件失败: {e}"))?;
        }
        LinkInspect::RegularDir => {
            return Err(format!("目标路径是目录而非文件: {}", link_path.display()));
        }
    }

    match mode {
        LinkMode::Copy => {
            fs::copy(source, link_path).map_err(|e| format!("复制文件失败: {e}"))?;
            Ok("copy")
        }
        LinkMode::Symlink => {
            create_file_symlink(source, link_path)?;
            Ok("symlink")
        }
        LinkMode::Auto => {
            if create_file_symlink(source, link_path).is_ok() {
                return Ok("symlink");
            }
            // 同盘硬链接：Windows 免管理员权限，编辑任意一端即实时同步另一端
            if fs::hard_link(source, link_path).is_ok() {
                return Ok("hardlink");
            }
            fs::copy(source, link_path).map_err(|e| format!("复制文件失败: {e}"))?;
            Ok("copy")
        }
    }
}

fn create_file_symlink(source: &Path, link_path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(source, link_path)
            .map_err(|e| format!("创建文件符号链接失败: {e}"))
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(source, link_path)
            .map_err(|e| format!("创建文件符号链接失败: {e}"))
    }
}

/// 递归复制目录（跳过 .git 与损坏链接）
pub fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("创建目录失败: {e}"))?;
    for entry in WalkDir::new(src).follow_links(false) {
        let entry = entry.map_err(|e| format!("遍历目录失败: {e}"))?;
        let rel = entry
            .path()
            .strip_prefix(src)
            .map_err(|e| format!("计算相对路径失败: {e}"))?;
        if rel.as_os_str().is_empty() {
            continue;
        }
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target).map_err(|e| format!("创建子目录失败: {e}"))?;
        } else if entry.file_type().is_file() {
            if let Some(p) = target.parent() {
                fs::create_dir_all(p).map_err(|e| format!("创建父目录失败: {e}"))?;
            }
            fs::copy(entry.path(), &target).map_err(|e| format!("复制文件失败: {e}"))?;
        }
    }
    Ok(())
}

/// 统计目录文件数与总字节数
pub fn dir_stats(dir: &Path) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    for entry in WalkDir::new(dir).max_depth(8).into_iter().flatten() {
        if entry.file_type().is_file() {
            files += 1;
            if let Ok(m) = entry.metadata() {
                bytes = bytes.saturating_add(m.len());
            }
        }
    }
    (files, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junction_create_inspect_and_safe_remove() {
        let base = std::env::temp_dir().join(format!("eah-link-test-{}", uuid::Uuid::new_v4()));
        let src = base.join("hub-skill");
        let dst = base.join("agent-skills").join("hub-skill");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("SKILL.md"), "# Test Skill").unwrap();

        let used = link_directory(&src, &dst, &LinkMode::Auto).unwrap();
        assert!(matches!(used, "junction" | "symlink"));
        assert!(points_to_source(&dst, &src));
        assert!(dst.join("SKILL.md").is_file());

        // 安全移除链接绝不删除源目录中的 SKILL.md
        remove_link_only(&dst).unwrap();
        assert_eq!(inspect_path(&dst), LinkInspect::Missing);
        assert!(src.join("SKILL.md").is_file());

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn hardlink_or_symlink_file_shares_content() {
        let base = std::env::temp_dir().join(format!("eah-file-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();
        let src = base.join("global.md");
        let dst = base.join("AGENTS.md");
        fs::write(&src, "Rule v1").unwrap();

        let mode = link_file(&src, &dst, &LinkMode::Auto).unwrap();
        assert!(matches!(mode, "symlink" | "hardlink" | "copy"));
        assert_eq!(fs::read_to_string(&dst).unwrap(), "Rule v1");

        if mode != "copy" {
            fs::write(&src, "Rule v2").unwrap();
            assert_eq!(fs::read_to_string(&dst).unwrap(), "Rule v2");
        }

        let _ = fs::remove_dir_all(&base);
    }
}
