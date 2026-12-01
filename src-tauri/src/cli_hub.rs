//! CLI 工具统一扫描、Shim 软连接发布、Windows 用户 PATH 注册，以及「导出 CLI 能力清单 Skill」引擎。

use crate::model::{CliToolEntry, DiscoveredCli, SyncActionLog};
use crate::paths::{bin_hub_dir, expand_path, skills_hub_dir, validate_safe_slug, which_binary};
use std::fs;
use std::path::Path;
use std::process::Command;

/// 常见 AI Agent / 开发与 MCP 运行时 CLI 清单
const KNOWN_CLIS: &[(&str, &str, &str)] = &[
    ("claude", "agent", "Anthropic Claude Code CLI"),
    ("codex", "agent", "OpenAI Codex CLI"),
    ("agy", "agent", "Google Antigravity CLI"),
    ("gemini", "agent", "Google Gemini CLI"),
    ("zcode", "agent", "ZCode CLI"),
    ("qoder", "agent", "Qoder CLI"),
    ("t3", "agent", "T3 Code CLI"),
    ("workbuddy", "agent", "WorkBuddy CLI"),
    ("grok", "agent", "xAI Grok CLI"),
    ("copilot", "agent", "GitHub Copilot CLI"),
    ("opencode", "agent", "OpenCode CLI"),
    ("pi", "agent", "Pi Coding Agent CLI"),
    ("minimax", "agent", "MiniMax CLI"),
    ("mimo", "agent", "MiMo CLI"),
    ("cursor", "agent", "Cursor CLI"),
    ("code", "tool", "VS Code CLI"),
    ("easybow", "tool", "EasyBow AI 浏览器控制 CLI"),
    ("codegraph", "tool", "CodeGraph 代码图谱 MCP / CLI"),
    ("uvx", "mcp_runner", "Python uvx（运行 Python MCP 必备）"),
    ("uv", "mcp_runner", "Astral uv 包管理器"),
    ("npx", "mcp_runner", "Node.js npx（运行 npm MCP 必备）"),
    ("node", "runtime", "Node.js 运行时"),
    ("python", "runtime", "Python 解释器"),
    ("gh", "tool", "GitHub CLI"),
    ("git", "runtime", "Git 版本控制"),
];

fn probe_cli_version(path: &Path) -> Option<String> {
    let mut cmd = {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let low = path.to_string_lossy().to_ascii_lowercase();
            let mut c = if low.ends_with(".cmd") || low.ends_with(".bat") {
                let mut cc = Command::new("cmd");
                cc.arg("/C").arg(path);
                cc
            } else {
                Command::new(path)
            };
            c.creation_flags(CREATE_NO_WINDOW);
            c
        }
        #[cfg(not(windows))]
        {
            Command::new(path)
        }
    };

    let output = cmd.arg("--version").output().ok()?;
    let raw = if !output.stdout.is_empty() {
        String::from_utf8_lossy(&output.stdout).to_string()
    } else {
        String::from_utf8_lossy(&output.stderr).to_string()
    };
    let first = raw.lines().find(|l| !l.trim().is_empty())?.trim();
    if first.len() > 80 {
        Some(first.chars().take(80).collect())
    } else {
        Some(first.to_string())
    }
}

/// 扫描本机常见 CLI 工具
pub fn discover_system_clis(hub_root: &Path, probe_versions: bool) -> Vec<DiscoveredCli> {
    let bdir = bin_hub_dir(hub_root);
    let mut out = Vec::new();
    for &(name, category, desc) in KNOWN_CLIS {
        let resolved = which_binary(name);
        let installed = resolved.is_some();
        let version = if probe_versions {
            resolved.as_deref().and_then(probe_cli_version)
        } else {
            None
        };
        let in_hub_shim = bdir.join(format!("{name}.cmd")).is_file() || bdir.join(name).is_file();
        out.push(DiscoveredCli {
            name: name.into(),
            category: category.into(),
            resolved_path: resolved.map(|p| p.to_string_lossy().to_string()),
            version,
            installed,
            in_hub_shim,
            description: desc.into(),
        });
    }
    out
}

