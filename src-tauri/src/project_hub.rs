//! 项目级能力挂载引擎（Project-Level Mounting）。
//!
//! 允许用户为单个代码仓库按需挂载指定 MCP（无损合并 `<project>/.mcp.json`）与指定 Skills
//! （在 `<project>/.claude/skills`、`<project>/.codex/skills`、`<project>/.gemini/skills` 等目录内建立免提权软连接），
//! 既不污染全局配置，又能一键干净卸载（绝不删除中央仓库真源或项目内原生非软连文件）。

use crate::config_sync::{atomic_write, backup_file, render_merged_mcp_config};
use crate::link_engine::{
    inspect_path, link_directory, points_to_source, remove_link_only, LinkInspect,
};
use crate::model::{
    AppSettings, HubState, McpConfigFormat, McpEntry, ProjectMount, ProjectMountStatus,
    SyncActionLog, SyncSummary,
};
use crate::paths::{expand_path, skills_hub_dir, validate_safe_slug};
use crate::skills_hub::list_skill_dir_entries;
use crate::store::save_hub_state;
use chrono::Local;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

/// 校验项目内相对子目录（只允许安全的项目内路径如 `.claude/skills`）
fn validate_skill_target_rel(rel: &str) -> Result<String, String> {
    let norm = rel.trim().replace('\\', "/");
    if norm.is_empty() || norm.starts_with('/') || norm.contains("..") || norm.contains(':') {
        return Err(format!("非法项目内软连子目录: {rel}"));
    }
    Ok(norm)
}

