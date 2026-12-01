//! Skills 中央仓库与多工具软连接 / 去重纳管引擎。
//!
//! 设计原则：
//! - 中央唯一真源：`~/.easy-agenthub/skills/<skill-id>/`
//! - 每个 Agent 的 `skills/` 目录下，默认采用「逐 Skill 独立 NTFS Junction / Symlink」（`PerSkill`），
//!   绝不干扰 `.system` 等工具内置系统目录；也支持整目录联接（`WholeDir`）。
//! - 扫描本机全部 Agent 工具的 `skills/` 目录，自动识别独立物理副本与跨工具重复 Skill，
//!   提供「一键纳管（Adopt to Hub）」：先备份旧副本 → 迁入中央库 → 原位替换为 Junction 软连接。

use crate::link_engine::{
    copy_dir_recursive, dir_stats, inspect_path, link_directory, points_to_source,
    remove_link_only, LinkInspect,
};
use crate::model::{
    AgentProfile, LinkMode, LinkTargetState, SkillInfo, SkillLinkGranularity, SyncActionLog,
};
use crate::paths::{backups_hub_dir, expand_path, skills_hub_dir, validate_safe_slug};
use chrono::{DateTime, Local};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// 从 SKILL.md（或 skill.md）解析 YAML Frontmatter 的 name / description / version
pub fn parse_skill_meta(skill_dir: &Path) -> (String, String, Option<String>, bool) {
    let fallback_name = skill_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("unnamed-skill")
        .to_string();

    let md_path = if skill_dir.join("SKILL.md").is_file() {
        Some(skill_dir.join("SKILL.md"))
    } else if skill_dir.join("skill.md").is_file() {
        Some(skill_dir.join("skill.md"))
    } else {
        None
    };

    let Some(p) = md_path else {
        return (fallback_name, String::new(), None, false);
    };

    let text = fs::read_to_string(&p).unwrap_or_default();
    let mut name = fallback_name;
    let mut description = String::new();
    let mut version: Option<String> = None;

    if let Some(rest) = text
        .strip_prefix("---\r\n")
        .or_else(|| text.strip_prefix("---\n"))
    {
        if let Some(end_idx) = rest.find("\n---").or_else(|| rest.find("\r\n---")) {
            let yaml_part = &rest[..end_idx];
            if let Ok(val) = serde_yaml::from_str::<serde_yaml::Value>(yaml_part) {
                if let Some(n) = val.get("name").and_then(|v| v.as_str()) {
                    if !n.trim().is_empty() {
                        name = n.trim().to_string();
                    }
                }
                if let Some(d) = val.get("description").and_then(|v| v.as_str()) {
                    description = d.trim().to_string();
                }
                if let Some(v) = val.get("version").and_then(|v| v.as_str()) {
                    version = Some(v.trim().to_string());
                }
            }
        }
    }

    // 若 frontmatter 无描述，取正文首行非标题文字
    if description.is_empty() {
        for line in text.lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with("---") || l.starts_with('#') {
                continue;
            }
            if l.contains(':') && l.len() < 40 {
                continue;
            }
            description = l.chars().take(180).collect();
            break;
        }
    }

    (name, description, version, true)
}

/// 列出某个 skills 目录下的直接子 Skill 目录名（跳过隐藏目录如 `.system`）
pub fn list_skill_dir_entries(skills_dir: &Path) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(skills_dir) else {
        return out;
    };
    for ent in rd.flatten() {
        let name = ent.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with('_') {
            continue;
        }
        let path = ent.path();
        match inspect_path(&path) {
            LinkInspect::RegularDir
            | LinkInspect::Junction { .. }
            | LinkInspect::Symlink { .. } => {
                out.push((name, path));
            }
            _ => {}
        }
    }
    out.sort_by(|a, b| a.0.to_ascii_lowercase().cmp(&b.0.to_ascii_lowercase()));
    out
}

