//! Tauri IPC 命令层：为前端提供统一且安全的异步/同步后端调用接口。

use crate::cli_hub::{
    discover_system_clis, export_cli_toolkit_as_skill, register_hub_bin_to_user_path,
    sync_cli_shims,
};
use crate::cloud_server::{
    delete_cloud_skills, fetch_cloud_overview, probe_cloud_server, pull_config_from_cloud,
    pull_skills_from_cloud, push_config_to_cloud, push_skills_to_cloud,
};
use crate::config_sync::{
    parse_json_mcps, parse_toml_mcps, preview_agent_mcp_diff, probe_mcp_entry,
};
use crate::global_hub::{
    apply_provider_to_agent, list_backups, read_rule_content, restore_backup, write_rule_content,
};
use crate::link_engine::{inspect_path, remove_link_only, LinkInspect};
use crate::model::{
    AgentProfile, AgentRuntimeStatus, AppSettings, BackupRecord, CapabilityPreset, CliToolEntry,
    CloudBatchResult, CloudConnectionInfo, CloudOverview, CloudSyncConfig, ConfigDiffPreview,
    DashboardSnapshot, DiscoveredCli, DiscoveryReport, DoctorIssue, GitSyncStatus, HubState,
    McpEntry, McpProbeResult, ProjectMount, ProjectMountStatus, ProviderProfile, RuleProfile,
    SkillInfo, SyncActionLog, SyncSummary,
};
use crate::paths::{expand_path, rules_hub_dir, skills_hub_dir, validate_safe_slug};
use crate::presets_hub::{apply_preset_to_agents, snapshot_agent_as_preset, upsert_preset};
use crate::project_hub::{
    inspect_project_mount, sync_project_mount, unmount_project_links, upsert_project_mount,
};
use crate::registry::builtin_mcp_templates;
use crate::skills_hub::{
    adopt_skill_to_hub, create_blank_skill, import_skill_folder, read_skill_content, save_skill_md,
    scan_all_skills,
};
use crate::store::{
    active_hub_root, build_dashboard_snapshot, inspect_agent_runtime, load_hub_state,
    load_settings, run_discovery, run_doctor, save_hub_state, save_settings, sync_everything,
    sync_single_agent,
};
use crate::sync_cloud::{
    export_sanitized_bundle, git_sync_init, git_sync_pull, git_sync_push, git_sync_status,
    import_bundle_merge,
};
use chrono::Local;
use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Serialize)]
pub struct BootstrapPayload {
    pub settings: AppSettings,
    pub state: HubState,
    pub dashboard: DashboardSnapshot,
    pub agents_runtime: Vec<AgentRuntimeStatus>,
    pub skills: Vec<SkillInfo>,
    pub project_mounts_runtime: Vec<ProjectMountStatus>,
    pub mcp_templates: Vec<McpEntry>,
}

#[tauri::command]
pub fn app_bootstrap() -> Result<BootstrapPayload, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let state = load_hub_state(&root);
    let dashboard = build_dashboard_snapshot(&root, &state);
    let agents_runtime = state
        .agents
        .iter()
        .map(|a| inspect_agent_runtime(&root, a))
        .collect();
    let skills = scan_all_skills(&root, &state.agents);
    let project_mounts_runtime = state
        .project_mounts
        .iter()
        .map(|pm| inspect_project_mount(&root, pm))
        .collect();
    Ok(BootstrapPayload {
        settings,
        state,
        dashboard,
        agents_runtime,
        skills,
        project_mounts_runtime,
        mcp_templates: builtin_mcp_templates(),
    })
}

#[tauri::command]
pub fn settings_save(settings: AppSettings) -> Result<AppSettings, String> {
    save_settings(&settings)?;
    Ok(settings)
}

#[tauri::command]
pub fn discovery_scan() -> Result<DiscoveryReport, String> {
    let root = active_hub_root();
    let state = load_hub_state(&root);
    Ok(run_discovery(&root, &state))
}

#[tauri::command]
pub fn discovery_import_mcps(
    entries: Vec<McpEntry>,
    bind_source_agents: bool,
) -> Result<usize, String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let mut added = 0usize;
    for entry in entries {
        let src_agent = entry.source.strip_prefix("imported:").map(|s| s.to_string());
        if let Some(pos) = state.mcps.iter().position(|m| m.id == entry.id) {
            state.mcps[pos] = entry.clone();
        } else {
            state.mcps.push(entry.clone());
            added += 1;
        }
        if bind_source_agents {
            if let Some(aid) = src_agent {
                if let Some(agent) = state.agents.iter_mut().find(|a| a.id == aid) {
                    if !agent.assigned_mcps.contains(&entry.id) {
                        agent.assigned_mcps.push(entry.id.clone());
                    }
                }
            }
        }
    }
    save_hub_state(&root, &state)?;
    Ok(added)
}

