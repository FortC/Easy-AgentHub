//! 全局配置中心：全局提示词规则（CLAUDE.md / AGENTS.md / GEMINI.md 软连/硬链）、
//! 大模型供应商配置档案分发（Claude / Codex / 环境变量）、以及时间戳快照备份与一键回滚。

use crate::config_sync::{atomic_write, backup_file};
use crate::link_engine::link_file;
use crate::model::{
    AgentProfile, BackupRecord, LinkMode, ProviderProfile, RuleProfile, SyncActionLog,
};
use crate::paths::{backups_hub_dir, expand_path, rules_hub_dir, validate_safe_slug};
use chrono::Local;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

/// 确保默认全局规则文件存在
pub fn ensure_default_rule(hub_root: &Path, rules: &mut Vec<RuleProfile>) {
    let rdir = rules_hub_dir(hub_root);
    let _ = fs::create_dir_all(&rdir);
    if !rules.is_empty() {
        return;
    }
    let filename = "global-default.md".to_string();
    let path = rdir.join(&filename);
    if !path.is_file() {
        let initial = "# 全局 AI Agent 协作规则（Easy-AgentHub 统一托管）\n\n\
- 默认使用简体中文回复，技术术语保留准确英文原文。\n\
- 修改代码前先阅读相关上下文，保持最小改动与清晰结构。\n\
- 禁止硬编码任何 API Key、Token 或私钥到仓库文件。\n\
- 完成修改后必须执行编译或单元测试验证结果。\n";
        let _ = fs::write(&path, initial);
    }
    rules.push(RuleProfile {
        id: "global-default".into(),
        name: "通用全局协作规则".into(),
        description: "可一键软连/硬链到 CLAUDE.md、AGENTS.md、GEMINI.md 等各工具全局规则文件".into(),
        filename,
        updated_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
    });
}

pub fn read_rule_content(hub_root: &Path, filename: &str) -> Result<String, String> {
    let safe = validate_safe_slug(filename)?;
    let p = rules_hub_dir(hub_root).join(safe);
    if !p.is_file() {
        return Ok(String::new());
    }
    fs::read_to_string(&p).map_err(|e| format!("读取规则文件失败: {e}"))
}

pub fn write_rule_content(hub_root: &Path, filename: &str, content: &str) -> Result<(), String> {
    let safe = validate_safe_slug(filename)?;
    let p = rules_hub_dir(hub_root).join(safe);
    atomic_write(&p, content.as_bytes())
}

/// 将指定全局规则软连 / 硬链同步到目标 Agent 的 rules_file
pub fn sync_agent_rule(
    hub_root: &Path,
    agent: &AgentProfile,
    rules: &[RuleProfile],
    link_mode: &LinkMode,
    auto_backup: bool,
) -> Option<SyncActionLog> {
    let rule_id = agent.assigned_rule_id.as_deref()?;
    let rule = rules.iter().find(|r| r.id == rule_id)?;
    let raw_target = agent.rules_file.as_deref()?;

    let source = rules_hub_dir(hub_root).join(&rule.filename);
    if !source.is_file() {
        return Some(SyncActionLog {
            target: agent.name.clone(),
            kind: "rule".into(),
            status: "error".into(),
            detail: format!("中央规则文件不存在: {}", source.display()),
        });
    }

    let target = expand_path(raw_target);
    if auto_backup && target.is_file() {
        let _ = backup_file(hub_root, &target, &format!("rule-{}", agent.id));
    }
    match link_file(&source, &target, link_mode) {
        Ok(used) => Some(SyncActionLog {
            target: agent.name.clone(),
            kind: "rule".into(),
            status: "ok".into(),
            detail: format!("已将「{}」通过 {used} 链接到 {}", rule.name, target.display()),
        }),
        Err(e) => Some(SyncActionLog {
            target: agent.name.clone(),
            kind: "rule".into(),
            status: "error".into(),
            detail: e,
        }),
    }
}

