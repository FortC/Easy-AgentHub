//! Easy-AgentHub 伴生命令行工具（easy-agenthub-cli）。
//! 支持无界面快速巡检、一键同步全部 Agent 配置与软连接、场景套件切换、项目级挂载与体检诊断。

use easy_agenthub_lib::cloud_server::{
    fetch_cloud_overview, pull_config_from_cloud, pull_skills_from_cloud, push_config_to_cloud,
    push_skills_to_cloud,
};
use easy_agenthub_lib::model::ProjectMount;
use easy_agenthub_lib::presets_hub::apply_preset_to_agents;
use easy_agenthub_lib::project_hub::{sync_project_mount, upsert_project_mount};
use easy_agenthub_lib::store::{
    active_hub_root, build_dashboard_snapshot, inspect_agent_runtime, load_hub_state,
    load_settings, run_doctor, sync_everything,
};

fn print_about() {
    println!(
        "Easy-AgentHub  v{}\n\
AI Agent 能力统一控制中心：统一管理 MCP / Skills / CLI / 场景套件 / 项目级挂载与全局配置，通过软连接一键分发到所有 AI 工具。\n\n\
作者：Caoyuhao <1245507952@qq.com>\n\
主页：https://www.clblog.online\n\
仓库：https://github.com/FortC/Easy-AgentHub\n\
问题反馈：https://github.com/FortC/Easy-AgentHub/issues\n\
许可证：MIT",
        env!("CARGO_PKG_VERSION")
    );
}

