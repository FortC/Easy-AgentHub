use std::path::{Component, Path, PathBuf};

/// 获取用户主目录
pub fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// 中央能力仓库根目录（默认 ~/.easy-agenthub）
pub fn hub_root(override_dir: Option<&str>) -> PathBuf {
    if let Some(raw) = override_dir {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return expand_path(trimmed);
        }
    }
    home_dir().join(".easy-agenthub")
}

pub fn hub_state_file(root: &Path) -> PathBuf {
    root.join("hub.json")
}

pub fn settings_file() -> PathBuf {
    home_dir().join(".easy-agenthub").join("settings.json")
}

pub fn skills_hub_dir(root: &Path) -> PathBuf {
    root.join("skills")
}

pub fn rules_hub_dir(root: &Path) -> PathBuf {
    root.join("rules")
}

pub fn bin_hub_dir(root: &Path) -> PathBuf {
    root.join("bin")
}

pub fn backups_hub_dir(root: &Path) -> PathBuf {
    root.join("backups")
}

/// 展开 ~、%APPDATA%、%LOCALAPPDATA%、%USERPROFILE% 等常见占位路径，并统一平台路径分隔符
pub fn expand_path(raw: &str) -> PathBuf {
    let mut s = raw.trim().to_string();
    let home = home_dir().to_string_lossy().to_string();
    let appdata = std::env::var("APPDATA")
        .ok()
        .or_else(|| dirs::config_dir().map(|p| p.to_string_lossy().to_string()))
        .unwrap_or_else(|| home.clone());
    let local_appdata = std::env::var("LOCALAPPDATA")
        .ok()
        .or_else(|| dirs::data_local_dir().map(|p| p.to_string_lossy().to_string()))
        .unwrap_or_else(|| home.clone());

    if s == "~" {
        s = home;
    } else if let Some(rest) = s.strip_prefix("~/").or_else(|| s.strip_prefix("~\\")) {
        s = PathBuf::from(&home)
            .join(rest)
            .to_string_lossy()
            .to_string();
    } else {
        s = s.replace("%USERPROFILE%", &home);
        s = s.replace("%APPDATA%", &appdata);
        s = s.replace("%LOCALAPPDATA%", &local_appdata);
    }

    #[cfg(windows)]
    {
        s = s.replace('/', "\\");
    }
    PathBuf::from(s)
}

/// 规范化路径用于对比（去除 Windows \\?\ 前缀、大小写折叠、统一分隔符）
pub fn normalize_for_compare(p: &Path) -> String {
    let raw = std::fs::canonicalize(p)
        .unwrap_or_else(|_| p.to_path_buf())
        .to_string_lossy()
        .to_string();
    let cleaned = raw
        .strip_prefix(r"\\?\")
        .or_else(|| raw.strip_prefix("//?/"))
        .unwrap_or(&raw)
        .replace('\\', "/");
    let trimmed = cleaned.trim_end_matches('/');
    #[cfg(windows)]
    {
        trimmed.to_ascii_lowercase()
    }
    #[cfg(not(windows))]
    {
        trimmed.to_string()
    }
}

/// 校验安全的单段标识名（用于 Skill 目录名、Rule 文件名、CLI 命令名等，防路径穿越）
pub fn validate_safe_slug(name: &str) -> Result<String, String> {
    let s = name.trim();
    if s.is_empty() || s.len() > 120 {
        return Err("标识名称长度需在 1–120 个字符之间".into());
    }
    if s == "." || s == ".." || s.contains('/') || s.contains('\\') || s.contains("..") {
        return Err(format!("非法标识名称（包含路径分隔符）: {s}"));
    }
    if s.chars()
        .any(|c| (c as u32) < 32 || matches!(c, ':' | '<' | '>' | '"' | '|' | '?' | '*'))
    {
        return Err(format!("标识名称包含系统非法字符: {s}"));
    }
    let p = Path::new(s);
    let mut comps = p.components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => Ok(s.to_string()),
        _ => Err(format!("标识名称必须为单级名称: {s}")),
    }
}

/// 跨平台可执行文件在 PATH 中的探测
pub fn which_binary(bin: &str) -> Option<PathBuf> {
    let trimmed = bin.trim();
    if trimmed.is_empty() {
        return None;
    }
    let direct = expand_path(trimmed);
    if direct.is_file() {
        return Some(direct);
    }
    let path_var = std::env::var_os("PATH")?;
    let mut exts: Vec<String> = vec![String::new()];
    #[cfg(windows)]
    {
        let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
        for ext in pathext.split(';') {
            let e = ext.trim();
            if !e.is_empty() {
                exts.push(e.to_ascii_lowercase());
            }
        }
    }
    for dir in std::env::split_paths(&path_var) {
        for ext in &exts {
            let cand = if ext.is_empty() {
                dir.join(trimmed)
            } else if trimmed.to_ascii_lowercase().ends_with(ext) {
                dir.join(trimmed)
            } else {
                dir.join(format!("{trimmed}{ext}"))
            };
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    // 兜底检查常见 AI CLI 安装位置
    let home = home_dir();
    let local = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join("AppData").join("Local"));
    let roaming = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home.join("AppData").join("Roaming"));
    let extra_dirs = [
        roaming.join("npm"),
        home.join(".cargo").join("bin"),
        home.join(".local").join("bin"),
        home.join(".t3").join("bin"),
        home.join(".grok").join("bin"),
        home.join(".easy-agenthub").join("bin"),
        local.join("agy").join("bin"),
        local.join("hermes").join("bin"),
        local.join("Programs").join("EasyBow").join("resources").join("cli"),
    ];
    for dir in extra_dirs {
        for ext in &exts {
            let cand = if ext.is_empty() {
                dir.join(trimmed)
            } else {
                dir.join(format!("{trimmed}{ext}"))
            };
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_path_normalizes_separators() {
        let p = expand_path("~/.gemini/config/skills");
        let s = p.to_string_lossy();
        #[cfg(windows)]
        {
            assert!(
                !s.contains('/'),
                "Windows 路径不应混含正斜杠，实际值: {s}"
            );
            assert!(s.ends_with(r"\.gemini\config\skills"), "路径后缀异常: {s}");
        }
        #[cfg(not(windows))]
        {
            assert!(s.ends_with("/.gemini/config/skills"));
        }
    }
}
