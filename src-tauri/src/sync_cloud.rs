//! 脱敏配置导出/导入 与 中央仓库 Git 云同步引擎。
//!
//! 安全红线：
//! - 严禁将任何 API Key、Auth Token、Secret、Password、Cookie 写入 `hub.sanitized.json` 或 Git 仓库；
//! - 脱敏规则将所有敏感键自动替换为 `${ENV_KEY}` 占位符，在导入合并时若本地已有真实密钥则自动保留不被占位符覆盖；
//! - Git 初始化自动写入严格 `.gitignore`，强制排除原始 `hub.json`、`backups/`、`updater/`、`update-client-id` 与所有密钥文件。

use crate::config_sync::atomic_write;
use crate::model::{GitSyncStatus, HubState};
use crate::store::save_hub_state;
use std::fs;
use std::path::Path;
use std::process::Command;

const SAFE_GITIGNORE: &str = r#"# Easy-AgentHub 安全忽略规则（自动生成：严禁提交含明文密钥的原始配置与本机缓存）
hub.json
settings.json
update-client-id
backups/
updater/
profiles/
bin/
*.key
*.pem
*.env
.env
.env.*
secrets.json
"#;

pub fn is_sensitive_key(key: &str) -> bool {
    let up = key.to_ascii_uppercase();
    [
        "KEY",
        "TOKEN",
        "SECRET",
        "PASSWORD",
        "PASSWD",
        "AUTH",
        "COOKIE",
        "CREDENTIAL",
        "BEARER",
        "PRIVATE",
    ]
    .iter()
    .any(|kw| up.contains(kw))
}

fn is_placeholder(val: &str) -> bool {
    let t = val.trim();
    t.is_empty() || (t.starts_with("${") && t.ends_with('}'))
}

/// 生成完全脱敏的中央状态副本（用于跨设备分享或安全 Git 同步）
pub fn sanitize_hub_state(state: &HubState) -> HubState {
    let mut out = state.clone();

    for m in &mut out.mcps {
        for (k, v) in m.env.iter_mut() {
            if is_sensitive_key(k) && !v.trim().is_empty() && !is_placeholder(v) {
                *v = format!("${{{}}}", k.to_ascii_uppercase());
            }
        }
        for (k, v) in m.headers.iter_mut() {
            if is_sensitive_key(k) && !v.trim().is_empty() && !is_placeholder(v) {
                let norm = k.replace('-', "_").to_ascii_uppercase();
                *v = format!("${{{norm}}}");
            }
        }
    }

    for cli in &mut out.cli_tools {
        for (k, v) in cli.env.iter_mut() {
            if is_sensitive_key(k) && !v.trim().is_empty() && !is_placeholder(v) {
                *v = format!("${{{}}}", k.to_ascii_uppercase());
            }
        }
    }

    for p in &mut out.providers {
        if !p.api_key.trim().is_empty() && !is_placeholder(&p.api_key) {
            let norm = p
                .id
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_uppercase() } else { '_' })
                .collect::<String>();
            p.api_key = format!("${{{norm}_API_KEY}}");
        }
        for (k, v) in p.extra_env.iter_mut() {
            if is_sensitive_key(k) && !v.trim().is_empty() && !is_placeholder(v) {
                *v = format!("${{{}}}", k.to_ascii_uppercase());
            }
        }
    }

    // 本机项目绝对路径不强制跨机覆盖，保留结构供参考
    out
}

/// 导出脱敏配置 JSON，同时刷新 `~/.easy-agenthub/hub.sanitized.json`
pub fn export_sanitized_bundle(hub_root: &Path, state: &HubState) -> Result<String, String> {
    let clean = sanitize_hub_state(state);
    let json = serde_json::to_string_pretty(&clean)
        .map(|s| format!("{s}\n"))
        .map_err(|e| format!("序列化脱敏配置失败: {e}"))?;
    let manifest_path = hub_root.join("hub.sanitized.json");
    atomic_write(&manifest_path, json.as_bytes())?;
    Ok(json)
}

