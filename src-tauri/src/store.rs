//! 中央状态持久化、本机生态探测、一键发现报告与健康体检（Doctor）引擎。

use crate::cli_hub::{is_hub_bin_in_user_path, sync_cli_shims};
use crate::config_sync::{atomic_write, read_agent_mcps, sync_agent_mcp_config};
use crate::global_hub::{ensure_default_rule, list_backups, sync_agent_rule};
use crate::link_engine::{inspect_path, points_to_source, LinkInspect};
use crate::model::{
    AgentProfile, AgentRuntimeStatus, AppSettings, DashboardSnapshot, DiscoveredMcpItem,
    DiscoveredRuleItem, DiscoveredSkillItem, DiscoveryReport, DoctorIssue, HubState, McpTransport,
    SyncActionLog, SyncSummary,
};
use crate::paths::{
    bin_hub_dir, expand_path, hub_root, hub_state_file, rules_hub_dir, settings_file,
    skills_hub_dir, which_binary,
};
use crate::registry::builtin_agents;
use crate::skills_hub::{list_skill_dir_entries, scan_all_skills, sync_agent_skills};
use chrono::Local;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub fn load_settings() -> AppSettings {
    let path = settings_file();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(s) = serde_json::from_str::<AppSettings>(&raw) {
            return s;
        }
    }
    AppSettings::default()
}

pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    let path = settings_file();
    let bytes = serde_json::to_vec_pretty(settings)
        .map_err(|e| format!("序列化设置失败: {e}"))?;
    atomic_write(&path, &bytes)
}

pub fn active_hub_root() -> PathBuf {
    let s = load_settings();
    let root = hub_root(s.hub_root_override.as_deref());
    let _ = fs::create_dir_all(&root);
    let _ = fs::create_dir_all(skills_hub_dir(&root));
    let _ = fs::create_dir_all(rules_hub_dir(&root));
    let _ = fs::create_dir_all(bin_hub_dir(&root));
    root
}

/// 加载中央仓库状态；若为首次启动或新增了内置适配器，自动无损补齐内置工具列表
pub fn load_hub_state(root: &Path) -> HubState {
    let path = hub_state_file(root);
    let mut state: HubState = if let Ok(raw) = fs::read_to_string(&path) {
        serde_json::from_str(&raw).unwrap_or_default()
    } else {
        HubState::default()
    };

    // 合并所有尚未存在的内置适配器
    let existing_ids: HashSet<String> = state.agents.iter().map(|a| a.id.clone()).collect();
    let mut changed = false;
    for builtin in builtin_agents() {
        if !existing_ids.contains(&builtin.id) {
            state.agents.push(builtin);
            changed = true;
        }
    }

    let before_rules = state.rules.len();
    ensure_default_rule(root, &mut state.rules);
    if state.rules.len() != before_rules {
        changed = true;
    }

    if changed || !path.is_file() {
        let _ = save_hub_state(root, &state);
    }
    state
}

pub fn save_hub_state(root: &Path, state: &HubState) -> Result<(), String> {
    let path = hub_state_file(root);
    let bytes = serde_json::to_vec_pretty(state)
        .map_err(|e| format!("序列化中央状态失败: {e}"))?;
    atomic_write(&path, &bytes)
}