/// 将大模型供应商档案应用到指定 Agent（支持 Claude Code `~/.claude/settings.json`、Codex `~/.codex/config.toml` 或通用 JSON env）
pub fn apply_provider_to_agent(
    hub_root: &Path,
    agent: &AgentProfile,
    provider: &ProviderProfile,
    auto_backup: bool,
) -> Result<SyncActionLog, String> {
    match agent.id.as_str() {
        "claude-code" => {
            let target = expand_path(
                agent
                    .env_config_path
                    .as_deref()
                    .unwrap_or("~/.claude/settings.json"),
            );
            if auto_backup && target.is_file() {
                let _ = backup_file(hub_root, &target, "provider-claude");
            }
            let mut root: Value = if target.is_file() {
                let txt = fs::read_to_string(&target).unwrap_or_else(|_| "{}".into());
                serde_json::from_str(&txt).unwrap_or_else(|_| json!({}))
            } else {
                json!({})
            };
            let obj = root
                .as_object_mut()
                .ok_or_else(|| "settings.json 根节点不是对象".to_string())?;
            if !obj.contains_key("env") || !obj["env"].is_object() {
                obj.insert("env".into(), json!({}));
            }
            let env_obj = obj["env"].as_object_mut().unwrap();
            if !provider.base_url.trim().is_empty() {
                env_obj.insert("ANTHROPIC_BASE_URL".into(), json!(provider.base_url.trim()));
            }
            if !provider.api_key.trim().is_empty() {
                env_obj.insert("ANTHROPIC_AUTH_TOKEN".into(), json!(provider.api_key.trim()));
            }
            if !provider.default_model.trim().is_empty() {
                env_obj.insert("ANTHROPIC_MODEL".into(), json!(provider.default_model.trim()));
            }
            for (k, v) in &provider.extra_env {
                env_obj.insert(k.clone(), json!(v));
            }
            let out = serde_json::to_string_pretty(&root)
                .map(|s| format!("{s}\n"))
                .map_err(|e| format!("序列化失败: {e}"))?;
            atomic_write(&target, out.as_bytes())?;
            Ok(SyncActionLog {
                target: agent.name.clone(),
                kind: "provider".into(),
                status: "ok".into(),
                detail: format!("已将供应商「{}」同步至 {}", provider.name, target.display()),
            })
        }
        "codex" => {
            let target = expand_path(
                agent
                    .env_config_path
                    .as_deref()
                    .unwrap_or("~/.codex/config.toml"),
            );
            if auto_backup && target.is_file() {
                let _ = backup_file(hub_root, &target, "provider-codex");
            }
            let text = if target.is_file() {
                fs::read_to_string(&target).unwrap_or_default()
            } else {
                String::new()
            };
            let mut doc: toml_edit::DocumentMut = if text.trim().is_empty() {
                toml_edit::DocumentMut::new()
            } else {
                text.parse()
                    .map_err(|e| format!("解析 Codex config.toml 失败: {e}"))?
            };
            if !provider.default_model.trim().is_empty() {
                doc["model"] = toml_edit::value(provider.default_model.trim());
            }
            atomic_write(&target, doc.to_string().as_bytes())?;
            Ok(SyncActionLog {
                target: agent.name.clone(),
                kind: "provider".into(),
                status: "ok".into(),
                detail: format!("已将模型「{}」写入 {}", provider.default_model, target.display()),
            })
        }
        _ => {
            // 通用：写入到工具 env_config_path（若配置）或导出到中央 env 文件
            let target = if let Some(ref p) = agent.env_config_path {
                expand_path(p)
            } else {
                hub_root.join("profiles").join(format!("{}.env.json", agent.id))
            };
            if auto_backup && target.is_file() {
                let _ = backup_file(hub_root, &target, &format!("provider-{}", agent.id));
            }
            let mut root: Value = if target.is_file() {
                let txt = fs::read_to_string(&target).unwrap_or_else(|_| "{}".into());
                serde_json::from_str(&txt).unwrap_or_else(|_| json!({}))
            } else {
                json!({})
            };
            if let Some(obj) = root.as_object_mut() {
                obj.insert(
                    "provider".into(),
                    json!({
                        "name": provider.name,
                        "kind": provider.kind,
                        "baseUrl": provider.base_url,
                        "model": provider.default_model,
                    }),
                );
            }
            let out = serde_json::to_string_pretty(&root)
                .map(|s| format!("{s}\n"))
                .map_err(|e| format!("序列化失败: {e}"))?;
            atomic_write(&target, out.as_bytes())?;
            Ok(SyncActionLog {
                target: agent.name.clone(),
                kind: "provider".into(),
                status: "ok".into(),
                detail: format!("已写入供应商档案至 {}", target.display()),
            })
        }
    }
}

/// 列出历史快照备份记录（倒序）
pub fn list_backups(hub_root: &Path) -> Vec<BackupRecord> {
    let bdir = backups_hub_dir(hub_root);
    let mut records = Vec::new();
    let Ok(rd) = fs::read_dir(&bdir) else {
        return records;
    };
    for ent in rd.flatten() {
        let meta_path = ent.path().join("meta.json");
        if meta_path.is_file() {
            if let Ok(raw) = fs::read_to_string(&meta_path) {
                if let Ok(rec) = serde_json::from_str::<BackupRecord>(&raw) {
                    records.push(rec);
                }
            }
        }
    }
    records.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    records
}

/// 一键还原指定备份快照
pub fn restore_backup(hub_root: &Path, backup_id: &str) -> Result<String, String> {
    let safe_id = validate_safe_slug(backup_id)?;
    let meta_path = backups_hub_dir(hub_root).join(&safe_id).join("meta.json");
    let raw = fs::read_to_string(&meta_path).map_err(|e| format!("读取备份元数据失败: {e}"))?;
    let rec: BackupRecord =
        serde_json::from_str(&raw).map_err(|e| format!("解析备份元数据失败: {e}"))?;
    let src = Path::new(&rec.backup_path);
    let dst = Path::new(&rec.original_path);
    if !src.is_file() {
        return Err("备份源文件已缺失".into());
    }
    let bytes = fs::read(src).map_err(|e| format!("读取备份文件失败: {e}"))?;
    atomic_write(dst, &bytes)?;
    Ok(format!("已将备份还原至 {}", rec.original_path))
}