/// 扫描中央仓库 + 所有 Agent 的 skills 目录，汇总全部 Skill（含软连接状态与重复副本检测）
pub fn scan_all_skills(hub_root: &Path, agents: &[AgentProfile]) -> Vec<SkillInfo> {
    let hub_skills = skills_hub_dir(hub_root);
    let _ = fs::create_dir_all(&hub_skills);

    let mut all_ids: BTreeSet<String> = BTreeSet::new();
    let mut first_local_source: BTreeMap<String, PathBuf> = BTreeMap::new();

    for (id, _) in list_skill_dir_entries(&hub_skills) {
        all_ids.insert(id);
    }

    // 记录各 Agent 中的 Skills（去重同一物理路径的 skills_dir，如 vscode 和 copilot-cli 共用 ~/.copilot/skills）
    for agent in agents {
        let Some(ref raw_dir) = agent.skills_dir else {
            continue;
        };
        let dir = expand_path(raw_dir);
        if !dir.exists() {
            continue;
        }
        for (id, path) in list_skill_dir_entries(&dir) {
            all_ids.insert(id.clone());
            first_local_source.entry(id).or_insert(path);
        }
    }

    let mut result = Vec::new();
    for id in all_ids {
        let hub_path = hub_skills.join(&id);
        let in_hub = hub_path.is_dir();
        let meta_dir = if in_hub {
            hub_path.clone()
        } else {
            first_local_source
                .get(&id)
                .cloned()
                .unwrap_or_else(|| hub_path.clone())
        };

        let (name, description, version, has_skill_md) = parse_skill_meta(&meta_dir);
        let (file_count, size_bytes) = if meta_dir.exists() {
            dir_stats(&meta_dir)
        } else {
            (0, 0)
        };
        let modified_at = fs::metadata(&meta_dir)
            .and_then(|m| m.modified())
            .ok()
            .map(|t| {
                let dt: DateTime<Local> = t.into();
                dt.format("%Y-%m-%d %H:%M").to_string()
            })
            .unwrap_or_default();

        let mut deployments = Vec::new();
        let mut duplicate_copies = Vec::new();

        for agent in agents {
            let Some(ref raw_dir) = agent.skills_dir else {
                continue;
            };
            let dir = expand_path(raw_dir);
            let target = dir.join(&id);

            // 检查是否整目录已联接到中央库
            if points_to_source(&dir, &hub_skills) && in_hub {
                deployments.push(LinkTargetState {
                    agent_id: agent.id.clone(),
                    agent_name: agent.name.clone(),
                    target_path: target.to_string_lossy().to_string(),
                    state: "junction".into(),
                    points_to: Some(hub_path.to_string_lossy().to_string()),
                    matches_hub: true,
                });
                continue;
            }

            let inspect = inspect_path(&target);
            match inspect {
                LinkInspect::Missing => {}
                LinkInspect::Junction { target: t, valid } => {
                    let matches = valid && in_hub && points_to_source(&target, &hub_path);
                    deployments.push(LinkTargetState {
                        agent_id: agent.id.clone(),
                        agent_name: agent.name.clone(),
                        target_path: target.to_string_lossy().to_string(),
                        state: if valid { "junction" } else { "broken" }.into(),
                        points_to: Some(t.to_string_lossy().to_string()),
                        matches_hub: matches,
                    });
                }
                LinkInspect::Symlink { target: t, valid } => {
                    let matches = valid && in_hub && points_to_source(&target, &hub_path);
                    deployments.push(LinkTargetState {
                        agent_id: agent.id.clone(),
                        agent_name: agent.name.clone(),
                        target_path: target.to_string_lossy().to_string(),
                        state: if valid { "symlink" } else { "broken" }.into(),
                        points_to: Some(t.to_string_lossy().to_string()),
                        matches_hub: matches,
                    });
                }
                LinkInspect::RegularDir => {
                    duplicate_copies.push(agent.id.clone());
                    deployments.push(LinkTargetState {
                        agent_id: agent.id.clone(),
                        agent_name: agent.name.clone(),
                        target_path: target.to_string_lossy().to_string(),
                        state: "local_copy".into(),
                        points_to: None,
                        matches_hub: false,
                    });
                }
                LinkInspect::RegularFile => {
                    deployments.push(LinkTargetState {
                        agent_id: agent.id.clone(),
                        agent_name: agent.name.clone(),
                        target_path: target.to_string_lossy().to_string(),
                        state: "conflict".into(),
                        points_to: None,
                        matches_hub: false,
                    });
                }
            }
        }

        result.push(SkillInfo {
            id,
            name,
            description,
            version,
            hub_path: hub_path.to_string_lossy().to_string(),
            in_hub,
            has_skill_md,
            file_count,
            size_bytes,
            modified_at,
            deployments,
            duplicate_copies,
        });
    }

    // 优先展示中央库中已纳管 + 有重复副本待整理的条目
    result.sort_by(|a, b| {
        b.in_hub
            .cmp(&a.in_hub)
            .then_with(|| b.duplicate_copies.len().cmp(&a.duplicate_copies.len()))
            .then_with(|| a.id.to_ascii_lowercase().cmp(&b.id.to_ascii_lowercase()))
    });
    result
}

