//! 场景能力套件（Capability Presets）引擎。
//!
//! 解决多 Agent 工具下「全量挂载导致上下文 Token 膨胀、工具选择变慢」问题：
//! 支持将一组 MCP + Skills + 全局规则打包为命名场景套件，并按「追加挂载」或「独占切换」一键应用至任意工具，
//! 也可直接把某个已调教好的 Agent 当前配置快照另存为套件，秒级克隆给其他 AI 工具。

use crate::model::{AppSettings, CapabilityPreset, HubState, SyncActionLog, SyncSummary};
use crate::paths::validate_safe_slug;
use crate::store::{save_hub_state, sync_single_agent};
use chrono::Local;
use std::path::Path;

/// 新增或更新场景套件
pub fn upsert_preset(root: &Path, state: &mut HubState, mut preset: CapabilityPreset) -> Result<CapabilityPreset, String> {
    preset.id = validate_safe_slug(&preset.id)?;
    if preset.name.trim().is_empty() {
        preset.name = preset.id.clone();
    }
    if preset.color.trim().is_empty() {
        preset.color = "#5b7cff".into();
    }
    preset.updated_at = Local::now().format("%Y-%m-%d %H:%M").to_string();
    if let Some(pos) = state.presets.iter().position(|p| p.id == preset.id) {
        state.presets[pos] = preset.clone();
    } else {
        state.presets.push(preset.clone());
    }
    save_hub_state(root, state)?;
    Ok(preset)
}

/// 将指定 Agent 的当前 MCP + Skills + 规则快照保存为一个可复用场景套件
pub fn snapshot_agent_as_preset(
    root: &Path,
    state: &mut HubState,
    agent_id: &str,
    preset_id: &str,
    name: &str,
    description: &str,
) -> Result<CapabilityPreset, String> {
    let agent = state
        .agents
        .iter()
        .find(|a| a.id == agent_id)
        .ok_or_else(|| format!("未找到工具: {agent_id}"))?
        .clone();

    let preset = CapabilityPreset {
        id: validate_safe_slug(preset_id)?,
        name: if name.trim().is_empty() {
            format!("{} 套件快照", agent.name)
        } else {
            name.trim().to_string()
        },
        description: if description.trim().is_empty() {
            format!("从 {} 快照生成的能力组合包", agent.name)
        } else {
            description.trim().to_string()
        },
        color: agent.color,
        mcp_ids: agent.assigned_mcps,
        skill_ids: agent.assigned_skills,
        rule_id: agent.assigned_rule_id,
        tags: vec![agent.id],
        updated_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
    };
    upsert_preset(root, state, preset)
}

/// 将场景套件应用到一个或多个 Agent（replace_mode = true 为独占切换，false 为追加挂载）
pub fn apply_preset_to_agents(
    root: &Path,
    state: &mut HubState,
    settings: &AppSettings,
    preset_id: &str,
    agent_ids: &[String],
    replace_mode: bool,
    sync_now: bool,
) -> Result<SyncSummary, String> {
    let preset = state
        .presets
        .iter()
        .find(|p| p.id == preset_id)
        .cloned()
        .ok_or_else(|| format!("未找到场景套件: {preset_id}"))?;

    let mut applied_agents = Vec::new();
    for agent in &mut state.agents {
        if !agent_ids.contains(&agent.id) {
            continue;
        }
        if replace_mode {
            agent.assigned_mcps = preset.mcp_ids.clone();
            agent.assigned_skills = preset.skill_ids.clone();
            if preset.rule_id.is_some() {
                agent.assigned_rule_id = preset.rule_id.clone();
            }
        } else {
            for mid in &preset.mcp_ids {
                if !agent.assigned_mcps.contains(mid) {
                    agent.assigned_mcps.push(mid.clone());
                }
            }
            for sid in &preset.skill_ids {
                if !agent.assigned_skills.contains(sid) {
                    agent.assigned_skills.push(sid.clone());
                }
            }
            if preset.rule_id.is_some() {
                agent.assigned_rule_id = preset.rule_id.clone();
            }
        }
        applied_agents.push(agent.id.clone());
    }

    if applied_agents.is_empty() {
        return Err("请至少选择一个目标 AI 工具".into());
    }
    save_hub_state(root, state)?;

    let mut summary = SyncSummary::default();
    if sync_now {
        for aid in &applied_agents {
            match sync_single_agent(root, state, settings, aid) {
                Ok(part) => {
                    summary.total_ok += part.total_ok;
                    summary.total_skipped += part.total_skipped;
                    summary.total_errors += part.total_errors;
                    if summary.backup_id.is_none() {
                        summary.backup_id = part.backup_id;
                    }
                    summary.logs.extend(part.logs);
                }
                Err(e) => {
                    summary.total_errors += 1;
                    summary.logs.push(SyncActionLog {
                        target: aid.clone(),
                        kind: "preset".into(),
                        status: "error".into(),
                        detail: e,
                    });
                }
            }
        }
        state.last_sync_at = Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        let _ = save_hub_state(root, state);
    } else {
        summary.total_ok = applied_agents.len();
        summary.logs.push(SyncActionLog {
            target: preset.name,
            kind: "preset".into(),
            status: "ok".into(),
            detail: format!(
                "已{}应用至 {} 个工具的分配列表",
                if replace_mode { "独占" } else { "追加" },
                applied_agents.len()
            ),
        });
    }

    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::builtin_agents;

    #[test]
    fn preset_append_and_replace_modes_work() {
        let base = std::env::temp_dir().join(format!("eah-preset-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&base).unwrap();
        let mut state = HubState::default();
        state.agents = builtin_agents();
        state.agents[0].assigned_mcps = vec!["existing-mcp".into()];
        state.agents[0].assigned_skills = vec!["existing-skill".into()];

        let preset = CapabilityPreset {
            id: "dev-lite".into(),
            name: "开发精简包".into(),
            description: "低 Token 消耗开发组合".into(),
            color: "#38bdf8".into(),
            mcp_ids: vec!["context7".into()],
            skill_ids: vec!["frontend-design".into()],
            rule_id: Some("global-default".into()),
            tags: vec![],
            updated_at: String::new(),
        };
        upsert_preset(&base, &mut state, preset).unwrap();

        let settings = AppSettings::default();
        let aid = state.agents[0].id.clone();

        // 追加模式：保留已有项 + 加入新项
        apply_preset_to_agents(&base, &mut state, &settings, "dev-lite", &[aid.clone()], false, false).unwrap();
        assert_eq!(state.agents[0].assigned_mcps, vec!["existing-mcp", "context7"]);
        assert_eq!(state.agents[0].assigned_skills, vec!["existing-skill", "frontend-design"]);

        // 独占模式：精准替换为套件内容
        apply_preset_to_agents(&base, &mut state, &settings, "dev-lite", &[aid], true, false).unwrap();
        assert_eq!(state.agents[0].assigned_mcps, vec!["context7"]);
        assert_eq!(state.agents[0].assigned_skills, vec!["frontend-design"]);
        assert_eq!(state.agents[0].assigned_rule_id.as_deref(), Some("global-default"));

        let _ = std::fs::remove_dir_all(&base);
    }
}