// ---------------- Agent 管理 ----------------

#[tauri::command]
pub fn agent_upsert(profile: AgentProfile) -> Result<AgentProfile, String> {
    let safe_id = validate_safe_slug(&profile.id)?;
    let mut p = profile;
    p.id = safe_id;
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    if let Some(pos) = state.agents.iter().position(|a| a.id == p.id) {
        state.agents[pos] = p.clone();
    } else {
        state.agents.push(p.clone());
    }
    save_hub_state(&root, &state)?;
    Ok(p)
}

#[tauri::command]
pub fn agent_delete(agent_id: String) -> Result<(), String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    if let Some(pos) = state.agents.iter().position(|a| a.id == agent_id) {
        if state.agents[pos].builtin {
            return Err("内置工具不可删除，可将其设为停用".into());
        }
        state.agents.remove(pos);
        save_hub_state(&root, &state)?;
    }
    Ok(())
}

#[tauri::command]
pub fn agent_preview_mcp(agent_id: String) -> Result<ConfigDiffPreview, String> {
    let root = active_hub_root();
    let state = load_hub_state(&root);
    let agent = state
        .agents
        .iter()
        .find(|a| a.id == agent_id)
        .ok_or_else(|| format!("未找到工具: {agent_id}"))?;
    preview_agent_mcp_diff(agent, &state.mcps)
}

#[tauri::command]
pub fn agent_sync_one(agent_id: String) -> Result<SyncSummary, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let summary = sync_single_agent(&root, &state, &settings, &agent_id)?;
    state.last_sync_at = Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
    save_hub_state(&root, &state)?;
    Ok(summary)
}

#[tauri::command]
pub fn hub_sync_all() -> Result<SyncSummary, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let summary = sync_everything(&root, &mut state, &settings);
    Ok(summary)
}

#[tauri::command]
pub fn agent_read_raw_config(path: String) -> Result<String, String> {
    let p = expand_path(&path);
    if !p.is_file() {
        return Ok(String::new());
    }
    fs::read_to_string(&p).map_err(|e| format!("读取文件失败: {e}"))
}

#[tauri::command]
pub fn agent_clone_from(
    source_agent_id: String,
    target_agent_id: String,
    clone_mcps: bool,
    clone_skills: bool,
    clone_rule: bool,
    sync_now: bool,
) -> Result<SyncSummary, String> {
    if source_agent_id == target_agent_id {
        return Err("源工具与目标工具不能相同".into());
    }
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let src = state
        .agents
        .iter()
        .find(|a| a.id == source_agent_id)
        .cloned()
        .ok_or_else(|| format!("未找到源工具: {source_agent_id}"))?;
    let target = state
        .agents
        .iter_mut()
        .find(|a| a.id == target_agent_id)
        .ok_or_else(|| format!("未找到目标工具: {target_agent_id}"))?;

    if clone_mcps {
        target.assigned_mcps = src.assigned_mcps.clone();
    }
    if clone_skills {
        target.assigned_skills = src.assigned_skills.clone();
    }
    if clone_rule && src.assigned_rule_id.is_some() {
        target.assigned_rule_id = src.assigned_rule_id.clone();
    }
    let target_name = target.name.clone();
    save_hub_state(&root, &state)?;

    if sync_now {
        let res = sync_single_agent(&root, &state, &settings, &target_agent_id)?;
        state.last_sync_at = Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        let _ = save_hub_state(&root, &state);
        Ok(res)
    } else {
        Ok(SyncSummary {
            total_ok: 1,
            total_skipped: 0,
            total_errors: 0,
            backup_id: None,
            logs: vec![SyncActionLog {
                target: target_name,
                kind: "clone".into(),
                status: "ok".into(),
                detail: format!("已从 {} 克隆配置分配", src.name),
            }],
        })
    }
}