/// 探测单个 Agent 在本机的实时安装与配置状态
pub fn inspect_agent_runtime(root: &Path, agent: &AgentProfile) -> AgentRuntimeStatus {
    let cli_resolved = agent
        .cli_binary
        .as_deref()
        .and_then(which_binary)
        .map(|p| p.to_string_lossy().to_string());

    let path_hit = agent
        .detect_paths
        .iter()
        .any(|p| expand_path(p).exists());
    let installed = path_hit || cli_resolved.is_some();

    let mcp_resolved = agent.mcp_config_path.as_deref().map(expand_path);
    let mcp_exists = mcp_resolved.as_ref().map(|p| p.is_file()).unwrap_or(false);
    let current_mcps = read_agent_mcps(agent).unwrap_or_default();
    let current_mcp_names: Vec<String> = current_mcps.iter().map(|m| m.id.clone()).collect();

    let skills_resolved = agent.skills_dir.as_deref().map(expand_path);
    let skills_exists = skills_resolved.as_ref().map(|p| p.exists()).unwrap_or(false);

    let hub_skills = skills_hub_dir(root);
    let mut linked_skills_count = 0usize;
    let mut local_only_skills_count = 0usize;
    let mut broken_links_count = 0usize;

    if let Some(ref sdir) = skills_resolved {
        if points_to_source(sdir, &hub_skills) {
            linked_skills_count = list_skill_dir_entries(&hub_skills).len();
        } else if sdir.is_dir() {
            for (sid, spath) in list_skill_dir_entries(sdir) {
                match inspect_path(&spath) {
                    LinkInspect::Junction { valid, .. } | LinkInspect::Symlink { valid, .. } => {
                        if valid {
                            linked_skills_count += 1;
                        } else {
                            broken_links_count += 1;
                        }
                    }
                    LinkInspect::RegularDir => {
                        let _ = sid;
                        local_only_skills_count += 1;
                    }
                    _ => {}
                }
            }
        }
    }

    let rules_resolved = agent.rules_file.as_deref().map(expand_path);
    let rules_link_state = match rules_resolved.as_ref() {
        None => "none".to_string(),
        Some(rp) => match inspect_path(rp) {
            LinkInspect::Missing => "missing".to_string(),
            LinkInspect::Symlink { valid, .. } => {
                if valid { "linked" } else { "broken" }.to_string()
            }
            LinkInspect::RegularFile => "local".to_string(),
            _ => "local".to_string(),
        },
    };

    AgentRuntimeStatus {
        profile: agent.clone(),
        installed,
        cli_resolved_path: cli_resolved,
        mcp_config_resolved: mcp_resolved.map(|p| p.to_string_lossy().to_string()),
        mcp_config_exists: mcp_exists,
        current_mcp_count: current_mcp_names.len(),
        current_mcp_names,
        skills_dir_resolved: skills_resolved.map(|p| p.to_string_lossy().to_string()),
        skills_dir_exists: skills_exists,
        linked_skills_count,
        local_only_skills_count,
        broken_links_count,
        rules_file_resolved: rules_resolved.map(|p| p.to_string_lossy().to_string()),
        rules_link_state,
    }
}

/// 生成仪表盘总览指标
pub fn build_dashboard_snapshot(root: &Path, state: &HubState) -> DashboardSnapshot {
    let statuses: Vec<AgentRuntimeStatus> = state
        .agents
        .iter()
        .map(|a| inspect_agent_runtime(root, a))
        .collect();
    let skills = scan_all_skills(root, &state.agents);
    let installed_agents_count = statuses.iter().filter(|s| s.installed).count();
    let skill_hub_count = skills.iter().filter(|s| s.in_hub).count();
    let duplicate_skill_count = skills
        .iter()
        .filter(|s| s.duplicate_copies.len() >= 2 || (!s.in_hub && !s.duplicate_copies.is_empty()))
        .count();
    let true_duplicate_skill_count = skills
        .iter()
        .filter(|s| s.duplicate_copies.len() >= 2)
        .count();
    let active_links_count: usize = skills
        .iter()
        .map(|s| {
            s.deployments
                .iter()
                .filter(|d| d.state == "junction" || d.state == "symlink")
                .count()
        })
        .sum();
    let broken_links_count: usize = statuses.iter().map(|s| s.broken_links_count).sum();
    let backup_count = list_backups(root).len();

    DashboardSnapshot {
        hub_root: root.to_string_lossy().to_string(),
        bin_dir: bin_hub_dir(root).to_string_lossy().to_string(),
        bin_in_user_path: is_hub_bin_in_user_path(root),
        installed_agents_count,
        total_agents_count: state.agents.len(),
        mcp_count: state.mcps.len(),
        skill_hub_count,
        duplicate_skill_count,
        true_duplicate_skill_count,
        active_links_count,
        broken_links_count,
        cli_count: state.cli_tools.len(),
        rules_count: state.rules.len(),
        providers_count: state.providers.len(),
        presets_count: state.presets.len(),
        project_mounts_count: state.project_mounts.len(),
        backup_count,
        last_sync_at: state.last_sync_at.clone(),
    }
}