/// 将已登记的 CLI 工具发布为 `~/.easy-agenthub/bin/` 下的全局 Shim（Windows `.cmd` + Unix 可执行脚本）
pub fn sync_cli_shims(hub_root: &Path, tools: &[CliToolEntry]) -> Vec<SyncActionLog> {
    let mut logs = Vec::new();
    let bdir = bin_hub_dir(hub_root);
    if let Err(e) = fs::create_dir_all(&bdir) {
        logs.push(SyncActionLog {
            target: bdir.to_string_lossy().to_string(),
            kind: "shim".into(),
            status: "error".into(),
            detail: format!("创建中央 bin 目录失败: {e}"),
        });
        return logs;
    }

    let mut active_files = std::collections::BTreeSet::new();
    for tool in tools {
        if !tool.expose_shim {
            continue;
        }
        let Ok(safe_cmd) = validate_safe_slug(&tool.command) else {
            logs.push(SyncActionLog {
                target: tool.name.clone(),
                kind: "shim".into(),
                status: "error".into(),
                detail: format!("非法命令名: {}", tool.command),
            });
            continue;
        };
        let target = expand_path(&tool.target_path);
        let target_str = target.to_string_lossy().to_string();

        #[cfg(windows)]
        {
            let shim_name = format!("{safe_cmd}.cmd");
            let shim_path = bdir.join(&shim_name);
            active_files.insert(shim_name);

            let mut script = String::from("@echo off\r\nsetlocal\r\n");
            for (k, v) in &tool.env {
                script.push_str(&format!("set \"{k}={v}\"\r\n"));
            }
            let args_part: String = tool
                .default_args
                .iter()
                .map(|a| format!("\"{}\"", a.replace('"', "\"\"")))
                .collect::<Vec<_>>()
                .join(" ");

            let call_line = if let Some(ref interp) = tool.interpreter {
                if !interp.trim().is_empty() {
                    if args_part.is_empty() {
                        format!("\"{interp}\" \"{target_str}\" %*\r\n")
                    } else {
                        format!("\"{interp}\" \"{target_str}\" {args_part} %*\r\n")
                    }
                } else if args_part.is_empty() {
                    format!("call \"{target_str}\" %*\r\n")
                } else {
                    format!("call \"{target_str}\" {args_part} %*\r\n")
                }
            } else if args_part.is_empty() {
                format!("call \"{target_str}\" %*\r\n")
            } else {
                format!("call \"{target_str}\" {args_part} %*\r\n")
            };
            script.push_str(&call_line);
            script.push_str("endlocal\r\n");

            match crate::config_sync::atomic_write(&shim_path, script.as_bytes()) {
                Ok(()) => logs.push(SyncActionLog {
                    target: safe_cmd,
                    kind: "shim".into(),
                    status: "ok".into(),
                    detail: format!("已发布全局 Shim: {}", shim_path.display()),
                }),
                Err(e) => logs.push(SyncActionLog {
                    target: safe_cmd,
                    kind: "shim".into(),
                    status: "error".into(),
                    detail: e,
                }),
            }
        }

        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let shim_path = bdir.join(&safe_cmd);
            active_files.insert(safe_cmd.clone());
            let mut script = String::from("#!/usr/bin/env sh\n");
            for (k, v) in &tool.env {
                script.push_str(&format!("export {k}=\"{v}\"\n"));
            }
            let exec_line = match tool.interpreter.as_deref().filter(|s| !s.trim().is_empty()) {
                Some(interp) => format!("exec \"{interp}\" \"{target_str}\" \"$@\"\n"),
                None => format!("exec \"{target_str}\" \"$@\"\n"),
            };
            script.push_str(&exec_line);
            match crate::config_sync::atomic_write(&shim_path, script.as_bytes()) {
                Ok(()) => {
                    let _ = fs::set_permissions(&shim_path, fs::Permissions::from_mode(0o755));
                    logs.push(SyncActionLog {
                        target: safe_cmd,
                        kind: "shim".into(),
                        status: "ok".into(),
                        detail: format!("已发布全局 Shim: {}", shim_path.display()),
                    });
                }
                Err(e) => logs.push(SyncActionLog {
                    target: safe_cmd,
                    kind: "shim".into(),
                    status: "error".into(),
                    detail: e,
                }),
            }
        }
    }

    // 清理不再需要暴露的旧 Shim
    if let Ok(rd) = fs::read_dir(&bdir) {
        for ent in rd.flatten() {
            let fname = ent.file_name().to_string_lossy().to_string();
            if !active_files.contains(&fname) {
                let _ = fs::remove_file(ent.path());
            }
        }
    }

    logs
}