/// 探测某个项目级挂载当前的实时状态
pub fn inspect_project_mount(hub_root: &Path, mount: &ProjectMount) -> ProjectMountStatus {
    let dir = expand_path(&mount.project_dir);
    let dir_exists = dir.is_dir();
    let mcp_json_exists = dir.join(".mcp.json").is_file();
    let hub_skills = skills_hub_dir(hub_root);

    let mut linked = 0usize;
    let mut broken = 0usize;
    if dir_exists {
        for rel in &mount.skill_targets {
            let tdir = dir.join(rel);
            if !tdir.is_dir() {
                continue;
            }
            for (sid, spath) in list_skill_dir_entries(&tdir) {
                match inspect_path(&spath) {
                    LinkInspect::Junction { valid, .. } | LinkInspect::Symlink { valid, .. } => {
                        if !valid {
                            broken += 1;
                        } else if points_to_source(&spath, &hub_skills.join(&sid)) {
                            linked += 1;
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    ProjectMountStatus {
        mount: mount.clone(),
        dir_exists,
        mcp_json_exists,
        linked_skills_count: linked,
        broken_links_count: broken,
    }
}

/// 保存或新增项目级挂载定义
pub fn upsert_project_mount(
    hub_root: &Path,
    state: &mut HubState,
    mut mount: ProjectMount,
) -> Result<ProjectMount, String> {
    mount.id = validate_safe_slug(&mount.id)?;
    if mount.project_dir.trim().is_empty() {
        return Err("请选择有效的项目目录".into());
    }
    if mount.name.trim().is_empty() {
        let p = expand_path(&mount.project_dir);
        mount.name = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&mount.id)
            .to_string();
    }
    if mount.skill_targets.is_empty() {
        mount.skill_targets = vec![
            ".claude/skills".into(),
            ".codex/skills".into(),
            ".gemini/skills".into(),
        ];
    } else {
        let mut clean = Vec::new();
        for t in &mount.skill_targets {
            clean.push(validate_skill_target_rel(t)?);
        }
        mount.skill_targets = clean;
    }

    if let Some(pos) = state.project_mounts.iter().position(|m| m.id == mount.id) {
        state.project_mounts[pos] = mount.clone();
    } else {
        state.project_mounts.push(mount.clone());
    }
    save_hub_state(hub_root, state)?;
    Ok(mount)
}

/// 同步/应用指定项目级挂载（写入项目 `.mcp.json` + 建立项目内 Skills 软连接）
pub fn sync_project_mount(
    hub_root: &Path,
    state: &mut HubState,
    settings: &AppSettings,
    mount_id: &str,
) -> Result<SyncSummary, String> {
    let mount = state
        .project_mounts
        .iter()
        .find(|m| m.id == mount_id)
        .cloned()
        .ok_or_else(|| format!("未找到项目挂载配置: {mount_id}"))?;

    let proj_dir = expand_path(&mount.project_dir);
    if !proj_dir.is_dir() {
        return Err(format!("项目目录不存在: {}", proj_dir.display()));
    }

    let mut summary = SyncSummary::default();

    // 1. 同步项目根 `.mcp.json`
    if mount.write_mcp_json {
        let mcp_path = proj_dir.join(".mcp.json");
        let before = if mcp_path.is_file() {
            fs::read_to_string(&mcp_path).unwrap_or_default()
        } else {
            String::new()
        };
        let managed_ids: Vec<String> = state.mcps.iter().map(|m| m.id.clone()).collect();
        let assigned: Vec<&McpEntry> = state
            .mcps
            .iter()
            .filter(|m| mount.mcp_ids.contains(&m.id))
            .collect();

        if !assigned.is_empty() || mcp_path.is_file() {
            match render_merged_mcp_config(
                &before,
                &McpConfigFormat::JsonMcpServers,
                &managed_ids,
                &assigned,
            ) {
                Ok(after) => {
                    if before.trim() != after.trim() {
                        if settings.auto_backup && mcp_path.is_file() {
                            summary.backup_id =
                                backup_file(hub_root, &mcp_path, &format!("proj-mcp-{}", mount.id))?;
                        }
                        atomic_write(&mcp_path, after.as_bytes())?;
                        summary.total_ok += 1;
                        summary.logs.push(SyncActionLog {
                            target: format!("{}/.mcp.json", mount.name),
                            kind: "mcp".into(),
                            status: "ok".into(),
                            detail: format!("已写入 {} 个项目级 MCP", assigned.len()),
                        });
                    } else {
                        summary.total_skipped += 1;
                    }
                }
                Err(e) => {
                    summary.total_errors += 1;
                    summary.logs.push(SyncActionLog {
                        target: format!("{}/.mcp.json", mount.name),
                        kind: "mcp".into(),
                        status: "error".into(),
                        detail: e,
                    });
                }
            }
        }
    }

    // 2. 在项目的每个目标技能目录下同步 NTFS Junction / Symlink
    let hub_skills = skills_hub_dir(hub_root);
    let desired: BTreeSet<&str> = mount.skill_ids.iter().map(|s| s.as_str()).collect();

    for rel in &mount.skill_targets {
        let safe_rel = validate_skill_target_rel(rel)?;
        let target_dir = proj_dir.join(&safe_rel);
        if desired.is_empty() && !target_dir.exists() {
            continue;
        }
        if let Err(e) = fs::create_dir_all(&target_dir) {
            summary.total_errors += 1;
            summary.logs.push(SyncActionLog {
                target: format!("{}/{}", mount.name, safe_rel),
                kind: "skill".into(),
                status: "error".into(),
                detail: format!("创建目录失败: {e}"),
            });
            continue;
        }

        // 建立已勾选的软连接
        for sid in &mount.skill_ids {
            let src = hub_skills.join(sid);
            if !src.is_dir() {
                summary.total_skipped += 1;
                continue;
            }
            let dst = target_dir.join(sid);
            if points_to_source(&dst, &src) {
                summary.total_skipped += 1;
                continue;
            }
            match link_directory(&src, &dst, &settings.link_mode) {
                Ok(used) => {
                    summary.total_ok += 1;
                    summary.logs.push(SyncActionLog {
                        target: format!("{}/{}/{}", mount.name, safe_rel, sid),
                        kind: "skill".into(),
                        status: "ok".into(),
                        detail: format!("已挂载项目级 {used} 软连接"),
                    });
                }
                Err(e) => {
                    summary.total_errors += 1;
                    summary.logs.push(SyncActionLog {
                        target: format!("{}/{}/{}", mount.name, safe_rel, sid),
                        kind: "skill".into(),
                        status: "error".into(),
                        detail: e,
                    });
                }
            }
        }

        // 清理取消勾选且确实指向中央库的软连接（绝不删项目自带物理文件）
        for (existing_id, existing_path) in list_skill_dir_entries(&target_dir) {
            if desired.contains(existing_id.as_str()) {
                continue;
            }
            if points_to_source(&existing_path, &hub_skills.join(&existing_id)) {
                match remove_link_only(&existing_path) {
                    Ok(()) => {
                        summary.total_ok += 1;
                        summary.logs.push(SyncActionLog {
                            target: format!("{}/{}/{}", mount.name, safe_rel, existing_id),
                            kind: "skill".into(),
                            status: "ok".into(),
                            detail: "已卸载项目软连接".into(),
                        });
                    }
                    Err(e) => {
                        summary.total_errors += 1;
                        summary.logs.push(SyncActionLog {
                            target: format!("{}/{}/{}", mount.name, safe_rel, existing_id),
                            kind: "skill".into(),
                            status: "error".into(),
                            detail: e,
                        });
                    }
                }
            }
        }
    }

    if let Some(m) = state.project_mounts.iter_mut().find(|m| m.id == mount_id) {
        m.last_mounted_at = Some(Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
    }
    let _ = save_hub_state(hub_root, state);

    Ok(summary)
}

/// 一键安全卸载某个项目中所有指向中央仓库的 Skill 软连接
pub fn unmount_project_links(
    hub_root: &Path,
    state: &HubState,
    mount_id: &str,
) -> Result<usize, String> {
    let mount = state
        .project_mounts
        .iter()
        .find(|m| m.id == mount_id)
        .ok_or_else(|| format!("未找到项目挂载: {mount_id}"))?;
    let proj_dir = expand_path(&mount.project_dir);
    let hub_skills = skills_hub_dir(hub_root);
    let mut removed = 0usize;

    for rel in &mount.skill_targets {
        let tdir = proj_dir.join(rel);
        if !tdir.is_dir() {
            continue;
        }
        for (sid, spath) in list_skill_dir_entries(&tdir) {
            if points_to_source(&spath, &hub_skills.join(&sid)) && remove_link_only(&spath).is_ok() {
                removed += 1;
            }
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::McpTransport;
    use std::collections::BTreeMap;

    #[test]
    fn project_mount_creates_mcp_json_and_safe_skill_junctions_then_unmounts() {
        let base = std::env::temp_dir().join(format!("eah-proj-test-{}", uuid::Uuid::new_v4()));
        let hub = base.join("hub");
        let proj = base.join("demo-repo");
        let skill_src = skills_hub_dir(&hub).join("demo-skill");
        fs::create_dir_all(&skill_src).unwrap();
        fs::create_dir_all(&proj).unwrap();
        fs::write(skill_src.join("SKILL.md"), "# Shared Skill").unwrap();

        let mut state = HubState::default();
        state.mcps.push(McpEntry {
            id: "context7".into(),
            name: "Context7".into(),
            description: "docs".into(),
            transport: McpTransport::Stdio,
            command: Some("npx".into()),
            args: vec!["-y".into(), "@upstash/context7-mcp".into()],
            env: BTreeMap::new(),
            cwd: None,
            url: None,
            headers: BTreeMap::new(),
            timeout_sec: None,
            tags: vec![],
            enabled: true,
            source: "manual".into(),
        });

        let mount = ProjectMount {
            id: "demo-repo".into(),
            name: "demo-repo".into(),
            project_dir: proj.to_string_lossy().to_string(),
            mcp_ids: vec!["context7".into()],
            skill_ids: vec!["demo-skill".into()],
            skill_targets: vec![".claude/skills".into(), ".codex/skills".into()],
            write_mcp_json: true,
            preset_id: None,
            last_mounted_at: None,
        };
        upsert_project_mount(&hub, &mut state, mount).unwrap();

        let settings = AppSettings::default();
        let res = sync_project_mount(&hub, &mut state, &settings, "demo-repo").unwrap();
        assert_eq!(res.total_errors, 0);
        assert!(proj.join(".mcp.json").is_file());
        assert!(points_to_source(
            &proj.join(".claude/skills/demo-skill"),
            &skill_src
        ));
        assert!(points_to_source(
            &proj.join(".codex/skills/demo-skill"),
            &skill_src
        ));

        // 卸载软连接后，中央仓库真源必须完好无损
        let removed = unmount_project_links(&hub, &state, "demo-repo").unwrap();
        assert_eq!(removed, 2);
        assert!(skill_src.join("SKILL.md").is_file());
        assert_eq!(
            inspect_path(&proj.join(".claude/skills/demo-skill")),
            LinkInspect::Missing
        );

        let _ = fs::remove_dir_all(&base);
    }
}