/// 全机生态扫描：发现各已安装工具中现有的 MCP、Skills（含重复项）与全局规则文件
pub fn run_discovery(root: &Path, state: &HubState) -> DiscoveryReport {
    let mut report = DiscoveryReport::default();
    let existing_mcp_ids: HashSet<&str> = state.mcps.iter().map(|m| m.id.as_str()).collect();
    let mut seen_mcp_pairs: HashSet<(String, String)> = HashSet::new();

    for agent in &state.agents {
        let rt = inspect_agent_runtime(root, agent);
        if rt.installed {
            report.installed_agents += 1;
        }
        if let Ok(mcps) = read_agent_mcps(agent) {
            for m in mcps {
                if seen_mcp_pairs.insert((m.id.clone(), agent.id.clone())) {
                    let already = existing_mcp_ids.contains(m.id.as_str());
                    report.discovered_mcps.push(DiscoveredMcpItem {
                        id: m.id.clone(),
                        from_agent_id: agent.id.clone(),
                        from_agent_name: agent.name.clone(),
                        already_in_hub: already,
                        entry: m,
                    });
                }
            }
        }
        if let Some(ref rf) = agent.rules_file {
            let p = expand_path(rf);
            if p.is_file() {
                let sz = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                report.discovered_rules.push(DiscoveredRuleItem {
                    agent_id: agent.id.clone(),
                    agent_name: agent.name.clone(),
                    path: p.to_string_lossy().to_string(),
                    size_bytes: sz,
                });
            }
        }
    }

    let skills = scan_all_skills(root, &state.agents);
    for sk in skills {
        let is_dup = sk.duplicate_copies.len() >= 2;
        if is_dup {
            report.duplicate_skill_count += 1;
        }
        if !sk.in_hub || !sk.duplicate_copies.is_empty() {
            let src = sk
                .deployments
                .iter()
                .find(|d| d.state == "local_copy")
                .map(|d| d.target_path.clone())
                .unwrap_or_else(|| sk.hub_path.clone());
            report.discovered_skills.push(DiscoveredSkillItem {
                id: sk.id,
                name: sk.name,
                description: sk.description,
                from_agents: sk.duplicate_copies,
                source_path: src,
                already_in_hub: sk.in_hub,
                is_duplicate: is_dup,
            });
        }
    }

    report
}

