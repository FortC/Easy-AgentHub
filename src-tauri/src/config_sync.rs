//! 无损 MCP 配置读写、差异预览、备份、以及实时连通性探测引擎。
//!
//! 关键保证：
//! 1. JSON 协议（`mcpServers` / `servers` / `mcp`）与 TOML 协议（`[mcp_servers.<id>]`）均保留原文件中的所有其他键和注释（TOML 使用 `toml_edit`）；
//! 2. 写入前自动按时间戳备份原文件到 `~/.easy-agenthub/backups/`，并采用原子写入（先写临时文件再 rename）；
//! 3. 只更新/移除由 Easy-AgentHub 分配管理的条目或用户显式勾选覆盖的 MCP，绝不破坏无关配置（例如 Codex 的 `[plugins]`、`[desktop]` 或 Claude 的 `projects`、`userID`）；
//! 4. 支持实时 Stdio JSON-RPC `initialize` + `tools/list` 探活与 HTTP/SSE 端点可达性探测。

use crate::model::{
    AgentProfile, ConfigDiffPreview, McpConfigFormat, McpEntry, McpProbeResult, McpToolBrief,
    McpTransport,
};
use crate::paths::{backups_hub_dir, expand_path};
use chrono::Local;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// 原子写盘（临时文件 + rename）
pub fn atomic_write(dest: &Path, content: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败 ({}): {e}", parent.display()))?;
    }
    let tmp = dest.with_extension(format!("eah-tmp-{}", uuid::Uuid::new_v4().simple()));
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("创建临时文件失败: {e}"))?;
        f.write_all(content)
            .map_err(|e| format!("写入临时文件失败: {e}"))?;
        let _ = f.sync_all();
    }
    if dest.exists() {
        let _ = fs::remove_file(dest);
    }
    fs::rename(&tmp, dest).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("落盘目标文件失败 ({}): {e}", dest.display())
    })
}

/// 备份单个文件到中央备份目录，返回备份 ID
pub fn backup_file(hub_root: &Path, target: &Path, label: &str) -> Result<Option<String>, String> {
    if !target.is_file() {
        return Ok(None);
    }
    let bdir = backups_hub_dir(hub_root);
    fs::create_dir_all(&bdir).map_err(|e| format!("创建备份目录失败: {e}"))?;
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let short_id = &uuid::Uuid::new_v4().simple().to_string()[..6];
    let safe_label: String = label
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let id = format!("{stamp}_{safe_label}_{short_id}");
    let entry_dir = bdir.join(&id);
    fs::create_dir_all(&entry_dir).map_err(|e| format!("创建备份项目录失败: {e}"))?;

    let fname = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("config.bak");
    let bak_file = entry_dir.join(fname);
    fs::copy(target, &bak_file).map_err(|e| format!("复制备份文件失败: {e}"))?;

    let meta = json!({
        "id": id,
        "created_at": Local::now().to_rfc3339(),
        "label": label,
        "original_path": target.to_string_lossy(),
        "backup_path": bak_file.to_string_lossy(),
        "size_bytes": fs::metadata(&bak_file).map(|m| m.len()).unwrap_or(0),
    });
    let _ = fs::write(
        entry_dir.join("meta.json"),
        serde_json::to_vec_pretty(&meta).unwrap_or_default(),
    );
    Ok(Some(id))
}

fn json_root_key(fmt: &McpConfigFormat) -> &'static str {
    match fmt {
        McpConfigFormat::JsonMcpServers => "mcpServers",
        McpConfigFormat::JsonServers => "servers",
        McpConfigFormat::JsonMcp => "mcp",
        McpConfigFormat::TomlMcpServers => "mcp_servers",
    }
}

/// 从任意工具配置文件读取当前已配置的 MCP 列表
pub fn read_agent_mcps(agent: &AgentProfile) -> Result<Vec<McpEntry>, String> {
    let Some(ref raw_path) = agent.mcp_config_path else {
        return Ok(vec![]);
    };
    let path = expand_path(raw_path);
    if !path.is_file() {
        return Ok(vec![]);
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("读取配置失败: {e}"))?;
    if text.trim().is_empty() {
        return Ok(vec![]);
    }

    match agent.mcp_format {
        McpConfigFormat::TomlMcpServers => parse_toml_mcps(&text, &agent.id),
        _ => parse_json_mcps(&text, json_root_key(&agent.mcp_format), &agent.id),
    }
}