#[tauri::command]
pub fn agent_import_unmanaged_mcps(agent_id: String) -> Result<usize, String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let agent = state
        .agents
        .iter()
        .find(|a| a.id == agent_id)
        .cloned()
        .ok_or_else(|| format!("未找到工具: {agent_id}"))?;
    let disk_mcps = crate::config_sync::read_agent_mcps(&agent)?;
    let mut imported = 0usize;
    let mut newly_bound: Vec<String> = Vec::new();
    for m in disk_mcps {
        if !state.mcps.iter().any(|x| x.id == m.id) {
            newly_bound.push(m.id.clone());
            state.mcps.push(m);
            imported += 1;
        } else {
            newly_bound.push(m.id);
        }
    }
    if let Some(a) = state.agents.iter_mut().find(|x| x.id == agent_id) {
        for id in newly_bound {
            if !a.assigned_mcps.contains(&id) {
                a.assigned_mcps.push(id);
            }
        }
    }
    save_hub_state(&root, &state)?;
    Ok(imported)
}

// ---------------- MCP 管理 ----------------

#[tauri::command]
pub fn mcp_upsert(entry: McpEntry, assign_to_agents: Option<Vec<String>>) -> Result<McpEntry, String> {
    let safe_id = validate_safe_slug(&entry.id)?;
    let mut e = entry;
    e.id = safe_id;
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    if let Some(pos) = state.mcps.iter().position(|m| m.id == e.id) {
        state.mcps[pos] = e.clone();
    } else {
        state.mcps.push(e.clone());
    }
    if let Some(target_agents) = assign_to_agents {
        for agent in &mut state.agents {
            let want = target_agents.contains(&agent.id);
            let has = agent.assigned_mcps.contains(&e.id);
            if want && !has {
                agent.assigned_mcps.push(e.id.clone());
            } else if !want && has {
                agent.assigned_mcps.retain(|id| id != &e.id);
            }
        }
    }
    save_hub_state(&root, &state)?;
    Ok(e)
}

#[tauri::command]
pub fn mcp_delete(mcp_id: String) -> Result<(), String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    state.mcps.retain(|m| m.id != mcp_id);
    for a in &mut state.agents {
        a.assigned_mcps.retain(|id| id != &mcp_id);
    }
    save_hub_state(&root, &state)?;
    Ok(())
}

#[tauri::command]
pub fn mcp_parse_snippet(snippet: String) -> Result<Vec<McpEntry>, String> {
    let trimmed = snippet.trim();
    if trimmed.is_empty() {
        return Err("请粘贴 JSON 或 TOML 配置片段".into());
    }
    if trimmed.starts_with('{') {
        parse_json_mcps(trimmed, "mcpServers", "paste")
    } else {
        parse_toml_mcps(trimmed, "paste")
    }
}

#[tauri::command]
pub async fn mcp_probe(entry: McpEntry) -> Result<McpProbeResult, String> {
    tauri::async_runtime::spawn_blocking(move || probe_mcp_entry(&entry))
        .await
        .map_err(|e| format!("探测任务异常: {e}"))
}

#[tauri::command]
pub fn mcp_assign_matrix(mcp_id: String, agent_ids: Vec<String>, sync_now: bool) -> Result<SyncSummary, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let mut affected = Vec::new();
    for agent in &mut state.agents {
        let want = agent_ids.contains(&agent.id);
        let has = agent.assigned_mcps.contains(&mcp_id);
        if want && !has {
            agent.assigned_mcps.push(mcp_id.clone());
            affected.push(agent.id.clone());
        } else if !want && has {
            agent.assigned_mcps.retain(|id| id != &mcp_id);
            affected.push(agent.id.clone());
        } else if want && sync_now {
            affected.push(agent.id.clone());
        }
    }
    save_hub_state(&root, &state)?;
    let mut summary = SyncSummary::default();
    if sync_now {
        for aid in affected {
            if let Ok(part) = sync_single_agent(&root, &state, &settings, &aid) {
                summary.total_ok += part.total_ok;
                summary.total_skipped += part.total_skipped;
                summary.total_errors += part.total_errors;
                summary.logs.extend(part.logs);
            }
        }
        state.last_sync_at = Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        let _ = save_hub_state(&root, &state);
    }
    Ok(summary)
}

// ---------------- Skills 中央仓库与软连接 ----------------

#[tauri::command]
pub fn skill_adopt(skill_id: String, preferred_agent_id: Option<String>) -> Result<Vec<SyncActionLog>, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let logs = adopt_skill_to_hub(
        &root,
        &mut state.agents,
        &skill_id,
        preferred_agent_id.as_deref(),
        &settings.link_mode,
        settings.auto_backup,
    )?;
    save_hub_state(&root, &state)?;
    Ok(logs)
}