/// 备份目录到 ~/.easy-agenthub/backups/
fn backup_directory(hub_root: &Path, dir: &Path, label: &str) -> Result<String, String> {
    let bdir = backups_hub_dir(hub_root);
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let short_id = &uuid::Uuid::new_v4().simple().to_string()[..6];
    let safe_label: String = label
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let id = format!("{stamp}_skill_{safe_label}_{short_id}");
    let dest = bdir.join(&id).join(
        dir.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("skill"),
    );
    copy_dir_recursive(dir, &dest)?;
    Ok(id)
}

/// 一键纳管并去重：把散落在各个 Agent 目录里的某个 Skill 收归 `~/.easy-agenthub/skills/<id>`，
/// 并将所有已存在的本地物理副本（先备份！）原地替换为指向中央库的软连接（Junction/Symlink）。
/// 返回受影响的 agent_id 列表。
pub fn adopt_skill_to_hub(
    hub_root: &Path,
    agents: &mut [AgentProfile],
    skill_id: &str,
    preferred_agent_id: Option<&str>,
    link_mode: &LinkMode,
    auto_backup: bool,
) -> Result<Vec<SyncActionLog>, String> {
    let safe_id = validate_safe_slug(skill_id)?;
    let hub_skills = skills_hub_dir(hub_root);
    fs::create_dir_all(&hub_skills).map_err(|e| format!("创建中央 Skills 目录失败: {e}"))?;
    let hub_target = hub_skills.join(&safe_id);

    let mut logs = Vec::new();

    // 1. 若中央库尚无此 Skill，选择最佳来源复制入库
    if !hub_target.is_dir() {
        let mut chosen: Option<(String, PathBuf)> = None;
        if let Some(pref) = preferred_agent_id {
            if let Some(a) = agents.iter().find(|a| a.id == pref) {
                if let Some(ref sd) = a.skills_dir {
                    let cand = expand_path(sd).join(&safe_id);
                    if cand.is_dir() {
                        chosen = Some((a.name.clone(), cand));
                    }
                }
            }
        }
        if chosen.is_none() {
            // 按最近修改时间挑最新版本
            let mut best_mtime = std::time::SystemTime::UNIX_EPOCH;
            for a in agents.iter() {
                let Some(ref sd) = a.skills_dir else {
                    continue;
                };
                let cand = expand_path(sd).join(&safe_id);
                if matches!(inspect_path(&cand), LinkInspect::RegularDir) {
                    let mt = fs::metadata(&cand)
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                    if chosen.is_none() || mt > best_mtime {
                        best_mtime = mt;
                        chosen = Some((a.name.clone(), cand));
                    }
                }
            }
        }
        let Some((from_name, src_dir)) = chosen else {
            return Err(format!("未找到可纳管的本地 Skill 目录: {safe_id}"));
        };
        copy_dir_recursive(&src_dir, &hub_target)?;
        logs.push(SyncActionLog {
            target: hub_target.to_string_lossy().to_string(),
            kind: "skill".into(),
            status: "ok".into(),
            detail: format!("已从 {from_name} 复制入中央仓库"),
        });
    }

    // 2. 遍历所有工具：把原本存有实体副本的位置替换为指向中央库的软连接，并自动加入 assigned_skills
    let mut visited_paths: BTreeSet<String> = BTreeSet::new();
    for agent in agents.iter_mut() {
        let Some(ref sd) = agent.skills_dir else {
            continue;
        };
        let target = expand_path(sd).join(&safe_id);
        let norm = crate::paths::normalize_for_compare(&target);
        if !visited_paths.insert(norm) {
            if !agent.assigned_skills.contains(&safe_id) {
                agent.assigned_skills.push(safe_id.clone());
            }
            continue;
        }

        match inspect_path(&target) {
            LinkInspect::RegularDir => {
                if auto_backup {
                    let _ = backup_directory(hub_root, &target, &format!("{}-{}", agent.id, safe_id));
                }
                fs::remove_dir_all(&target)
                    .map_err(|e| format!("清理旧副本目录失败 ({}): {e}", target.display()))?;
                let used = link_directory(&hub_target, &target, link_mode)?;
                if !agent.assigned_skills.contains(&safe_id) {
                    agent.assigned_skills.push(safe_id.clone());
                }
                logs.push(SyncActionLog {
                    target: agent.name.clone(),
                    kind: "skill".into(),
                    status: "ok".into(),
                    detail: format!("已备份旧副本并转为 {used} 软连接"),
                });
            }
            LinkInspect::Junction { .. } | LinkInspect::Symlink { .. } => {
                if !points_to_source(&target, &hub_target) {
                    remove_link_only(&target)?;
                    let used = link_directory(&hub_target, &target, link_mode)?;
                    logs.push(SyncActionLog {
                        target: agent.name.clone(),
                        kind: "skill".into(),
                        status: "ok".into(),
                        detail: format!("已重定向为中央库 {used} 软连接"),
                    });
                }
                if !agent.assigned_skills.contains(&safe_id) {
                    agent.assigned_skills.push(safe_id.clone());
                }
            }
            _ => {}
        }
    }

    Ok(logs)
}