/// 解析 JSON 格式的 MCP 定义片段（也用于前端「粘贴 JSON 一键导入」）
pub fn parse_json_mcps(text: &str, key: &str, source_tag: &str) -> Result<Vec<McpEntry>, String> {
    let val: Value = serde_json::from_str(text).map_err(|e| format!("JSON 解析失败: {e}"))?;
    let map = val
        .get(key)
        .and_then(|v| v.as_object())
        .or_else(|| val.get("mcpServers").and_then(|v| v.as_object()))
        .or_else(|| val.get("servers").and_then(|v| v.as_object()))
        .or_else(|| val.get("mcp").and_then(|v| v.as_object()))
        .or_else(|| {
            // 也支持直接粘贴单个对象 { "my-mcp": { "command": ... } }
            val.as_object().filter(|o| {
                o.values().any(|v| {
                    v.as_object()
                        .map(|inner| inner.contains_key("command") || inner.contains_key("url"))
                        .unwrap_or(false)
                })
            })
        });

    let Some(obj) = map else {
        return Ok(vec![]);
    };

    let mut out = Vec::new();
    for (id, item) in obj {
        let Some(cfg) = item.as_object() else {
            continue;
        };
        let command = cfg
            .get("command")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let url = cfg
            .get("url")
            .or_else(|| cfg.get("serverUrl"))
            .or_else(|| cfg.get("httpUrl"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let transport_raw = cfg
            .get("type")
            .or_else(|| cfg.get("transport"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_ascii_lowercase();

        let transport = if transport_raw == "sse" {
            McpTransport::Sse
        } else if transport_raw == "http"
            || transport_raw == "streamable-http"
            || transport_raw == "streamablehttp"
            || (url.is_some() && command.is_none())
        {
            McpTransport::Http
        } else {
            McpTransport::Stdio
        };

        let args: Vec<String> = cfg
            .get("args")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        let mut env = BTreeMap::new();
        if let Some(eo) = cfg.get("env").and_then(|v| v.as_object()) {
            for (ek, ev) in eo {
                if let Some(s) = ev.as_str() {
                    env.insert(ek.clone(), s.to_string());
                } else if !ev.is_null() {
                    env.insert(ek.clone(), ev.to_string());
                }
            }
        }

        let mut headers = BTreeMap::new();
        if let Some(ho) = cfg.get("headers").and_then(|v| v.as_object()) {
            for (hk, hv) in ho {
                if let Some(s) = hv.as_str() {
                    headers.insert(hk.clone(), s.to_string());
                }
            }
        }

        let cwd = cfg
            .get("cwd")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let timeout_sec = cfg
            .get("timeout")
            .or_else(|| cfg.get("startup_timeout_sec"))
            .and_then(|v| v.as_u64());
        let disabled = cfg
            .get("disabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let enabled = cfg
            .get("enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(!disabled);

        if command.is_none() && url.is_none() {
            continue;
        }

        out.push(McpEntry {
            id: id.clone(),
            name: id.clone(),
            description: format!("导入自 {source_tag}"),
            transport,
            command,
            args,
            env,
            cwd,
            url,
            headers,
            timeout_sec,
            tags: vec![source_tag.to_string()],
            enabled,
            source: format!("imported:{source_tag}"),
        });
    }
    Ok(out)
}

/// 解析 TOML `[mcp_servers.<id>]`（Codex / Grok）
pub fn parse_toml_mcps(text: &str, source_tag: &str) -> Result<Vec<McpEntry>, String> {
    let doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e| format!("TOML 解析失败: {e}"))?;
    let Some(tbl) = doc.get("mcp_servers").and_then(|i| i.as_table()) else {
        return Ok(vec![]);
    };

    let mut out = Vec::new();
    for (id, item) in tbl.iter() {
        let Some(sub) = item.as_table() else {
            continue;
        };
        let command = sub
            .get("command")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let url = sub
            .get("url")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let transport = if url.is_some() && command.is_none() {
            McpTransport::Http
        } else {
            McpTransport::Stdio
        };
        let args: Vec<String> = sub
            .get("args")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        let mut env = BTreeMap::new();
        if let Some(et) = sub.get("env").and_then(|v| v.as_table()) {
            for (ek, ev) in et.iter() {
                if let Some(s) = ev.as_str() {
                    env.insert(ek.to_string(), s.to_string());
                }
            }
        }
        let mut headers = BTreeMap::new();
        if let Some(ht) = sub.get("http_headers").and_then(|v| v.as_table()) {
            for (hk, hv) in ht.iter() {
                if let Some(s) = hv.as_str() {
                    headers.insert(hk.to_string(), s.to_string());
                }
            }
        }
        let timeout_sec = sub
            .get("startup_timeout_sec")
            .and_then(|v| v.as_integer())
            .and_then(|n| u64::try_from(n).ok());
        let enabled = sub
            .get("enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        if command.is_none() && url.is_none() {
            continue;
        }
        out.push(McpEntry {
            id: id.to_string(),
            name: id.to_string(),
            description: format!("导入自 {source_tag}"),
            transport,
            command,
            args,
            env,
            cwd: sub.get("cwd").and_then(|v| v.as_str()).map(|s| s.to_string()),
            url,
            headers,
            timeout_sec,
            tags: vec![source_tag.to_string()],
            enabled,
            source: format!("imported:{source_tag}"),
        });
    }
    Ok(out)
}

/// 将单条 McpEntry 转换为目标工具 JSON 对象
fn mcp_to_json_value(entry: &McpEntry, fmt: &McpConfigFormat) -> Value {
    let mut obj = Map::new();
    match entry.transport {
        McpTransport::Stdio => {
            if *fmt == McpConfigFormat::JsonServers {
                obj.insert("type".into(), json!("stdio"));
            }
            if let Some(ref cmd) = entry.command {
                obj.insert("command".into(), json!(cmd));
            }
            obj.insert("args".into(), json!(entry.args));
            if !entry.env.is_empty() {
                obj.insert("env".into(), json!(entry.env));
            }
            if let Some(ref cwd) = entry.cwd {
                if !cwd.trim().is_empty() {
                    obj.insert("cwd".into(), json!(cwd));
                }
            }
        }
        McpTransport::Sse => {
            obj.insert("type".into(), json!("sse"));
            if let Some(ref url) = entry.url {
                obj.insert("url".into(), json!(url));
            }
            if !entry.headers.is_empty() {
                obj.insert("headers".into(), json!(entry.headers));
            }
        }
        McpTransport::Http => {
            obj.insert("type".into(), json!("http"));
            if let Some(ref url) = entry.url {
                obj.insert("url".into(), json!(url));
            }
            if !entry.headers.is_empty() {
                obj.insert("headers".into(), json!(entry.headers));
            }
        }
    }
    Value::Object(obj)
}

/// 在保留原有其他配置字段的前提下，生成写入后的新配置文件文本
/// - `managed_ids`: 所有在中央库中注册的 MCP ID（用来安全清理“曾由中央管理但现已取消勾选”的条目，而不误删工具自带的内置 MCP，比如 Codex 的 `node_repl`）
/// - `assigned`: 当前勾选要同步给该工具的 MCP 列表
pub fn render_merged_mcp_config(
    existing_text: &str,
    fmt: &McpConfigFormat,
    managed_ids: &[String],
    assigned: &[&McpEntry],
) -> Result<String, String> {
    let assigned_set: std::collections::HashSet<&str> =
        assigned.iter().map(|e| e.id.as_str()).collect();

    match fmt {
        McpConfigFormat::TomlMcpServers => {
            let mut doc: toml_edit::DocumentMut = if existing_text.trim().is_empty() {
                toml_edit::DocumentMut::new()
            } else {
                existing_text
                    .parse()
                    .map_err(|e| format!("解析现有 TOML 配置失败: {e}"))?
            };

            if doc.get("mcp_servers").is_none() {
                let mut t = toml_edit::Table::new();
                t.set_implicit(true);
                doc["mcp_servers"] = toml_edit::Item::Table(t);
            }
            let servers = doc["mcp_servers"]
                .as_table_mut()
                .ok_or_else(|| "现有配置中的 mcp_servers 不是合法 TOML 表".to_string())?;

            // 移除“属于中央库管理，但未勾选给该工具”的条目；工具原生内置条目不动
            for mid in managed_ids {
                if !assigned_set.contains(mid.as_str()) {
                    servers.remove(mid);
                }
            }

            // 写入/更新已勾选条目
            for entry in assigned {
                if !entry.enabled {
                    servers.remove(&entry.id);
                    continue;
                }
                let mut sub = toml_edit::Table::new();
                match entry.transport {
                    McpTransport::Stdio => {
                        if let Some(ref cmd) = entry.command {
                            sub["command"] = toml_edit::value(cmd.as_str());
                        }
                        let mut arr = toml_edit::Array::new();
                        for a in &entry.args {
                            arr.push(a.as_str());
                        }
                        sub["args"] = toml_edit::value(arr);
                        if !entry.env.is_empty() {
                            let mut env_tbl = toml_edit::InlineTable::new();
                            for (k, v) in &entry.env {
                                env_tbl.insert(k, v.as_str().into());
                            }
                            sub["env"] = toml_edit::value(env_tbl);
                        }
                        if let Some(ref cwd) = entry.cwd {
                            if !cwd.trim().is_empty() {
                                sub["cwd"] = toml_edit::value(cwd.as_str());
                            }
                        }
                    }
                    McpTransport::Sse | McpTransport::Http => {
                        if let Some(ref url) = entry.url {
                            sub["url"] = toml_edit::value(url.as_str());
                        }
                        if !entry.headers.is_empty() {
                            let mut h_tbl = toml_edit::InlineTable::new();
                            for (k, v) in &entry.headers {
                                h_tbl.insert(k, v.as_str().into());
                            }
                            sub["http_headers"] = toml_edit::value(h_tbl);
                        }
                    }
                }
                if let Some(ts) = entry.timeout_sec {
                    sub["startup_timeout_sec"] = toml_edit::value(ts as i64);
                }
                sub["enabled"] = toml_edit::value(true);
                servers[&entry.id] = toml_edit::Item::Table(sub);
            }

            Ok(doc.to_string())
        }
        _ => {
            let key = json_root_key(fmt);
            let mut root_val: Value = if existing_text.trim().is_empty() {
                json!({})
            } else {
                serde_json::from_str(existing_text)
                    .map_err(|e| format!("解析现有 JSON 配置失败: {e}"))?
            };
            let root_obj = root_val
                .as_object_mut()
                .ok_or_else(|| "现有 JSON 配置根节点不是对象".to_string())?;

            if !root_obj.contains_key(key) || !root_obj[key].is_object() {
                root_obj.insert(key.to_string(), json!({}));
            }
            let servers = root_obj[key]
                .as_object_mut()
                .ok_or_else(|| format!("配置节点 {key} 不是对象"))?;

            for mid in managed_ids {
                if !assigned_set.contains(mid.as_str()) {
                    servers.remove(mid);
                }
            }

            for entry in assigned {
                if !entry.enabled {
                    servers.remove(&entry.id);
                    continue;
                }
                servers.insert(entry.id.clone(), mcp_to_json_value(entry, fmt));
            }

            serde_json::to_string_pretty(&root_val)
                .map(|s| format!("{s}\n"))
                .map_err(|e| format!("序列化 JSON 失败: {e}"))
        }
    }
}

/// 预览目标 Agent 的 MCP 配置写入 Diff
pub fn preview_agent_mcp_diff(
    agent: &AgentProfile,
    all_mcps: &[McpEntry],
) -> Result<ConfigDiffPreview, String> {
    let raw_path = agent
        .mcp_config_path
        .as_deref()
        .ok_or_else(|| format!("工具 {} 未配置 MCP 文件路径", agent.name))?;
    let path = expand_path(raw_path);
    let before = if path.is_file() {
        fs::read_to_string(&path).unwrap_or_default()
    } else {
        String::new()
    };

    let managed_ids: Vec<String> = all_mcps.iter().map(|m| m.id.clone()).collect();
    let assigned: Vec<&McpEntry> = all_mcps
        .iter()
        .filter(|m| agent.assigned_mcps.contains(&m.id))
        .collect();

    let after = render_merged_mcp_config(&before, &agent.mcp_format, &managed_ids, &assigned)?;
    let changed = before.trim() != after.trim();
    Ok(ConfigDiffPreview {
        agent_id: agent.id.clone(),
        target_path: path.to_string_lossy().to_string(),
        format: format!("{:?}", agent.mcp_format),
        before,
        after,
        changed,
    })
}

/// 执行无损同步写入单个 Agent 的 MCP 配置
pub fn sync_agent_mcp_config(
    hub_root: &Path,
    agent: &AgentProfile,
    all_mcps: &[McpEntry],
    auto_backup: bool,
) -> Result<(bool, Option<String>, String), String> {
    let preview = preview_agent_mcp_diff(agent, all_mcps)?;
    if !preview.changed {
        return Ok((false, None, "配置无变化，已跳过".into()));
    }
    let target = Path::new(&preview.target_path);
    let bak_id = if auto_backup {
        backup_file(hub_root, target, &format!("mcp-{}", agent.id))?
    } else {
        None
    };
    atomic_write(target, preview.after.as_bytes())?;
    Ok((
        true,
        bak_id,
        format!(
            "已同步 {} 个 MCP 到 {}",
            agent.assigned_mcps.len(),
            preview.target_path
        ),
    ))
}

/// 实时探测单条 MCP 服务（Stdio JSON-RPC initialize + tools/list 或 HTTP/SSE 探测）
pub fn probe_mcp_entry(entry: &McpEntry) -> McpProbeResult {
    let started = Instant::now();
    match entry.transport {
        McpTransport::Stdio => probe_stdio_mcp(entry, started),
        McpTransport::Sse | McpTransport::Http => probe_http_mcp(entry, started),
    }
}

fn probe_http_mcp(entry: &McpEntry, started: Instant) -> McpProbeResult {
    let Some(ref url) = entry.url else {
        return McpProbeResult {
            id: entry.id.clone(),
            ok: false,
            latency_ms: 0,
            server_name: None,
            server_version: None,
            tools: vec![],
            message: "未配置 HTTP/SSE URL".into(),
        };
    };
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return McpProbeResult {
                id: entry.id.clone(),
                ok: false,
                latency_ms: started.elapsed().as_millis() as u64,
                server_name: None,
                server_version: None,
                tools: vec![],
                message: format!("创建 HTTP 客户端失败: {e}"),
            };
        }
    };

    let init_body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "Easy-AgentHub", "version": env!("CARGO_PKG_VERSION") }
        }
    });
    let mut req = client.post(url).json(&init_body);
    for (k, v) in &entry.headers {
        req = req.header(k, v);
    }

    match req.send() {
        Ok(resp) => {
            let status = resp.status();
            let ms = started.elapsed().as_millis() as u64;
            if status.is_success() || status.as_u16() == 405 || status.as_u16() == 406 {
                let text = resp.text().unwrap_or_default();
                let parsed: Option<Value> = serde_json::from_str(&text).ok();
                let sname = parsed
                    .as_ref()
                    .and_then(|v| v.pointer("/result/serverInfo/name"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                let sver = parsed
                    .as_ref()
                    .and_then(|v| v.pointer("/result/serverInfo/version"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                McpProbeResult {
                    id: entry.id.clone(),
                    ok: true,
                    latency_ms: ms,
                    server_name: sname,
                    server_version: sver,
                    tools: vec![],
                    message: format!("端点可达（HTTP {}，{} ms）", status.as_u16(), ms),
                }
            } else {
                McpProbeResult {
                    id: entry.id.clone(),
                    ok: false,
                    latency_ms: ms,
                    server_name: None,
                    server_version: None,
                    tools: vec![],
                    message: format!("端点返回异常状态 HTTP {}", status.as_u16()),
                }
            }
        }
        Err(e) => McpProbeResult {
            id: entry.id.clone(),
            ok: false,
            latency_ms: started.elapsed().as_millis() as u64,
            server_name: None,
            server_version: None,
            tools: vec![],
            message: format!("连接失败: {e}"),
        },
    }
}

fn probe_stdio_mcp(entry: &McpEntry, started: Instant) -> McpProbeResult {
    let Some(ref raw_cmd) = entry.command else {
        return McpProbeResult {
            id: entry.id.clone(),
            ok: false,
            latency_ms: 0,
            server_name: None,
            server_version: None,
            tools: vec![],
            message: "未配置 stdio 启动命令".into(),
        };
    };

    let resolved = crate::paths::which_binary(raw_cmd);
    let Some(cmd_path) = resolved else {
        return McpProbeResult {
            id: entry.id.clone(),
            ok: false,
            latency_ms: started.elapsed().as_millis() as u64,
            server_name: None,
            server_version: None,
            tools: vec![],
            message: format!("在 PATH 中找不到可执行文件: {raw_cmd}"),
        };
    };

    let mut command = {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let low = cmd_path.to_string_lossy().to_ascii_lowercase();
            let mut c = if low.ends_with(".cmd") || low.ends_with(".bat") {
                let mut cc = Command::new("cmd");
                cc.arg("/C").arg(&cmd_path);
                cc
            } else {
                Command::new(&cmd_path)
            };
            c.creation_flags(CREATE_NO_WINDOW);
            c
        }
        #[cfg(not(windows))]
        {
            Command::new(&cmd_path)
        }
    };

    command
        .args(&entry.args)
        .envs(&entry.env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    if let Some(ref cwd) = entry.cwd {
        if !cwd.trim().is_empty() {
            command.current_dir(expand_path(cwd));
        }
    }

    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            return McpProbeResult {
                id: entry.id.clone(),
                ok: false,
                latency_ms: started.elapsed().as_millis() as u64,
                server_name: None,
                server_version: None,
                tools: vec![],
                message: format!("启动 MCP 进程失败: {e}"),
            };
        }
    };

    let mut stdin = match child.stdin.take() {
        Some(s) => s,
        None => {
            let _ = child.kill();
            return McpProbeResult {
                id: entry.id.clone(),
                ok: false,
                latency_ms: started.elapsed().as_millis() as u64,
                server_name: None,
                server_version: None,
                tools: vec![],
                message: "无法打开进程 stdin".into(),
            };
        }
    };
    let stdout = match child.stdout.take() {
        Some(s) => s,
        None => {
            let _ = child.kill();
            return McpProbeResult {
                id: entry.id.clone(),
                ok: false,
                latency_ms: started.elapsed().as_millis() as u64,
                server_name: None,
                server_version: None,
                tools: vec![],
                message: "无法打开进程 stdout".into(),
            };
        }
    };

    // 发送 initialize + initialized + tools/list
    let init_req = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2024-11-05",
            "capabilities": {},
            "clientInfo": { "name": "Easy-AgentHub", "version": env!("CARGO_PKG_VERSION") }
        }
    });
    let notif = json!({
        "jsonrpc": "2.0",
        "method": "notifications/initialized"
    });
    let list_req = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/list",
        "params": {}
    });

    let _ = writeln!(stdin, "{}", init_req);
    let _ = writeln!(stdin, "{}", notif);
    let _ = writeln!(stdin, "{}", list_req);
    let _ = stdin.flush();

    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let mut sname: Option<String> = None;
        let mut sver: Option<String> = None;
        let mut tools: Vec<McpToolBrief> = Vec::new();
        let mut got_init = false;
        let mut got_tools = false;

        while (!got_init || !got_tools) && reader.read_line(&mut line).unwrap_or(0) > 0 {
            if let Ok(v) = serde_json::from_str::<Value>(line.trim()) {
                let id_num = v.get("id").and_then(|i| i.as_i64());
                if id_num == Some(1) {
                    got_init = true;
                    sname = v
                        .pointer("/result/serverInfo/name")
                        .and_then(|s| s.as_str())
                        .map(|s| s.to_string());
                    sver = v
                        .pointer("/result/serverInfo/version")
                        .and_then(|s| s.as_str())
                        .map(|s| s.to_string());
                } else if id_num == Some(2) {
                    got_tools = true;
                    if let Some(arr) = v.pointer("/result/tools").and_then(|t| t.as_array()) {
                        for item in arr {
                            if let Some(name) = item.get("name").and_then(|s| s.as_str()) {
                                tools.push(McpToolBrief {
                                    name: name.to_string(),
                                    description: item
                                        .get("description")
                                        .and_then(|s| s.as_str())
                                        .unwrap_or("")
                                        .chars()
                                        .take(120)
                                        .collect(),
                                });
                            }
                        }
                    }
                }
            }
            line.clear();
        }
        let _ = tx.send((got_init, sname, sver, tools));
    });

    let wait_secs = entry.timeout_sec.unwrap_or(10).clamp(4, 15);
    let outcome = rx.recv_timeout(Duration::from_secs(wait_secs));
    drop(stdin);
    let _ = child.kill();
    let _ = child.wait();

    let ms = started.elapsed().as_millis() as u64;
    match outcome {
        Ok((true, sname, sver, tools)) => McpProbeResult {
            id: entry.id.clone(),
            ok: true,
            latency_ms: ms,
            server_name: sname,
            server_version: sver,
            message: format!("握手成功，发现 {} 个工具（{} ms）", tools.len(), ms),
            tools,
        },
        Ok((false, _, _, _)) => McpProbeResult {
            id: entry.id.clone(),
            ok: false,
            latency_ms: ms,
            server_name: None,
            server_version: None,
            tools: vec![],
            message: "进程提前退出，未收到 MCP initialize 响应".into(),
        },
        Err(_) => McpProbeResult {
            id: entry.id.clone(),
            ok: false,
            latency_ms: ms,
            server_name: None,
            server_version: None,
            tools: vec![],
            message: format!("等待 MCP 握手超时（>{wait_secs}s）"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_mcp(id: &str) -> McpEntry {
        McpEntry {
            id: id.into(),
            name: id.into(),
            description: "test".into(),
            transport: McpTransport::Stdio,
            command: Some("npx".into()),
            args: vec!["-y".into(), "demo-mcp".into()],
            env: BTreeMap::from([("MODE".into(), "prod".into())]),
            cwd: None,
            url: None,
            headers: BTreeMap::new(),
            timeout_sec: Some(30),
            tags: vec![],
            enabled: true,
            source: "manual".into(),
        }
    }

    #[test]
    fn json_merge_preserves_other_keys_and_unmanaged_servers() {
        let before = r#"{
  "userID": "u-123",
  "projects": { "a": true },
  "mcpServers": {
    "native_builtin": { "command": "builtin.exe", "args": [] },
    "old_managed": { "command": "old", "args": [] }
  }
}"#;
        let m1 = sample_mcp("demo");
        let managed = vec!["old_managed".into(), "demo".into()];
        let out = render_merged_mcp_config(
            before,
            &McpConfigFormat::JsonMcpServers,
            &managed,
            &[&m1],
        )
        .unwrap();
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["userID"], "u-123");
        assert!(v["mcpServers"].get("native_builtin").is_some());
        assert!(v["mcpServers"].get("old_managed").is_none());
        assert_eq!(v["mcpServers"]["demo"]["command"], "npx");
    }

    #[test]
    fn toml_merge_preserves_comments_and_other_tables() {
        let before = r#"# User Codex config
model = "gpt-6.1-terra"

[desktop]
localeOverride = "zh-CN"

[mcp_servers.node_repl]
command = "node_repl.exe"
args = []
"#;
        let m1 = sample_mcp("easybow");
        let managed = vec!["easybow".into()];
        let out = render_merged_mcp_config(
            before,
            &McpConfigFormat::TomlMcpServers,
            &managed,
            &[&m1],
        )
        .unwrap();
        assert!(out.contains("# User Codex config"));
        assert!(out.contains("localeOverride = \"zh-CN\""));
        assert!(out.contains("[mcp_servers.node_repl]"));
        assert!(out.contains("[mcp_servers.easybow]"));
        assert!(out.contains("command = \"npx\""));
    }
}