#[tauri::command]
pub fn skill_adopt_all_duplicates(only_cross_tool: Option<bool>) -> Result<Vec<SyncActionLog>, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let skills = scan_all_skills(&root, &state.agents);
    let strict_dup = only_cross_tool.unwrap_or(false);
    let mut all_logs = Vec::new();
    for sk in skills {
        let should_adopt = if strict_dup {
            sk.duplicate_copies.len() >= 2
        } else {
            !sk.duplicate_copies.is_empty()
        };
        if should_adopt {
            match adopt_skill_to_hub(
                &root,
                &mut state.agents,
                &sk.id,
                None,
                &settings.link_mode,
                settings.auto_backup,
            ) {
                Ok(logs) => all_logs.extend(logs),
                Err(e) => all_logs.push(SyncActionLog {
                    target: sk.id,
                    kind: "skill".into(),
                    status: "error".into(),
                    detail: e,
                }),
            }
        }
    }
    save_hub_state(&root, &state)?;
    Ok(all_logs)
}

#[tauri::command]
pub fn skill_adopt_batch(skill_ids: Vec<String>) -> Result<Vec<SyncActionLog>, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let mut all_logs = Vec::new();
    for sid in skill_ids {
        match adopt_skill_to_hub(
            &root,
            &mut state.agents,
            &sid,
            None,
            &settings.link_mode,
            settings.auto_backup,
        ) {
            Ok(logs) => all_logs.extend(logs),
            Err(e) => all_logs.push(SyncActionLog {
                target: sid,
                kind: "skill".into(),
                status: "error".into(),
                detail: e,
            }),
        }
    }
    save_hub_state(&root, &state)?;
    Ok(all_logs)
}

#[tauri::command]
pub fn skill_assign_matrix(
    skill_id: String,
    agent_ids: Vec<String>,
    sync_now: bool,
) -> Result<SyncSummary, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let mut affected = Vec::new();
    for agent in &mut state.agents {
        let want = agent_ids.contains(&agent.id);
        let has = agent.assigned_skills.contains(&skill_id);
        if want && !has {
            agent.assigned_skills.push(skill_id.clone());
            affected.push(agent.id.clone());
        } else if !want && has {
            agent.assigned_skills.retain(|id| id != &skill_id);
            affected.push(agent.id.clone());
        } else if want && sync_now {
            affected.push(agent.id.clone());
        }
    }
    save_hub_state(&root, &state)?;
    let mut summary = SyncSummary::default();
    if sync_now {
        for aid in affected {
            if let Ok(part) = sync_single_agent(&root, &state, &settings, &aid) {
                summary.total_ok += part.total_ok;
                summary.total_skipped += part.total_skipped;
                summary.total_errors += part.total_errors;
                summary.logs.extend(part.logs);
            }
        }
        state.last_sync_at = Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        let _ = save_hub_state(&root, &state);
    }
    Ok(summary)
}

#[tauri::command]
pub fn skill_import_folder(source_dir: String, custom_id: Option<String>) -> Result<String, String> {
    let root = active_hub_root();
    import_skill_folder(&root, Path::new(&source_dir), custom_id.as_deref())
}

#[tauri::command]
pub fn skill_create(skill_id: String, description: String) -> Result<String, String> {
    let root = active_hub_root();
    let p = create_blank_skill(&root, &skill_id, &description)?;
    Ok(p.to_string_lossy().to_string())
}

#[derive(Serialize)]
pub struct SkillDocPayload {
    pub content: String,
    pub files: Vec<String>,
}

#[tauri::command]
pub fn skill_read_doc(skill_id: String) -> Result<SkillDocPayload, String> {
    let root = active_hub_root();
    let (content, files) = read_skill_content(&root, &skill_id)?;
    Ok(SkillDocPayload { content, files })
}

#[tauri::command]
pub fn skill_save_doc(skill_id: String, content: String) -> Result<(), String> {
    let root = active_hub_root();
    save_skill_md(&root, &skill_id, &content)
}