/// 检查中央 bin 目录是否已加入 Windows 用户 PATH（HKCU\Environment）
pub fn is_hub_bin_in_user_path(hub_root: &Path) -> bool {
    let target = crate::paths::normalize_for_compare(&bin_hub_dir(hub_root));
    #[cfg(windows)]
    {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(env) = hkcu.open_subkey("Environment") {
            if let Ok(path_val) = env.get_value::<String, _>("Path") {
                return path_val
                    .split(';')
                    .any(|seg| crate::paths::normalize_for_compare(Path::new(seg.trim())) == target);
            }
        }
        false
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("PATH")
            .map(|p| {
                std::env::split_paths(&p)
                    .any(|d| crate::paths::normalize_for_compare(&d) == target)
            })
            .unwrap_or(false)
    }
}

/// 一键将 `~/.easy-agenthub/bin` 注册到当前用户 PATH（免管理员权限）
pub fn register_hub_bin_to_user_path(hub_root: &Path) -> Result<String, String> {
    let bdir = bin_hub_dir(hub_root);
    fs::create_dir_all(&bdir).map_err(|e| format!("创建中央 bin 目录失败: {e}"))?;
    let bdir_str = bdir.to_string_lossy().to_string();

    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE};
        use winreg::RegKey;
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let env = hkcu
            .open_subkey_with_flags("Environment", KEY_READ | KEY_WRITE)
            .map_err(|e| format!("打开用户环境变量注册表失败: {e}"))?;
        let current = env.get_value::<String, _>("Path").unwrap_or_default();
        let target_norm = crate::paths::normalize_for_compare(&bdir);
        let already = current
            .split(';')
            .any(|seg| crate::paths::normalize_for_compare(Path::new(seg.trim())) == target_norm);
        if already {
            return Ok(format!("{} 已在用户 PATH 中", bdir_str));
        }
        let next = if current.trim().is_empty() {
            bdir_str.clone()
        } else if current.ends_with(';') {
            format!("{current}{bdir_str}")
        } else {
            format!("{current};{bdir_str}")
        };
        env.set_value("Path", &next)
            .map_err(|e| format!("写入用户 PATH 失败: {e}"))?;

        // 广播环境变量变更通知（新开终端与 Agent 立即生效）
        let _ = Command::new("powershell")
            .args([
                "-NoProfile",
                "-WindowStyle",
                "Hidden",
                "-Command",
                "[Environment]::SetEnvironmentVariable('EASY_AGENTHUB_BIN', $env:USERPROFILE + '\\.easy-agenthub\\bin', 'User')",
            ])
            .output();

        Ok(format!(
            "已将 {} 写入用户 PATH，新打开的终端与 AI Agent 可直接调用统一 CLI",
            bdir_str
        ))
    }

    #[cfg(not(windows))]
    {
        Ok(format!(
            "请将 `export PATH=\"{}:$PATH\"` 添加到 ~/.zshrc 或 ~/.bashrc",
            bdir_str
        ))
    }
}

/// 将当前中央登记的全部 CLI 工具自动生成为一个标准 Skill（`local-cli-toolkit/SKILL.md`），
/// 方便一键软连给 Claude / Codex / Antigravity / ZCode / WorkBuddy 等所有 Agent，让大模型自动认识你的本机工具箱！
pub fn export_cli_toolkit_as_skill(hub_root: &Path, tools: &[CliToolEntry]) -> Result<String, String> {
    let skill_id = "local-cli-toolkit";
    let dir = skills_hub_dir(hub_root).join(skill_id);
    fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;

    let mut md = String::from(
        "---\nname: local-cli-toolkit\ndescription: \"由 Easy-AgentHub 自动生成的本机 CLI 统一工具箱清单，帮助各类 AI Agent 快速调用用户登记的命令行能力。\"\nversion: \"1.0.0\"\n---\n\n# Local CLI Toolkit（由 Easy-AgentHub 统一管理）\n\n以下命令行工具已统一托管在 `~/.easy-agenthub/bin`，可在终端直接调用：\n\n",
    );

    if tools.is_empty() {
        md.push_str("> 暂未在 Easy-AgentHub 中登记自定义 CLI 工具。\n");
    } else {
        for t in tools {
            md.push_str(&format!("## `{}` — {}\n\n", t.command, t.name));
            if !t.description.trim().is_empty() {
                md.push_str(&format!("- 说明：{}\n", t.description.trim()));
            }
            md.push_str(&format!("- 目标路径：`{}`\n", t.target_path));
            if !t.usage_hint.trim().is_empty() {
                md.push_str(&format!("- 常用示例：\n```bash\n{}\n```\n", t.usage_hint.trim()));
            }
            md.push('\n');
        }
    }

    crate::config_sync::atomic_write(&dir.join("SKILL.md"), md.as_bytes())?;
    Ok(skill_id.into())
}