fn print_help() {
    println!(
        "easy-agenthub-cli v{}\n\n\
用法:\n\
  easy-agenthub-cli scan                                     扫描本机已安装的 AI Agent 工具、MCP 与 Skills 状态\n\
  easy-agenthub-cli sync                                     执行全量配置与软连接同步（自动备份）\n\
  easy-agenthub-cli doctor                                   执行链接健康检查与重复 Skill 诊断\n\
  easy-agenthub-cli presets                                  列出已配置的场景能力套件\n\
  easy-agenthub-cli apply-preset <preset> <agent> [--replace] 将场景套件应用到指定工具并立即同步\n\
  easy-agenthub-cli mount <project-dir> <preset>             将场景套件以项目级方式挂载到目标代码仓库\n\
  easy-agenthub-cli cloud status                             查看本机与云端服务器的 Skill 与配置比对状态\n\
  easy-agenthub-cli cloud push [--all | <skill>...]          将本地变更 Skills（及脱敏配置）推送到云端\n\
  easy-agenthub-cli cloud pull [--all | <skill>...] [--sync] 从云端下载 Skills（及配置）到本地\n\
  easy-agenthub-cli --about                                  显示软件与作者联系信息\n\
  easy-agenthub-cli --version                                显示版本号",
        env!("CARGO_PKG_VERSION")
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("--help");

    match cmd {
        "--about" | "about" => print_about(),
        "--version" | "-v" | "-V" => println!("easy-agenthub-cli {}", env!("CARGO_PKG_VERSION")),
        "--help" | "-h" | "help" => print_help(),
        "scan" => {
            let root = active_hub_root();
            let state = load_hub_state(&root);
            let snap = build_dashboard_snapshot(&root, &state);
            println!("=== Easy-AgentHub 生态扫描 ===");
            println!("中央仓库: {}", snap.hub_root);
            println!(
                "已检测工具: {}/{} | 中央 MCP: {} | 中央 Skills: {} | 场景套件: {} | 项目挂载: {} | 活跃软连接: {} | 待去重 Skill: {}",
                snap.installed_agents_count,
                snap.total_agents_count,
                snap.mcp_count,
                snap.skill_hub_count,
                snap.presets_count,
                snap.project_mounts_count,
                snap.active_links_count,
                snap.duplicate_skill_count
            );
            for a in &state.agents {
                let rt = inspect_agent_runtime(&root, a);
                if rt.installed {
                    println!(
                        "  [已安装] {:<24} MCP={}  已软连Skill={}  本地副本Skill={}",
                        a.name,
                        rt.current_mcp_count,
                        rt.linked_skills_count,
                        rt.local_only_skills_count
                    );
                }
            }
        }
        "sync" => {
            let settings = load_settings();
            let root = active_hub_root();
            let mut state = load_hub_state(&root);
            let summary = sync_everything(&root, &mut state, &settings);
            println!(
                "同步完成：成功 {} 项，跳过 {} 项，失败 {} 项",
                summary.total_ok, summary.total_skipped, summary.total_errors
            );
            for l in &summary.logs {
                println!("  [{}] {} ({}) - {}", l.status, l.target, l.kind, l.detail);
            }
            if summary.total_errors > 0 {
                std::process::exit(1);
            }
        }
        "doctor" => {
            let root = active_hub_root();
            let state = load_hub_state(&root);
            let issues = run_doctor(&root, &state);
            if issues.is_empty() {
                println!("[OK] 未发现任何失效链接、重复副本或配置异常。");
            } else {
                println!("发现 {} 项诊断提示：", issues.len());
                for it in &issues {
                    println!("  [{}] {} — {}", it.severity.to_uppercase(), it.title, it.detail);
                    println!("      建议：{}", it.fix_hint);
                }
            }
        }
        "presets" => {
            let root = active_hub_root();
            let state = load_hub_state(&root);
            if state.presets.is_empty() {
                println!("暂未配置场景套件（可在桌面端「场景套件」页面创建或从任意工具快照生成）。");
            } else {
                println!("=== 场景能力套件（{}） ===", state.presets.len());
                for p in &state.presets {
                    println!(
                        "  {:<18} {} | MCP={} | Skills={} | {}",
                        p.id,
                        p.name,
                        p.mcp_ids.len(),
                        p.skill_ids.len(),
                        p.description
                    );
                }
            }
        }
        "apply-preset" => {
            if args.len() < 3 {
                eprintln!("用法: easy-agenthub-cli apply-preset <preset-id> <agent-id> [--replace]");
                std::process::exit(2);
            }
            let preset_id = &args[1];
            let agent_id = args[2].clone();
            let replace_mode = args.iter().any(|a| a == "--replace");
            let settings = load_settings();
            let root = active_hub_root();
            let mut state = load_hub_state(&root);
            match apply_preset_to_agents(
                &root,
                &mut state,
                &settings,
                preset_id,
                &[agent_id],
                replace_mode,
                true,
            ) {
                Ok(res) => {
                    println!(
                        "套件应用完成：成功 {} 项，跳过 {} 项，失败 {} 项",
                        res.total_ok, res.total_skipped, res.total_errors
                    );
                    for l in &res.logs {
                        println!("  [{}] {} - {}", l.status, l.target, l.detail);
                    }
                }
                Err(e) => {
                    eprintln!("错误: {e}");
                    std::process::exit(1);
                }
            }
        }
        "mount" => {
            if args.len() < 3 {
                eprintln!("用法: easy-agenthub-cli mount <project-dir> <preset-id>");
                std::process::exit(2);
            }
            let proj_dir = args[1].clone();
            let preset_id = args[2].clone();
            let settings = load_settings();
            let root = active_hub_root();
            let mut state = load_hub_state(&root);
            let Some(preset) = state.presets.iter().find(|p| p.id == preset_id).cloned() else {
                eprintln!("未找到场景套件: {preset_id}");
                std::process::exit(1);
            };
            let folder_name = std::path::Path::new(&proj_dir)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("project")
                .to_string();
            let safe_id: String = folder_name
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
                .collect();
            let mount = ProjectMount {
                id: if safe_id.is_empty() { "project".into() } else { safe_id },
                name: folder_name,
                project_dir: proj_dir,
                mcp_ids: preset.mcp_ids,
                skill_ids: preset.skill_ids,
                skill_targets: vec![
                    ".claude/skills".into(),
                    ".codex/skills".into(),
                    ".gemini/skills".into(),
                ],
                write_mcp_json: true,
                preset_id: Some(preset_id),
                last_mounted_at: None,
            };
            match upsert_project_mount(&root, &mut state, mount)
                .and_then(|m| sync_project_mount(&root, &mut state, &settings, &m.id))
            {
                Ok(res) => {
                    println!(
                        "项目级挂载完成：成功 {} 项，跳过 {} 项，失败 {} 项",
                        res.total_ok, res.total_skipped, res.total_errors
                    );
                    for l in &res.logs {
                        println!("  [{}] {} - {}", l.status, l.target, l.detail);
                    }
                }
                Err(e) => {
                    eprintln!("挂载失败: {e}");
                    std::process::exit(1);
                }
            }
        }
        "cloud" => {
            let sub = args.get(1).map(|s| s.as_str()).unwrap_or("status");
            let settings = load_settings();
            let root = active_hub_root();
            let mut state = load_hub_state(&root);
            let cfg = settings.cloud_sync.clone();
            if cfg.server_url.trim().is_empty() {
                eprintln!("尚未配置云端同步服务器。请先在桌面端「云端同步中心」填写云端 IP 与访问令牌。");
                std::process::exit(1);
            }
            match sub {
                "status" => match fetch_cloud_overview(&root, &state, &cfg) {
                    Ok(ov) => {
                        println!("=== Easy-AgentHub 云端同步比对 ===");
                        println!(
                            "服务端: {} | 空间: {} | 已用: {:.1} KB",
                            ov.resolved_url,
                            ov.namespace,
                            (ov.storage_bytes as f64) / 1024.0
                        );
                        println!(
                            "Skills 汇总: 已一致 {} | 仅本地 {} | 仅云端 {} | 有差异 {}",
                            ov.synced_count, ov.local_only_count, ov.cloud_only_count, ov.diff_count
                        );
                        for sk in &ov.skills {
                            if sk.status != "synced" {
                                println!(
                                    "  [{:<11}] {:<28} 本地={}文件  云端={}文件",
                                    sk.status, sk.id, sk.local_file_count, sk.cloud_file_count
                                );
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("云端比对失败: {e}");
                        std::process::exit(1);
                    }
                },
                "push" => {
                    let include_config = args.iter().any(|a| a == "--all" || a == "--config");
                    let explicit: Vec<String> = args
                        .iter()
                        .skip(2)
                        .filter(|a| !a.starts_with("--"))
                        .cloned()
                        .collect();
                    let target_ids = if explicit.is_empty() {
                        match fetch_cloud_overview(&root, &state, &cfg) {
                            Ok(ov) => ov
                                .skills
                                .into_iter()
                                .filter(|s| {
                                    s.has_local
                                        && matches!(
                                            s.status.as_str(),
                                            "local_only" | "local_newer" | "modified" | "cloud_newer"
                                        )
                                })
                                .map(|s| s.id)
                                .collect(),
                            Err(e) => {
                                eprintln!("获取云端状态失败: {e}");
                                std::process::exit(1);
                            }
                        }
                    } else {
                        explicit
                    };
                    if target_ids.is_empty() {
                        println!("所有本地 Skills 与云端已完全一致，无需推送。");
                    } else {
                        match push_skills_to_cloud(&root, &state, &cfg, &target_ids) {
                            Ok(res) => {
                                println!(
                                    "推送完成：成功 {} 项，失败 {} 项",
                                    res.total_ok, res.total_errors
                                );
                                for l in &res.logs {
                                    println!("  [{}] {} - {}", l.status, l.id, l.detail);
                                }
                            }
                            Err(e) => {
                                eprintln!("推送失败: {e}");
                                std::process::exit(1);
                            }
                        }
                    }
                    if include_config {
                        match push_config_to_cloud(&root, &state, &cfg) {
                            Ok(msg) => println!("[ok] {msg}"),
                            Err(e) => {
                                eprintln!("推送配置失败: {e}");
                                std::process::exit(1);
                            }
                        }
                    }
                }
                "pull" => {
                    let include_config = args.iter().any(|a| a == "--all" || a == "--config");
                    let sync_after = args.iter().any(|a| a == "--sync");
                    let explicit: Vec<String> = args
                        .iter()
                        .skip(2)
                        .filter(|a| !a.starts_with("--"))
                        .cloned()
                        .collect();
                    let target_ids = if explicit.is_empty() {
                        match fetch_cloud_overview(&root, &state, &cfg) {
                            Ok(ov) => ov
                                .skills
                                .into_iter()
                                .filter(|s| {
                                    s.has_cloud
                                        && matches!(
                                            s.status.as_str(),
                                            "cloud_only" | "cloud_newer" | "modified" | "local_newer"
                                        )
                                })
                                .map(|s| s.id)
                                .collect(),
                            Err(e) => {
                                eprintln!("获取云端状态失败: {e}");
                                std::process::exit(1);
                            }
                        }
                    } else {
                        explicit
                    };
                    let link_agents: Option<Vec<String>> = if sync_after {
                        Some(
                            state
                                .agents
                                .iter()
                                .filter(|a| inspect_agent_runtime(&root, a).installed && a.skills_dir.is_some())
                                .map(|a| a.id.clone())
                                .collect(),
                        )
                    } else {
                        None
                    };
                    if target_ids.is_empty() {
                        println!("云端没有需要下载的新增或变更 Skills。");
                    } else {
                        match pull_skills_from_cloud(
                            &root,
                            &mut state,
                            &settings,
                            &cfg,
                            &target_ids,
                            link_agents.as_deref(),
                        ) {
                            Ok(res) => {
                                println!(
                                    "下载完成：成功 {} 项，失败 {} 项",
                                    res.total_ok, res.total_errors
                                );
                                for l in &res.logs {
                                    println!("  [{}] {} - {}", l.status, l.id, l.detail);
                                }
                            }
                            Err(e) => {
                                eprintln!("下载失败: {e}");
                                std::process::exit(1);
                            }
                        }
                    }
                    if include_config {
                        match pull_config_from_cloud(&root, &mut state, &settings, &cfg, sync_after)
                        {
                            Ok(msg) => println!("[ok] {msg}"),
                            Err(e) => {
                                eprintln!("拉取配置失败: {e}");
                                std::process::exit(1);
                            }
                        }
                    }
                }
                other => {
                    eprintln!("未知 cloud 子命令: {other}（支持 status / push / pull）");
                    std::process::exit(2);
                }
            }
        }
        other => {
            eprintln!("未知子命令: {other}");
            print_help();
            std::process::exit(2);
        }
    }
}