#[tauri::command]
pub fn skill_delete_from_hub(skill_id: String) -> Result<(), String> {
    let safe_id = validate_safe_slug(&skill_id)?;
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    // 先清理所有指向中央库该 Skill 的软连接
    for agent in &mut state.agents {
        agent.assigned_skills.retain(|s| s != &safe_id);
        if let Some(ref sd) = agent.skills_dir {
            let link_path = expand_path(sd).join(&safe_id);
            if matches!(
                inspect_path(&link_path),
                LinkInspect::Junction { .. } | LinkInspect::Symlink { .. }
            ) {
                let _ = remove_link_only(&link_path);
            }
        }
    }
    let dir = skills_hub_dir(&root).join(&safe_id);
    if dir.is_dir() {
        fs::remove_dir_all(&dir).map_err(|e| format!("删除中央库 Skill 失败: {e}"))?;
    }
    save_hub_state(&root, &state)?;
    Ok(())
}

// ---------------- CLI 工具中心 ----------------

#[tauri::command]
pub async fn cli_discover(probe_versions: bool) -> Result<Vec<DiscoveredCli>, String> {
    let root = active_hub_root();
    tauri::async_runtime::spawn_blocking(move || discover_system_clis(&root, probe_versions))
        .await
        .map_err(|e| format!("扫描 CLI 异常: {e}"))
}

#[tauri::command]
pub fn cli_upsert(entry: CliToolEntry) -> Result<Vec<SyncActionLog>, String> {
    let safe_cmd = validate_safe_slug(&entry.command)?;
    let mut e = entry;
    e.command = safe_cmd;
    if e.id.trim().is_empty() {
        e.id = e.command.clone();
    }
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    if let Some(pos) = state.cli_tools.iter().position(|c| c.id == e.id) {
        state.cli_tools[pos] = e;
    } else {
        state.cli_tools.push(e);
    }
    let logs = sync_cli_shims(&root, &state.cli_tools);
    save_hub_state(&root, &state)?;
    Ok(logs)
}

#[tauri::command]
pub fn cli_delete(cli_id: String) -> Result<(), String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    state.cli_tools.retain(|c| c.id != cli_id);
    let _ = sync_cli_shims(&root, &state.cli_tools);
    save_hub_state(&root, &state)?;
    Ok(())
}

#[tauri::command]
pub fn cli_register_path() -> Result<String, String> {
    let root = active_hub_root();
    register_hub_bin_to_user_path(&root)
}

#[tauri::command]
pub fn cli_export_skill() -> Result<String, String> {
    let root = active_hub_root();
    let state = load_hub_state(&root);
    export_cli_toolkit_as_skill(&root, &state.cli_tools)
}

// ---------------- 全局规则、模型供应商与备份回滚 ----------------

#[tauri::command]
pub fn rule_read(filename: String) -> Result<String, String> {
    let root = active_hub_root();
    read_rule_content(&root, &filename)
}

#[tauri::command]
pub fn rule_save(profile: RuleProfile, content: String) -> Result<RuleProfile, String> {
    let safe_id = validate_safe_slug(&profile.id)?;
    let safe_file = validate_safe_slug(&profile.filename)?;
    let mut p = profile;
    p.id = safe_id;
    p.filename = safe_file;
    p.updated_at = Local::now().format("%Y-%m-%d %H:%M").to_string();

    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    write_rule_content(&root, &p.filename, &content)?;
    if let Some(pos) = state.rules.iter().position(|r| r.id == p.id) {
        state.rules[pos] = p.clone();
    } else {
        state.rules.push(p.clone());
    }
    save_hub_state(&root, &state)?;
    Ok(p)
}

#[tauri::command]
pub fn rule_delete(rule_id: String) -> Result<(), String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    if let Some(pos) = state.rules.iter().position(|r| r.id == rule_id) {
        let filename = state.rules[pos].filename.clone();
        state.rules.remove(pos);
        for a in &mut state.agents {
            if a.assigned_rule_id.as_deref() == Some(rule_id.as_str()) {
                a.assigned_rule_id = None;
            }
        }
        let fpath = rules_hub_dir(&root).join(&filename);
        if fpath.is_file() {
            let _ = fs::remove_file(&fpath);
        }
        save_hub_state(&root, &state)?;
    }
    Ok(())
}