/// 将外部目录导入为中央仓库的新 Skill
pub fn import_skill_folder(
    hub_root: &Path,
    source_dir: &Path,
    custom_id: Option<&str>,
) -> Result<String, String> {
    if !source_dir.is_dir() {
        return Err("所选路径不是有效目录".into());
    }
    let raw_id = custom_id
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_string())
        .or_else(|| {
            source_dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.to_string())
        })
        .ok_or_else(|| "无法推导 Skill 名称".to_string())?;
    let safe_id = validate_safe_slug(&raw_id)?;
    let dest = skills_hub_dir(hub_root).join(&safe_id);
    if dest.exists() {
        return Err(format!("中央仓库中已存在同名 Skill: {safe_id}"));
    }
    copy_dir_recursive(source_dir, &dest)?;
    Ok(safe_id)
}

/// 在中央仓库创建一个规范空白 Skill 模板
pub fn create_blank_skill(
    hub_root: &Path,
    skill_id: &str,
    description: &str,
) -> Result<PathBuf, String> {
    let safe_id = validate_safe_slug(skill_id)?;
    let dest = skills_hub_dir(hub_root).join(&safe_id);
    if dest.exists() {
        return Err(format!("中央仓库中已存在同名 Skill: {safe_id}"));
    }
    fs::create_dir_all(dest.join("scripts")).map_err(|e| format!("创建 Skill 目录失败: {e}"))?;
    let desc = if description.trim().is_empty() {
        "由 Easy-AgentHub 创建的共享 Agent Skill。"
    } else {
        description.trim()
    };
    let md = format!(
        "---\nname: {safe_id}\ndescription: \"{desc}\"\nversion: \"0.1.0\"\n---\n\n# {safe_id}\n\n## 适用场景\n\n{desc}\n\n## 执行步骤\n\n1. 描述第一步操作\n2. 描述第二步操作\n"
    );
    fs::write(dest.join("SKILL.md"), md).map_err(|e| format!("写入 SKILL.md 失败: {e}"))?;
    Ok(dest)
}