/// 同步单个 Agent 的所有分配（MCP + Skills + Rule）
pub fn sync_single_agent(
    root: &Path,
    state: &HubState,
    settings: &AppSettings,
    agent_id: &str,
) -> Result<SyncSummary, String> {
    let agent = state
        .agents
        .iter()
        .find(|a| a.id == agent_id)
        .ok_or_else(|| format!("未找到工具: {agent_id}"))?;

    let mut summary = SyncSummary::default();

    if agent.sync_mcp && agent.mcp_config_path.is_some() {
        match sync_agent_mcp_config(root, agent, &state.mcps, settings.auto_backup) {
            Ok((changed, bak_id, msg)) => {
                if summary.backup_id.is_none() {
                    summary.backup_id = bak_id;
                }
                if changed {
                    summary.total_ok += 1;
                    summary.logs.push(SyncActionLog {
                        target: agent.name.clone(),
                        kind: "mcp".into(),
                        status: "ok".into(),
                        detail: msg,
                    });
                } else {
                    summary.total_skipped += 1;
                    summary.logs.push(SyncActionLog {
                        target: agent.name.clone(),
                        kind: "mcp".into(),
                        status: "skipped".into(),
                        detail: msg,
                    });
                }
            }
            Err(e) => {
                summary.total_errors += 1;
                summary.logs.push(SyncActionLog {
                    target: agent.name.clone(),
                    kind: "mcp".into(),
                    status: "error".into(),
                    detail: e,
                });
            }
        }
    }

    if agent.sync_skills && agent.skills_dir.is_some() {
        let skill_logs = sync_agent_skills(root, agent, &settings.link_mode, settings.auto_backup);
        for log in skill_logs {
            match log.status.as_str() {
                "ok" => summary.total_ok += 1,
                "skipped" => summary.total_skipped += 1,
                _ => summary.total_errors += 1,
            }
            summary.logs.push(log);
        }
    }

    if let Some(rule_log) = sync_agent_rule(
        root,
        agent,
        &state.rules,
        &settings.link_mode,
        settings.auto_backup,
    ) {
        match rule_log.status.as_str() {
            "ok" => summary.total_ok += 1,
            "skipped" => summary.total_skipped += 1,
            _ => summary.total_errors += 1,
        }
        summary.logs.push(rule_log);
    }

    Ok(summary)
}

/// 一键全量同步：同步所有已启用且有配置项的 Agent + 全局 CLI Shims
pub fn sync_everything(
    root: &Path,
    state: &mut HubState,
    settings: &AppSettings,
) -> SyncSummary {
    let mut total = SyncSummary::default();

    for agent in &state.agents {
        if !agent.enabled {
            continue;
        }
        let has_work = !agent.assigned_mcps.is_empty()
            || !agent.assigned_skills.is_empty()
            || agent.assigned_rule_id.is_some();
        if !has_work {
            continue;
        }
        if let Ok(part) = sync_single_agent(root, state, settings, &agent.id) {
            total.total_ok += part.total_ok;
            total.total_skipped += part.total_skipped;
            total.total_errors += part.total_errors;
            if total.backup_id.is_none() {
                total.backup_id = part.backup_id;
            }
            total.logs.extend(part.logs);
        }
    }

    let shim_logs = sync_cli_shims(root, &state.cli_tools);
    for l in shim_logs {
        match l.status.as_str() {
            "ok" => total.total_ok += 1,
            "skipped" => total.total_skipped += 1,
            _ => total.total_errors += 1,
        }
        total.logs.push(l);
    }

    state.last_sync_at = Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
    let _ = save_hub_state(root, state);
    total
}