#[tauri::command]
pub fn rule_apply_to_agents(rule_id: String, agent_ids: Vec<String>) -> Result<SyncSummary, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let mut summary = SyncSummary::default();

    for agent in &mut state.agents {
        if agent_ids.contains(&agent.id) {
            agent.assigned_rule_id = Some(rule_id.clone());
        }
    }
    save_hub_state(&root, &state)?;

    for aid in agent_ids {
        if let Some(agent) = state.agents.iter().find(|a| a.id == aid) {
            if let Some(log) = crate::global_hub::sync_agent_rule(
                &root,
                agent,
                &state.rules,
                &settings.link_mode,
                settings.auto_backup,
            ) {
                match log.status.as_str() {
                    "ok" => summary.total_ok += 1,
                    "skipped" => summary.total_skipped += 1,
                    _ => summary.total_errors += 1,
                }
                summary.logs.push(log);
            }
        }
    }
    Ok(summary)
}

#[tauri::command]
pub fn provider_upsert(profile: ProviderProfile) -> Result<ProviderProfile, String> {
    let safe_id = validate_safe_slug(&profile.id)?;
    let mut p = profile;
    p.id = safe_id;
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    if let Some(pos) = state.providers.iter().position(|x| x.id == p.id) {
        state.providers[pos] = p.clone();
    } else {
        state.providers.push(p.clone());
    }
    save_hub_state(&root, &state)?;
    Ok(p)
}

#[tauri::command]
pub fn provider_delete(provider_id: String) -> Result<(), String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    state.providers.retain(|p| p.id != provider_id);
    if state.active_provider_id.as_deref() == Some(provider_id.as_str()) {
        state.active_provider_id = None;
    }
    save_hub_state(&root, &state)?;
    Ok(())
}

#[tauri::command]
pub fn provider_apply(provider_id: String, agent_ids: Vec<String>) -> Result<SyncSummary, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let provider = state
        .providers
        .iter()
        .find(|p| p.id == provider_id)
        .cloned()
        .ok_or_else(|| format!("未找到供应商档案: {provider_id}"))?;

    let mut summary = SyncSummary::default();
    for aid in agent_ids {
        if let Some(agent) = state.agents.iter_mut().find(|a| a.id == aid) {
            agent.assigned_provider_id = Some(provider_id.clone());
            match apply_provider_to_agent(&root, agent, &provider, settings.auto_backup) {
                Ok(log) => {
                    summary.total_ok += 1;
                    summary.logs.push(log);
                }
                Err(e) => {
                    summary.total_errors += 1;
                    summary.logs.push(SyncActionLog {
                        target: agent.name.clone(),
                        kind: "provider".into(),
                        status: "error".into(),
                        detail: e,
                    });
                }
            }
        }
    }
    state.active_provider_id = Some(provider_id);
    save_hub_state(&root, &state)?;
    Ok(summary)
}

#[tauri::command]
pub fn backup_list() -> Result<Vec<BackupRecord>, String> {
    let root = active_hub_root();
    Ok(list_backups(&root))
}

#[tauri::command]
pub fn backup_restore(backup_id: String) -> Result<String, String> {
    let root = active_hub_root();
    restore_backup(&root, &backup_id)
}

// ---------------- 体检 Doctor & 系统辅助 ----------------

#[tauri::command]
pub fn doctor_audit() -> Result<Vec<DoctorIssue>, String> {
    let root = active_hub_root();
    let state = load_hub_state(&root);
    Ok(run_doctor(&root, &state))
}

#[tauri::command]
pub fn doctor_clean_broken_links() -> Result<usize, String> {
    let root = active_hub_root();
    let state = load_hub_state(&root);
    let skills = scan_all_skills(&root, &state.agents);
    let mut cleaned = 0usize;
    for sk in skills {
        for dep in sk.deployments {
            if dep.state == "broken" {
                let p = Path::new(&dep.target_path);
                if remove_link_only(p).is_ok() {
                    cleaned += 1;
                }
            }
        }
    }
    Ok(cleaned)
}

#[tauri::command]
pub fn os_open_path(path: String) -> Result<(), String> {
    let p = expand_path(&path);
    let target = if p.exists() {
        p
    } else if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
        parent.to_path_buf()
    } else {
        p
    };
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("打开资源管理器失败: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("打开目录失败: {e}"))?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("打开目录失败: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub fn os_open_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://") && !url.starts_with("http://") && !url.starts_with("mailto:") {
        return Err("仅允许打开 http(s) 或 mailto 链接".into());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("打开链接失败: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("打开链接失败: {e}"))?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("打开链接失败: {e}"))?;
    }
    Ok(())
}

// ---------------- 场景能力套件 (Presets) ----------------