/// 同步单个 Agent 的全部 Skills 软连接状态
/// - 已分配且中央库存在：确保建立 Junction/Symlink（若原位有物理副本，先自动备份再替换）
/// - 未分配且原位是指向中央库的软连接：安全移除该软连接（绝不删中央库真源，也绝不删用户未纳管的本地物理副本）
pub fn sync_agent_skills(
    hub_root: &Path,
    agent: &AgentProfile,
    link_mode: &LinkMode,
    auto_backup: bool,
) -> Vec<SyncActionLog> {
    let mut logs = Vec::new();
    let Some(ref raw_dir) = agent.skills_dir else {
        return logs;
    };
    let agent_skills_dir = expand_path(raw_dir);
    let hub_skills = skills_hub_dir(hub_root);
    let _ = fs::create_dir_all(&hub_skills);

    // 整目录共享模式
    if agent.skill_granularity == SkillLinkGranularity::WholeDir {
        if points_to_source(&agent_skills_dir, &hub_skills) {
            logs.push(SyncActionLog {
                target: agent.name.clone(),
                kind: "skill".into(),
                status: "skipped".into(),
                detail: "整目录软连接已就绪".into(),
            });
            return logs;
        }
        if matches!(inspect_path(&agent_skills_dir), LinkInspect::RegularDir) {
            if auto_backup {
                let _ = backup_directory(hub_root, &agent_skills_dir, &format!("{}-skills-all", agent.id));
            }
            if let Err(e) = fs::remove_dir_all(&agent_skills_dir) {
                logs.push(SyncActionLog {
                    target: agent.name.clone(),
                    kind: "skill".into(),
                    status: "error".into(),
                    detail: format!("清空原目录失败: {e}"),
                });
                return logs;
            }
        }
        match link_directory(&hub_skills, &agent_skills_dir, link_mode) {
            Ok(used) => logs.push(SyncActionLog {
                target: agent.name.clone(),
                kind: "skill".into(),
                status: "ok".into(),
                detail: format!("已建立整目录 {used} 软连接"),
            }),
            Err(e) => logs.push(SyncActionLog {
                target: agent.name.clone(),
                kind: "skill".into(),
                status: "error".into(),
                detail: e,
            }),
        }
        return logs;
    }

    // PerSkill 模式：若此前是整目录联接，先拆掉外壳重建普通目录
    if points_to_source(&agent_skills_dir, &hub_skills) {
        let _ = remove_link_only(&agent_skills_dir);
    }
    if let Err(e) = fs::create_dir_all(&agent_skills_dir) {
        logs.push(SyncActionLog {
            target: agent.name.clone(),
            kind: "skill".into(),
            status: "error".into(),
            detail: format!("创建目标 skills 目录失败: {e}"),
        });
        return logs;
    }

    let desired: BTreeSet<&str> = agent.assigned_skills.iter().map(|s| s.as_str()).collect();

    // 1. 为每个已勾选的中央 Skill 建立软连接
    for sid in &agent.assigned_skills {
        let src = hub_skills.join(sid);
        if !src.is_dir() {
            logs.push(SyncActionLog {
                target: format!("{}/{}", agent.name, sid),
                kind: "skill".into(),
                status: "skipped".into(),
                detail: "中央库中不存在该 Skill，已跳过".into(),
            });
            continue;
        }
        let dst = agent_skills_dir.join(sid);
        if points_to_source(&dst, &src) {
            continue;
        }
        if matches!(inspect_path(&dst), LinkInspect::RegularDir) {
            if auto_backup {
                let _ = backup_directory(hub_root, &dst, &format!("{}-{sid}", agent.id));
            }
            if let Err(e) = fs::remove_dir_all(&dst) {
                logs.push(SyncActionLog {
                    target: format!("{}/{}", agent.name, sid),
                    kind: "skill".into(),
                    status: "error".into(),
                    detail: format!("替换本地副本失败: {e}"),
                });
                continue;
            }
        }
        match link_directory(&src, &dst, link_mode) {
            Ok(used) => logs.push(SyncActionLog {
                target: format!("{}/{}", agent.name, sid),
                kind: "skill".into(),
                status: "ok".into(),
                detail: format!("已建立 {used} 软连接"),
            }),
            Err(e) => logs.push(SyncActionLog {
                target: format!("{}/{}", agent.name, sid),
                kind: "skill".into(),
                status: "error".into(),
                detail: e,
            }),
        }
    }

    // 2. 清理“当前未勾选，但原本是指向中央库的软连接”
    for (existing_id, existing_path) in list_skill_dir_entries(&agent_skills_dir) {
        if desired.contains(existing_id.as_str()) {
            continue;
        }
        let hub_cand = hub_skills.join(&existing_id);
        if points_to_source(&existing_path, &hub_cand) {
            match remove_link_only(&existing_path) {
                Ok(()) => logs.push(SyncActionLog {
                    target: format!("{}/{}", agent.name, existing_id),
                    kind: "skill".into(),
                    status: "ok".into(),
                    detail: "已取消软连接（中央真源保留完好）".into(),
                }),
                Err(e) => logs.push(SyncActionLog {
                    target: format!("{}/{}", agent.name, existing_id),
                    kind: "skill".into(),
                    status: "error".into(),
                    detail: e,
                }),
            }
        }
    }

    logs
}