/// 无损导入配置包（自动保留本机已填写的真实密钥，不被 `${...}` 占位符覆盖）
pub fn import_bundle_merge(
    hub_root: &Path,
    state: &mut HubState,
    raw_json: &str,
) -> Result<String, String> {
    let incoming: HubState =
        serde_json::from_str(raw_json).map_err(|e| format!("解析配置包 JSON 失败: {e}"))?;

    let mut mcps_merged = 0usize;
    for mut m in incoming.mcps {
        if let Some(existing) = state.mcps.iter_mut().find(|x| x.id == m.id) {
            // 保留本地真实 env / headers 密钥
            for (k, v) in m.env.iter_mut() {
                if is_placeholder(v) {
                    if let Some(old_v) = existing.env.get(k) {
                        *v = old_v.clone();
                    }
                }
            }
            for (k, v) in m.headers.iter_mut() {
                if is_placeholder(v) {
                    if let Some(old_v) = existing.headers.get(k) {
                        *v = old_v.clone();
                    }
                }
            }
            *existing = m;
        } else {
            state.mcps.push(m);
        }
        mcps_merged += 1;
    }

    let mut presets_merged = 0usize;
    for p in incoming.presets {
        if let Some(pos) = state.presets.iter().position(|x| x.id == p.id) {
            state.presets[pos] = p;
        } else {
            state.presets.push(p);
        }
        presets_merged += 1;
    }

    let mut clis_merged = 0usize;
    for c in incoming.cli_tools {
        if let Some(pos) = state.cli_tools.iter().position(|x| x.id == c.id) {
            state.cli_tools[pos] = c;
        } else {
            state.cli_tools.push(c);
        }
        clis_merged += 1;
    }

    let mut providers_merged = 0usize;
    for mut prov in incoming.providers {
        if let Some(existing) = state.providers.iter_mut().find(|x| x.id == prov.id) {
            if is_placeholder(&prov.api_key) && !existing.api_key.is_empty() {
                prov.api_key = existing.api_key.clone();
            }
            *existing = prov;
        } else {
            state.providers.push(prov);
        }
        providers_merged += 1;
    }

    // 合并各内置/自定义 Agent 的分配关系
    for inc_agent in incoming.agents {
        if let Some(existing) = state.agents.iter_mut().find(|a| a.id == inc_agent.id) {
            for mid in inc_agent.assigned_mcps {
                if !existing.assigned_mcps.contains(&mid) {
                    existing.assigned_mcps.push(mid);
                }
            }
            for sid in inc_agent.assigned_skills {
                if !existing.assigned_skills.contains(&sid) {
                    existing.assigned_skills.push(sid);
                }
            }
            if existing.assigned_rule_id.is_none() {
                existing.assigned_rule_id = inc_agent.assigned_rule_id;
            }
        } else if !inc_agent.builtin {
            state.agents.push(inc_agent);
        }
    }

    save_hub_state(hub_root, state)?;
    Ok(format!(
        "导入完成：合并 {mcps_merged} 个 MCP、{presets_merged} 个场景套件、{clis_merged} 个 CLI、{providers_merged} 个供应商（本机真实密钥已安全保留）"
    ))
}

fn run_git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.current_dir(dir).args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(|e| format!("执行 git 失败: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

/// 查询 `~/.easy-agenthub` 的 Git 云同步状态
pub fn git_sync_status(hub_root: &Path) -> GitSyncStatus {
    let git_available = crate::paths::which_binary("git").is_some();
    let is_repo = hub_root.join(".git").exists();
    let sanitized_manifest_exists = hub_root.join("hub.sanitized.json").is_file();

    if !git_available || !is_repo {
        return GitSyncStatus {
            git_available,
            is_repo,
            remote_url: None,
            branch: None,
            dirty_files: 0,
            last_commit: None,
            sanitized_manifest_exists,
        };
    }

    let remote_url = run_git(hub_root, &["remote", "get-url", "origin"]).ok();
    let branch = run_git(hub_root, &["rev-parse", "--abbrev-ref", "HEAD"]).ok();
    let dirty_files = run_git(hub_root, &["status", "--porcelain"])
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);
    let last_commit = run_git(hub_root, &["log", "-1", "--format=%h %s (%cr)"]).ok();

    GitSyncStatus {
        git_available,
        is_repo,
        remote_url,
        branch,
        dirty_files,
        last_commit,
        sanitized_manifest_exists,
    }
}

/// 初始化中央仓库的安全 Git 仓库（写入严格 .gitignore + 生成脱敏清单）
pub fn git_sync_init(
    hub_root: &Path,
    state: &HubState,
    remote_url: Option<&str>,
) -> Result<String, String> {
    fs::create_dir_all(hub_root).map_err(|e| format!("创建中央目录失败: {e}"))?;
    atomic_write(&hub_root.join(".gitignore"), SAFE_GITIGNORE.as_bytes())?;
    export_sanitized_bundle(hub_root, state)?;

    if !hub_root.join(".git").exists() {
        run_git(hub_root, &["init", "-b", "main"])?;
    }
    if let Some(url) = remote_url.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if run_git(hub_root, &["remote", "get-url", "origin"]).is_ok() {
            run_git(hub_root, &["remote", "set-url", "origin", url])?;
        } else {
            run_git(hub_root, &["remote", "add", "origin", url])?;
        }
    }
    Ok("已初始化脱敏 Git 仓库（自动排除明文密钥与备份目录），随时可一键备份推送".into())
}