#[tauri::command]
pub fn preset_upsert(preset: CapabilityPreset) -> Result<CapabilityPreset, String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    upsert_preset(&root, &mut state, preset)
}

#[tauri::command]
pub fn preset_delete(preset_id: String) -> Result<(), String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    state.presets.retain(|p| p.id != preset_id);
    save_hub_state(&root, &state)
}

#[tauri::command]
pub fn preset_snapshot_agent(
    agent_id: String,
    preset_id: String,
    name: String,
    description: String,
) -> Result<CapabilityPreset, String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    snapshot_agent_as_preset(&root, &mut state, &agent_id, &preset_id, &name, &description)
}

#[tauri::command]
pub fn preset_apply(
    preset_id: String,
    agent_ids: Vec<String>,
    replace_mode: bool,
    sync_now: bool,
) -> Result<SyncSummary, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    apply_preset_to_agents(
        &root,
        &mut state,
        &settings,
        &preset_id,
        &agent_ids,
        replace_mode,
        sync_now,
    )
}

// ---------------- 项目级能力挂载 (Project Mounts) ----------------

#[tauri::command]
pub fn project_mount_upsert(mount: ProjectMount) -> Result<ProjectMount, String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    upsert_project_mount(&root, &mut state, mount)
}

#[tauri::command]
pub fn project_mount_delete(mount_id: String, clean_links: bool) -> Result<usize, String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    let removed = if clean_links {
        unmount_project_links(&root, &state, &mount_id).unwrap_or(0)
    } else {
        0
    };
    state.project_mounts.retain(|m| m.id != mount_id);
    save_hub_state(&root, &state)?;
    Ok(removed)
}

#[tauri::command]
pub fn project_mount_sync(mount_id: String) -> Result<SyncSummary, String> {
    let settings = load_settings();
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    sync_project_mount(&root, &mut state, &settings, &mount_id)
}

#[tauri::command]
pub fn project_mount_unmount(mount_id: String) -> Result<usize, String> {
    let root = active_hub_root();
    let state = load_hub_state(&root);
    unmount_project_links(&root, &state, &mount_id)
}

// ---------------- 脱敏导入导出 & Git 云同步 ----------------

#[tauri::command]
pub fn cloud_export_sanitized() -> Result<String, String> {
    let root = active_hub_root();
    let state = load_hub_state(&root);
    export_sanitized_bundle(&root, &state)
}

#[tauri::command]
pub fn cloud_import_bundle(raw_json: String) -> Result<String, String> {
    let root = active_hub_root();
    let mut state = load_hub_state(&root);
    import_bundle_merge(&root, &mut state, &raw_json)
}

#[tauri::command]
pub fn cloud_git_status() -> Result<GitSyncStatus, String> {
    let root = active_hub_root();
    Ok(git_sync_status(&root))
}

#[tauri::command]
pub fn cloud_git_init(remote_url: Option<String>) -> Result<String, String> {
    let root = active_hub_root();
    let state = load_hub_state(&root);
    git_sync_init(&root, &state, remote_url.as_deref())
}

#[tauri::command]
pub async fn cloud_git_push(commit_msg: Option<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = active_hub_root();
        let state = load_hub_state(&root);
        git_sync_push(&root, &state, commit_msg.as_deref())
    })
    .await
    .map_err(|e| format!("Git 推送任务异常: {e}"))?
}

#[tauri::command]
pub async fn cloud_git_pull() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = active_hub_root();
        let mut state = load_hub_state(&root);
        git_sync_pull(&root, &mut state)
    })
    .await
    .map_err(|e| format!("Git 拉取任务异常: {e}"))?
}

// ---------------- 自建云端多机同步服务器 (Cloud Sync Server) ----------------

#[tauri::command]
pub fn cloud_server_save_config(mut config: CloudSyncConfig) -> Result<CloudSyncConfig, String> {
    config.server_url = config.server_url.trim().to_string();
    config.token = config.token.trim().to_string();
    config.namespace = crate::cloud_server::validate_namespace(&config.namespace)?;
    config.device_name = config.device_name.trim().to_string();
    if config.device_name.is_empty() {
        config.device_name = CloudSyncConfig::default().device_name;
    }
    let mut settings = load_settings();
    if settings.cloud_sync.server_url != config.server_url {
        config.resolved_url = None;
    }
    settings.cloud_sync = config.clone();
    save_settings(&settings)?;
    Ok(config)
}