/// 读取中央仓库内某个 Skill 的 SKILL.md 内容与文件清单
pub fn read_skill_content(hub_root: &Path, skill_id: &str) -> Result<(String, Vec<String>), String> {
    let safe_id = validate_safe_slug(skill_id)?;
    let dir = skills_hub_dir(hub_root).join(&safe_id);
    if !dir.is_dir() {
        return Err(format!("中央仓库中未找到 Skill: {safe_id}"));
    }
    let md_path = if dir.join("SKILL.md").is_file() {
        dir.join("SKILL.md")
    } else {
        dir.join("skill.md")
    };
    let content = if md_path.is_file() {
        fs::read_to_string(&md_path).map_err(|e| format!("读取 SKILL.md 失败: {e}"))?
    } else {
        String::new()
    };
    let mut files = Vec::new();
    for entry in walkdir::WalkDir::new(&dir).max_depth(3).into_iter().flatten() {
        if entry.file_type().is_file() {
            if let Ok(rel) = entry.path().strip_prefix(&dir) {
                files.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    files.sort();
    Ok((content, files))
}

/// 保存编辑后的 SKILL.md（一处保存，所有已软连的 Agent 立即生效）
pub fn save_skill_md(hub_root: &Path, skill_id: &str, content: &str) -> Result<(), String> {
    let safe_id = validate_safe_slug(skill_id)?;
    let dir = skills_hub_dir(hub_root).join(&safe_id);
    if !dir.is_dir() {
        return Err(format!("中央仓库中未找到 Skill: {safe_id}"));
    }
    let md_path = dir.join("SKILL.md");
    crate::config_sync::atomic_write(&md_path, content.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::McpConfigFormat;

    #[test]
    fn adopt_deduplicates_two_agents_into_junctions() {
        let base = std::env::temp_dir().join(format!("eah-skill-test-{}", uuid::Uuid::new_v4()));
        let hub = base.join("hub");
        let a1_dir = base.join("a1_skills");
        let a2_dir = base.join("a2_skills");
        fs::create_dir_all(a1_dir.join("my-skill")).unwrap();
        fs::create_dir_all(a2_dir.join("my-skill")).unwrap();
        fs::write(
            a1_dir.join("my-skill").join("SKILL.md"),
            "---\nname: my-skill\ndescription: Demo skill\n---\n# Body",
        )
        .unwrap();
        fs::write(a2_dir.join("my-skill").join("SKILL.md"), "# Old copy").unwrap();

        let mk_agent = |id: &str, dir: &Path| AgentProfile {
            id: id.into(),
            name: id.into(),
            category: "cli".into(),
            badge: "T".into(),
            color: "#fff".into(),
            description: "".into(),
            builtin: false,
            enabled: true,
            detect_paths: vec![],
            cli_binary: None,
            mcp_config_path: None,
            mcp_format: McpConfigFormat::JsonMcpServers,
            skills_dir: Some(dir.to_string_lossy().to_string()),
            skill_granularity: SkillLinkGranularity::PerSkill,
            rules_file: None,
            env_config_path: None,
            assigned_mcps: vec![],
            assigned_skills: vec![],
            assigned_rule_id: None,
            assigned_provider_id: None,
            sync_mcp: true,
            sync_skills: true,
        };

        let mut agents = vec![mk_agent("a1", &a1_dir), mk_agent("a2", &a2_dir)];
        let logs = adopt_skill_to_hub(&hub, &mut agents, "my-skill", Some("a1"), &LinkMode::Auto, true)
            .unwrap();
        assert!(!logs.is_empty());

        let hub_skill = skills_hub_dir(&hub).join("my-skill");
        assert!(hub_skill.join("SKILL.md").is_file());
        assert!(points_to_source(&a1_dir.join("my-skill"), &hub_skill));
        assert!(points_to_source(&a2_dir.join("my-skill"), &hub_skill));
        assert!(agents[0].assigned_skills.contains(&"my-skill".to_string()));
        assert!(agents[1].assigned_skills.contains(&"my-skill".to_string()));

        let _ = fs::remove_dir_all(&base);
    }
}