/// 生成最新脱敏快照、提交变更并推送（若已配置 origin）
pub fn git_sync_push(
    hub_root: &Path,
    state: &HubState,
    commit_msg: Option<&str>,
) -> Result<String, String> {
    if !hub_root.join(".git").exists() {
        return Err("尚未初始化 Git 仓库，请先点击「初始化安全 Git 仓库」".into());
    }
    // 每次推送前重新确保 .gitignore 存在并刷新脱敏快照
    atomic_write(&hub_root.join(".gitignore"), SAFE_GITIGNORE.as_bytes())?;
    export_sanitized_bundle(hub_root, state)?;

    run_git(hub_root, &["add", ".gitignore", "hub.sanitized.json", "skills", "rules"])?;
    let status = run_git(hub_root, &["status", "--porcelain"])?;
    let mut committed = false;
    if !status.trim().is_empty() {
        let msg = commit_msg
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or("chore: sync Easy-AgentHub skills, rules, and sanitized manifest");
        run_git(hub_root, &["commit", "-m", msg])?;
        committed = true;
    }

    if run_git(hub_root, &["remote", "get-url", "origin"]).is_ok() {
        let branch = run_git(hub_root, &["rev-parse", "--abbrev-ref", "HEAD"])
            .unwrap_or_else(|_| "main".into());
        run_git(hub_root, &["push", "-u", "origin", &branch])?;
        Ok(if committed {
            format!("已提交脱敏快照并推送至 origin/{branch}")
        } else {
            format!("本地无新增变更，已同步推送至 origin/{branch}")
        })
    } else if committed {
        Ok("已在本地提交脱敏快照（尚未配置远端仓库 origin，配置后可一键推送至云端）".into())
    } else {
        Ok("当前中央仓库已是最新提交状态，无需重复提交".into())
    }
}

/// 从远端拉取最新 Skills/Rules 并合并脱敏清单
pub fn git_sync_pull(hub_root: &Path, state: &mut HubState) -> Result<String, String> {
    if !hub_root.join(".git").exists() {
        return Err("尚未初始化 Git 仓库".into());
    }
    let branch = run_git(hub_root, &["rev-parse", "--abbrev-ref", "HEAD"])
        .unwrap_or_else(|_| "main".into());
    run_git(hub_root, &["pull", "--rebase", "origin", &branch])?;

    let manifest = hub_root.join("hub.sanitized.json");
    if manifest.is_file() {
        let raw = fs::read_to_string(&manifest).map_err(|e| format!("读取脱敏清单失败: {e}"))?;
        let merged = import_bundle_merge(hub_root, state, &raw)?;
        Ok(format!("已从远端拉取 Skills 与规则；{merged}"))
    } else {
        Ok("已从远端拉取最新 Skills 与规则".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{McpEntry, McpTransport, ProviderProfile};
    use std::collections::BTreeMap;

    #[test]
    fn sanitize_masks_secrets_and_import_preserves_local_keys() {
        let base = std::env::temp_dir().join(format!("eah-sync-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();

        let mut state = HubState::default();
        state.mcps.push(McpEntry {
            id: "github".into(),
            name: "GitHub".into(),
            description: "".into(),
            transport: McpTransport::Stdio,
            command: Some("npx".into()),
            args: vec![],
            env: BTreeMap::from([
                ("GITHUB_TOKEN".into(), "ghp_real_secret_value".into()),
                ("LOG_LEVEL".into(), "info".into()),
            ]),
            cwd: None,
            url: None,
            headers: BTreeMap::from([("Authorization".into(), "Bearer supersecret".into())]),
            timeout_sec: None,
            tags: vec![],
            enabled: true,
            source: "manual".into(),
        });
        state.providers.push(ProviderProfile {
            id: "claude-pro".into(),
            name: "Claude".into(),
            kind: "anthropic".into(),
            base_url: "https://api.example.com".into(),
            api_key: "sk-ant-real-key-9999".into(),
            default_model: "claude-sonnet".into(),
            extra_env: BTreeMap::new(),
            notes: "".into(),
        });

        let exported = export_sanitized_bundle(&base, &state).unwrap();
        assert!(!exported.contains("ghp_real_secret_value"));
        assert!(!exported.contains("supersecret"));
        assert!(!exported.contains("sk-ant-real-key-9999"));
        assert!(exported.contains("${GITHUB_TOKEN}"));
        assert!(exported.contains("${CLAUDE_PRO_API_KEY}"));
        assert!(exported.contains("\"LOG_LEVEL\": \"info\""));

        // 再次导入该脱敏包时，本机真实密钥不得被占位符覆盖
        import_bundle_merge(&base, &mut state, &exported).unwrap();
        assert_eq!(state.mcps[0].env["GITHUB_TOKEN"], "ghp_real_secret_value");
        assert_eq!(state.providers[0].api_key, "sk-ant-real-key-9999");

        let _ = fs::remove_dir_all(&base);
    }
}