#[tauri::command]
pub async fn cloud_server_test(config: Option<CloudSyncConfig>) -> Result<CloudConnectionInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut settings = load_settings();
        let mut cfg = config.unwrap_or_else(|| settings.cloud_sync.clone());
        cfg.server_url = cfg.server_url.trim().to_string();
        cfg.token = cfg.token.trim().to_string();
        cfg.namespace = crate::cloud_server::validate_namespace(&cfg.namespace)?;
        if cfg.device_name.trim().is_empty() {
            cfg.device_name = CloudSyncConfig::default().device_name;
        }
        let info = probe_cloud_server(&cfg)?;
        if info.ok {
            cfg.resolved_url = Some(info.resolved_url.clone());
            settings.cloud_sync = cfg;
            let _ = save_settings(&settings);
        }
        Ok(info)
    })
    .await
    .map_err(|e| format!("连接测试任务异常: {e}"))?
}

#[tauri::command]
pub async fn cloud_server_overview(config: Option<CloudSyncConfig>) -> Result<CloudOverview, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut settings = load_settings();
        let cfg = config.unwrap_or_else(|| settings.cloud_sync.clone());
        let root = active_hub_root();
        let state = load_hub_state(&root);
        let overview = fetch_cloud_overview(&root, &state, &cfg)?;
        if settings.cloud_sync.resolved_url.as_deref() != Some(overview.resolved_url.as_str()) {
            settings.cloud_sync.resolved_url = Some(overview.resolved_url.clone());
            let _ = save_settings(&settings);
        }
        Ok(overview)
    })
    .await
    .map_err(|e| format!("拉取云端比对目录异常: {e}"))?
}

#[tauri::command]
pub async fn cloud_server_push_skills(skill_ids: Vec<String>) -> Result<CloudBatchResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut settings = load_settings();
        let root = active_hub_root();
        let state = load_hub_state(&root);
        let res = push_skills_to_cloud(&root, &state, &settings.cloud_sync, &skill_ids)?;
        if res.total_ok > 0 {
            settings.cloud_sync.last_cloud_sync_at =
                Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
            let _ = save_settings(&settings);
        }
        Ok(res)
    })
    .await
    .map_err(|e| format!("推送 Skills 到云端任务异常: {e}"))?
}

#[tauri::command]
pub async fn cloud_server_pull_skills(
    skill_ids: Vec<String>,
    auto_link_agents: Option<Vec<String>>,
) -> Result<CloudBatchResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut settings = load_settings();
        let root = active_hub_root();
        let mut state = load_hub_state(&root);
        let cfg = settings.cloud_sync.clone();
        let res = pull_skills_from_cloud(
            &root,
            &mut state,
            &settings,
            &cfg,
            &skill_ids,
            auto_link_agents.as_deref(),
        )?;
        if res.total_ok > 0 {
            settings.cloud_sync.last_cloud_sync_at =
                Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
            let _ = save_settings(&settings);
        }
        Ok(res)
    })
    .await
    .map_err(|e| format!("从云端下载 Skills 任务异常: {e}"))?
}

#[tauri::command]
pub async fn cloud_server_delete_skills(skill_ids: Vec<String>) -> Result<CloudBatchResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let settings = load_settings();
        delete_cloud_skills(&settings.cloud_sync, &skill_ids)
    })
    .await
    .map_err(|e| format!("删除云端 Skills 任务异常: {e}"))?
}

#[tauri::command]
pub async fn cloud_server_push_config() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut settings = load_settings();
        let root = active_hub_root();
        let state = load_hub_state(&root);
        let msg = push_config_to_cloud(&root, &state, &settings.cloud_sync)?;
        settings.cloud_sync.last_cloud_sync_at =
            Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        let _ = save_settings(&settings);
        Ok(msg)
    })
    .await
    .map_err(|e| format!("推送配置到云端任务异常: {e}"))?
}

#[tauri::command]
pub async fn cloud_server_pull_config(sync_after: bool) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut settings = load_settings();
        let root = active_hub_root();
        let mut state = load_hub_state(&root);
        let cfg = settings.cloud_sync.clone();
        let msg = pull_config_from_cloud(&root, &mut state, &settings, &cfg, sync_after)?;
        settings.cloud_sync.last_cloud_sync_at =
            Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        let _ = save_settings(&settings);
        Ok(msg)
    })
    .await
    .map_err(|e| format!("拉取云端配置任务异常: {e}"))?
}