/// 体检诊断（Doctor）：检测失效软连接、跨工具重复 Skill、缺失 MCP 运行命令、配置文件语法错误、PATH 未注册等
pub fn run_doctor(root: &Path, state: &HubState) -> Vec<DoctorIssue> {
    let mut issues = Vec::new();

    // 1. 检查重复 Skill 副本与失效软连接
    let skills = scan_all_skills(root, &state.agents);
    for sk in &skills {
        if sk.duplicate_copies.len() >= 2 {
            issues.push(DoctorIssue {
                severity: "warn".into(),
                category: "duplicate_skill".into(),
                title: format!("Skill「{}」存在 {} 份独立重复副本", sk.id, sk.duplicate_copies.len()),
                detail: format!(
                    "同时存在于：{}。修改一处无法自动同步，建议一键纳管为软连接。",
                    sk.duplicate_copies.join("、")
                ),
                target_path: Some(sk.hub_path.clone()),
                fix_hint: "前往「Skills 中央库」点击该项的「一键纳管去重」".into(),
            });
        }
        for dep in &sk.deployments {
            if dep.state == "broken" {
                issues.push(DoctorIssue {
                    severity: "error".into(),
                    category: "broken_link".into(),
                    title: format!("失效软连接：{} / {}", dep.agent_name, sk.id),
                    detail: format!(
                        "路径 {} 指向的目标已不存在（{:?}）",
                        dep.target_path, dep.points_to
                    ),
                    target_path: Some(dep.target_path.clone()),
                    fix_hint: "可点击「一键清理失效链接」移除损坏重解析点".into(),
                });
            }
        }
    }

    // 2. 检查已启用 MCP 的命令是否可执行
    let mut checked_cmds: BTreeMap<String, bool> = BTreeMap::new();
    for m in &state.mcps {
        if !m.enabled || m.transport != McpTransport::Stdio {
            continue;
        }
        if let Some(ref cmd) = m.command {
            let exists = *checked_cmds
                .entry(cmd.clone())
                .or_insert_with(|| which_binary(cmd).is_some());
            if !exists {
                issues.push(DoctorIssue {
                    severity: "error".into(),
                    category: "missing_bin".into(),
                    title: format!("MCP「{}」缺少启动命令：{}", m.name, cmd),
                    detail: format!("在系统 PATH 及常见安装位置均未找到可执行文件 `{cmd}`"),
                    target_path: None,
                    fix_hint: "请安装对应运行时（如 Node.js/npx、uv/uvx）或在 MCP 编辑中填绝对路径".into(),
                });
            }
        }
    }

    // 3. 检查已安装工具的配置文件语法是否正常
    for agent in &state.agents {
        let Some(ref raw_p) = agent.mcp_config_path else {
            continue;
        };
        let p = expand_path(raw_p);
        if !p.is_file() {
            continue;
        }
        if let Err(err) = read_agent_mcps(agent) {
            issues.push(DoctorIssue {
                severity: "error".into(),
                category: "config_syntax".into(),
                title: format!("{} 配置文件解析失败", agent.name),
                detail: err,
                target_path: Some(p.to_string_lossy().to_string()),
                fix_hint: "请检查该配置文件的 JSON/TOML 语法或从备份历史还原".into(),
            });
        }
    }

    // 4. 若用户已登记 CLI Shim，但中央 bin 未加入 PATH，给出提示
    if state.cli_tools.iter().any(|t| t.expose_shim) && !is_hub_bin_in_user_path(root) {
        issues.push(DoctorIssue {
            severity: "info".into(),
            category: "path_env".into(),
            title: "中央 CLI 目录尚未加入用户 PATH".into(),
            detail: format!("目录 {} 尚未添加到当前用户 PATH 环境变量", bin_hub_dir(root).display()),
            target_path: Some(bin_hub_dir(root).to_string_lossy().to_string()),
            fix_hint: "在「CLI 工具中心」点击「一键注册到用户 PATH」即可全局生效".into(),
        });
    }

    // 5. 检查项目级挂载的失效链接或缺失项目目录
    for pm in &state.project_mounts {
        let st = crate::project_hub::inspect_project_mount(root, pm);
        if !st.dir_exists {
            issues.push(DoctorIssue {
                severity: "warn".into(),
                category: "project_missing".into(),
                title: format!("项目挂载目录不存在：{}", pm.name),
                detail: format!("路径 {} 已移动或删除", pm.project_dir),
                target_path: Some(pm.project_dir.clone()),
                fix_hint: "前往「项目级挂载」移除或重新指定目录".into(),
            });
        } else if st.broken_links_count > 0 {
            issues.push(DoctorIssue {
                severity: "error".into(),
                category: "broken_link".into(),
                title: format!("项目「{}」存在 {} 条失效 Skill 软连接", pm.name, st.broken_links_count),
                detail: format!("项目路径 {}", pm.project_dir),
                target_path: Some(pm.project_dir.clone()),
                fix_hint: "前往「项目级挂载」点击重新同步或卸载链接".into(),
            });
        }
    }

    issues
}
