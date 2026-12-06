//! 自建云端多机同步客户端引擎（兼容 `server/agenthub-sync` REST API v1）。
//!
//! 核心能力与安全红线：
//! - 支持直接输入云端服务器 IP（如 `192.168.1.10`）或完整 URL，自动探测 `/agenthub-sync` / `:9446` 端点；
//! - 所有 Skill 目录按确定性 SHA-256 指纹与云端实时比对（已一致 / 仅本地 / 仅云端 / 本地较新 / 云端较新 / 有差异）；
//! - 支持选择性推送到云端、选择性下载到本地、下载前自动本地备份、下载后一键软连分发至本机 AI 工具；
//! - 配置同步严格复用 `sanitize_hub_state` 与 `import_bundle_merge`，绝不向云端上传任何明文 API Key / Token，
//!   拉取合并时严格保留本机已有真实密钥；
//! - 下载解包全程防路径穿越（`validate_rel_path`）、防解压炸弹（流式上限截断）、逐文件与整包双 SHA-256 强校验。

use crate::config_sync::atomic_write;
use crate::link_engine::{copy_dir_recursive, inspect_path, LinkInspect};
use crate::model::{
    AppSettings, CloudBatchResult, CloudConfigMeta, CloudConnectionInfo, CloudItemActionLog,
    CloudOverview, CloudRuleMeta, CloudSkillDiffItem, CloudSkillMeta, CloudSyncConfig, HubState,
};
use crate::paths::{
    backups_hub_dir, expand_path, rules_hub_dir, skills_hub_dir, validate_safe_slug,
};
use crate::skills_hub::{parse_skill_meta, scan_all_skills, sync_agent_skills};
use crate::store::{save_hub_state, sync_everything};
use crate::sync_cloud::{import_bundle_merge, sanitize_hub_state};
use crate::updater::{sha256_hex, validate_rel_path};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::{DateTime, Local, Utc};
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use walkdir::WalkDir;

const MAX_SKILL_RAW_BYTES: u64 = 50 * 1024 * 1024;
const MAX_DECOMPRESSED_BYTES: u64 = 120 * 1024 * 1024;

#[derive(Debug, Deserialize)]
struct HealthResp {
    status: String,
    service: String,
    #[serde(default)]
    version: String,
}

#[derive(Debug, Deserialize)]
struct AuthVerifyResp {
    ok: bool,
    #[serde(default)]
    version: String,
    #[serde(default)]
    namespaces: Vec<String>,
    #[serde(default)]
    storage_bytes: u64,
    #[serde(default)]
    quota_bytes: u64,
}

#[derive(Debug, Deserialize)]
struct CatalogResp {
    namespace: String,
    #[serde(default)]
    server_time: String,
    #[serde(default)]
    storage_bytes: u64,
    #[serde(default)]
    quota_bytes: u64,
    #[serde(default)]
    skills: Vec<CloudSkillMeta>,
    #[serde(default)]
    rules: Vec<CloudRuleMeta>,
    #[serde(default)]
    config: CloudConfigMeta,
}

#[derive(Debug, Serialize, Deserialize)]
struct SkillBundleFile {
    path: String,
    size: u64,
    sha256: String,
    #[serde(default = "default_file_mode")]
    mode: u32,
    content_b64: String,
}

fn default_file_mode() -> u32 {
    0o644
}

#[derive(Debug, Serialize, Deserialize)]
struct SkillBundlePayload {
    schema: u32,
    id: String,
    name: String,
    description: String,
    version: Option<String>,
    device_name: String,
    updated_at: String,
    content_sha256: String,
    files: Vec<SkillBundleFile>,
}

#[derive(Debug, Serialize, Deserialize)]
struct RuleBundleItem {
    filename: String,
    size: u64,
    sha256: String,
    content_b64: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ConfigBundlePayload {
    schema: u32,
    device_name: String,
    updated_at: String,
    hub_sanitized_json: String,
    #[serde(default)]
    rules: Vec<RuleBundleItem>,
}

#[derive(Debug, Deserialize)]
struct ServerErrorBody {
    error: Option<String>,
}

fn build_client(timeout_secs: u64) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(format!("EasyAgentHub/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| format!("初始化 HTTP 客户端失败: {e}"))
}

fn extract_error_msg(status: reqwest::StatusCode, text: &str) -> String {
    if let Ok(parsed) = serde_json::from_str::<ServerErrorBody>(text) {
        if let Some(err) = parsed.error {
            if status.as_u16() == 401 {
                return format!("访问令牌无效或未填写（401: {err}）");
            }
            if status.as_u16() == 429 {
                return format!("错误次数过多，请稍后再试（429: {err}）");
            }
            return format!("服务端返回错误（HTTP {}）: {err}", status.as_u16());
        }
    }
    if status.as_u16() == 401 {
        return "访问令牌无效或未填写（HTTP 401）".into();
    }
    format!(
        "服务端返回异常状态码 HTTP {} {}",
        status.as_u16(),
        text.trim().chars().take(160).collect::<String>()
    )
}

fn looks_like_ipv4_or_localhost(host: &str) -> bool {
    if host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| p.parse::<u8>().is_ok())
}

/// 将用户输入的 IP / 域名 / URL 规范化为有序探测候选列表。
///
/// 例如输入 `203.0.113.10` → `["http://203.0.113.10/agenthub-sync", "http://203.0.113.10:9446", "http://203.0.113.10"]`
/// 输入显式 `https://` 时绝不自动降级为 `http://`。
pub fn normalize_candidate_urls(raw_input: &str) -> Result<Vec<String>, String> {
    let trimmed = raw_input.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("请先输入云端服务器 IP 地址或完整 URL".into());
    }
    if trimmed.chars().any(|c| c.is_whitespace()) {
        return Err("服务器地址不能包含空格".into());
    }

    let (explicit_scheme, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (Some("https"), r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (Some("http"), r)
    } else {
        (None, trimmed)
    };

    if rest.is_empty() {
        return Err("服务器地址格式无效".into());
    }

    let (authority, path_part) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].trim_end_matches('/')),
        None => (rest, ""),
    };
    if authority.is_empty() {
        return Err("服务器主机名或 IP 不能为空".into());
    }

    let has_port = if authority.starts_with('[') {
        authority.contains("]:")
    } else {
        authority.contains(':')
    };

    let mut out: Vec<String> = Vec::new();
    let mut push_unique = |u: String| {
        if !out.contains(&u) {
            out.push(u);
        }
    };

    match explicit_scheme {
        Some("https") => {
            if !path_part.is_empty() {
                push_unique(format!("https://{authority}{path_part}"));
            } else if has_port {
                push_unique(format!("https://{authority}"));
                push_unique(format!("https://{authority}/agenthub-sync"));
            } else {
                push_unique(format!("https://{authority}/agenthub-sync"));
                push_unique(format!("https://{authority}"));
            }
        }
        Some("http") => {
            if !path_part.is_empty() {
                push_unique(format!("http://{authority}{path_part}"));
            } else if has_port {
                push_unique(format!("http://{authority}"));
                push_unique(format!("http://{authority}/agenthub-sync"));
            } else {
                push_unique(format!("http://{authority}/agenthub-sync"));
                push_unique(format!("http://{authority}:9446"));
                push_unique(format!("http://{authority}"));
            }
        }
        _ => {
            let is_ip_or_local = looks_like_ipv4_or_localhost(authority) || authority.starts_with('[');
            if !path_part.is_empty() {
                if !is_ip_or_local {
                    push_unique(format!("https://{authority}{path_part}"));
                }
                push_unique(format!("http://{authority}{path_part}"));
            } else if has_port {
                push_unique(format!("http://{authority}"));
                push_unique(format!("http://{authority}/agenthub-sync"));
            } else if is_ip_or_local {
                push_unique(format!("http://{authority}/agenthub-sync"));
                push_unique(format!("http://{authority}:9446"));
                push_unique(format!("http://{authority}"));
            } else {
                push_unique(format!("https://{authority}/agenthub-sync"));
                push_unique(format!("https://{authority}"));
                push_unique(format!("http://{authority}/agenthub-sync"));
                push_unique(format!("http://{authority}:9446"));
                push_unique(format!("http://{authority}"));
            }
        }
    }

    Ok(out)
}

pub fn validate_namespace(ns: &str) -> Result<String, String> {
    let trimmed = ns.trim();
    let effective = if trimmed.is_empty() { "default" } else { trimmed };
    if effective.len() > 64
        || effective == "."
        || effective == ".."
        || !effective
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err("命名空间仅支持 1-64 位字母、数字、点、下划线或短横线".into());
    }
    Ok(effective.to_string())
}

/// 探测可用服务端基址并返回 (resolved_url, version, latency_ms)
fn resolve_server_base(cfg: &CloudSyncConfig) -> Result<(String, String, u64), String> {
    let mut candidates = Vec::new();
    let raw_trimmed = cfg.server_url.trim().trim_end_matches('/');
    // 若已有缓存的 resolved_url 且仍与当前输入匹配，优先直连加速
    if let Some(ref cached) = cfg.resolved_url {
        let c = cached.trim().trim_end_matches('/');
        if !c.is_empty() && !raw_trimmed.is_empty() && c.contains(raw_trimmed.trim_start_matches("http://").trim_start_matches("https://")) {
            candidates.push(c.to_string());
        }
    }
    for cand in normalize_candidate_urls(&cfg.server_url)? {
        if !candidates.contains(&cand) {
            candidates.push(cand);
        }
    }

    let client = build_client(6)?;
    let mut last_err = String::new();

    for cand in &candidates {
        let url = format!("{cand}/v1/health");
        let start = Instant::now();
        match client.get(&url).send() {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(h) = resp.json::<HealthResp>() {
                    if h.status == "ok" && h.service == "easy-agenthub-sync" {
                        let ms = start.elapsed().as_millis() as u64;
                        return Ok((cand.clone(), h.version, ms));
                    }
                }
                last_err = format!("{url} 返回的不是 Easy-AgentHub 云同步服务");
            }
            Ok(resp) => {
                last_err = format!("{url} 返回 HTTP {}", resp.status().as_u16());
            }
            Err(e) => {
                last_err = format!("无法连接 {cand}: {e}");
            }
        }
    }

    Err(format!(
        "未在指定地址探测到 Easy-AgentHub 云同步服务（已尝试 {}）。最后错误：{last_err}",
        candidates.join(" / ")
    ))
}

/// 测试云端服务器连通性与访问令牌有效性
pub fn probe_cloud_server(cfg: &CloudSyncConfig) -> Result<CloudConnectionInfo, String> {
    let (resolved_url, version, latency_ms) = resolve_server_base(cfg)?;
    let token = cfg.token.trim();
    if token.is_empty() {
        return Ok(CloudConnectionInfo {
            ok: true,
            auth_ok: false,
            resolved_url,
            server_version: version,
            latency_ms,
            storage_bytes: 0,
            quota_bytes: 0,
            namespaces: vec!["default".into()],
            message: "已发现云同步服务，请填写访问令牌（Sync Token）以完成鉴权".into(),
        });
    }

    let client = build_client(10)?;
    let verify_url = format!("{resolved_url}/v1/auth/verify");
    let resp = client
        .get(&verify_url)
        .bearer_auth(token)
        .send()
        .map_err(|e| format!("鉴权请求失败: {e}"))?;
    let status = resp.status();
    let text = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Ok(CloudConnectionInfo {
            ok: true,
            auth_ok: false,
            resolved_url,
            server_version: version,
            latency_ms,
            storage_bytes: 0,
            quota_bytes: 0,
            namespaces: vec![],
            message: extract_error_msg(status, &text),
        });
    }
    let body: AuthVerifyResp =
        serde_json::from_str(&text).map_err(|e| format!("解析服务端鉴权响应失败: {e}"))?;
    Ok(CloudConnectionInfo {
        ok: true,
        auth_ok: body.ok,
        resolved_url,
        server_version: if body.version.is_empty() { version } else { body.version },
        latency_ms,
        storage_bytes: body.storage_bytes,
        quota_bytes: body.quota_bytes,
        namespaces: if body.namespaces.is_empty() {
            vec!["default".into()]
        } else {
            body.namespaces
        },
        message: "连接成功，访问令牌验证通过".into(),
    })
}

fn should_skip_skill_entry(rel: &Path) -> bool {
    for comp in rel.components() {
        let s = comp.as_os_str().to_string_lossy();
        if matches!(
            s.as_ref(),
            ".git"
                | "__pycache__"
                | "node_modules"
                | ".venv"
                | "venv"
                | ".pytest_cache"
                | ".DS_Store"
                | "Thumbs.db"
        ) {
            return true;
        }
    }
    if let Some(ext) = rel.extension().and_then(|e| e.to_str()) {
        if ext.eq_ignore_ascii_case("pyc") || ext.eq_ignore_ascii_case("pyo") {
            return true;
        }
    }
    false
}

/// 计算规范 Skill 内容 SHA-256（与 Python 服务端 `compute_skill_content_hash` 逐字节一致）
pub fn compute_canonical_skill_hash(entries: &[(String, u64, String)]) -> String {
    let mut sorted: Vec<&(String, u64, String)> = entries.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut hasher = Sha256::new();
    for (path, size, sha) in sorted {
        hasher.update(format!("{path}:{size}:{sha}\n").as_bytes());
    }
    let bytes = hasher.finalize();
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

struct LocalSkillDigest {
    content_sha256: String,
    file_count: usize,
    total_size: u64,
    latest_mtime: Option<DateTime<Utc>>,
}

fn digest_skill_dir(dir: &Path) -> Result<LocalSkillDigest, String> {
    let mut entries: Vec<(String, u64, String)> = Vec::new();
    let mut total_size = 0u64;
    let mut latest_sys: Option<SystemTime> = None;

    for ent in WalkDir::new(dir).follow_links(false).into_iter().flatten() {
        let Ok(rel) = ent.path().strip_prefix(dir) else {
            continue;
        };
        if rel.as_os_str().is_empty() || should_skip_skill_entry(rel) {
            continue;
        }
        if !ent.file_type().is_file() {
            continue;
        }
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if validate_rel_path(&rel_str).is_err() {
            continue;
        }
        let data = fs::read(ent.path())
            .map_err(|e| format!("读取 Skill 文件失败 ({}): {e}", ent.path().display()))?;
        let sz = data.len() as u64;
        total_size = total_size.saturating_add(sz);
        let sha = sha256_hex(&data);
        entries.push((rel_str, sz, sha));

        if let Some(mt) = ent.metadata().ok().and_then(|m| m.modified().ok()) {
            if latest_sys.map(|prev| mt > prev).unwrap_or(true) {
                latest_sys = Some(mt);
            }
        }
    }

    let content_sha256 = compute_canonical_skill_hash(&entries);
    let latest_mtime = latest_sys.map(DateTime::<Utc>::from);
    Ok(LocalSkillDigest {
        content_sha256,
        file_count: entries.len(),
        total_size,
        latest_mtime,
    })
}

fn pack_skill_dir(
    skill_id: &str,
    dir: &Path,
    device_name: &str,
) -> Result<SkillBundlePayload, String> {
    let safe_id = validate_safe_slug(skill_id)?;
    let (name, description, version, _) = parse_skill_meta(dir);
    let mut files: Vec<SkillBundleFile> = Vec::new();
    let mut hash_entries: Vec<(String, u64, String)> = Vec::new();
    let mut total_size = 0u64;
    let mut seen_lower: HashSet<String> = HashSet::new();

    for ent in WalkDir::new(dir).follow_links(false).into_iter().flatten() {
        let Ok(rel) = ent.path().strip_prefix(dir) else {
            continue;
        };
        if rel.as_os_str().is_empty() || should_skip_skill_entry(rel) {
            continue;
        }
        if !ent.file_type().is_file() {
            continue;
        }
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        validate_rel_path(&rel_str)?;
        if !seen_lower.insert(rel_str.to_ascii_lowercase()) {
            return Err(format!("Skill 存在大小写冲突文件路径: {rel_str}"));
        }

        let data = fs::read(ent.path())
            .map_err(|e| format!("读取文件失败 ({}): {e}", ent.path().display()))?;
        let sz = data.len() as u64;
        total_size = total_size.saturating_add(sz);
        if total_size > MAX_SKILL_RAW_BYTES {
            return Err(format!(
                "Skill「{safe_id}」体积超过上限（{} MB）",
                MAX_SKILL_RAW_BYTES / (1024 * 1024)
            ));
        }

        let sha = sha256_hex(&data);
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            ent.metadata()
                .map(|m| m.permissions().mode() & 0o777)
                .unwrap_or(0o644)
        };
        #[cfg(not(unix))]
        let mode = if rel_str.ends_with(".sh") { 0o755 } else { 0o644 };

        hash_entries.push((rel_str.clone(), sz, sha.clone()));
        files.push(SkillBundleFile {
            path: rel_str,
            size: sz,
            sha256: sha,
            mode,
            content_b64: B64.encode(&data),
        });
    }

    if files.is_empty() {
        return Err(format!("Skill「{safe_id}」目录内没有任何可上传文件"));
    }

    files.sort_by(|a, b| a.path.cmp(&b.path));
    let content_sha256 = compute_canonical_skill_hash(&hash_entries);

    Ok(SkillBundlePayload {
        schema: 1,
        id: safe_id,
        name,
        description,
        version,
        device_name: device_name.trim().to_string(),
        updated_at: Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        content_sha256,
        files,
    })
}

fn gzip_json<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let raw = serde_json::to_vec(value).map_err(|e| format!("序列化 JSON 失败: {e}"))?;
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&raw).map_err(|e| format!("Gzip 压缩失败: {e}"))?;
    enc.finish().map_err(|e| format!("完成 Gzip 压缩失败: {e}"))
}

fn bounded_gunzip(raw: &[u8], limit: u64) -> Result<Vec<u8>, String> {
    if raw.len() >= 2 && raw[0] == 0x1f && raw[1] == 0x8b {
        let gz = GzDecoder::new(raw);
        let mut limited = gz.take(limit.saturating_add(1));
        let mut out = Vec::new();
        limited
            .read_to_end(&mut out)
            .map_err(|e| format!("解压云端数据包失败: {e}"))?;
        if out.len() as u64 > limit {
            return Err("云端数据包解压体积超出安全上限，已中止".into());
        }
        Ok(out)
    } else {
        if raw.len() as u64 > limit {
            return Err("云端数据包体积超出安全上限".into());
        }
        Ok(raw.to_vec())
    }
}

fn backup_dir_before_overwrite(hub_root: &Path, dir: &Path, label: &str) -> Result<(), String> {
    let bdir = backups_hub_dir(hub_root);
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let short_id = &uuid::Uuid::new_v4().simple().to_string()[..6];
    let safe_label: String = label
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let dest = bdir.join(format!("{stamp}_{safe_label}_{short_id}")).join(
        dir.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("skill"),
    );
    copy_dir_recursive(dir, &dest)
}

fn backup_file_before_overwrite(hub_root: &Path, file: &Path, label: &str) -> Result<(), String> {
    if !file.is_file() {
        return Ok(());
    }
    let bdir = backups_hub_dir(hub_root);
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let short_id = &uuid::Uuid::new_v4().simple().to_string()[..6];
    let dest = bdir.join(format!("{stamp}_{label}_{short_id}")).join(
        file.file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("rule.md"),
    );
    if let Some(p) = dest.parent() {
        fs::create_dir_all(p).map_err(|e| format!("创建备份目录失败: {e}"))?;
    }
    fs::copy(file, &dest).map_err(|e| format!("备份原规则文件失败: {e}"))?;
    Ok(())
}

/// 获取本地与云端的完整比对总览（Skills 逐项比对 + 配置/规则快照状态）
pub fn fetch_cloud_overview(
    hub_root: &Path,
    state: &HubState,
    cfg: &CloudSyncConfig,
) -> Result<CloudOverview, String> {
    let token = cfg.token.trim();
    if token.is_empty() {
        return Err("请先填写云端访问令牌（Sync Token）".into());
    }
    let ns = validate_namespace(&cfg.namespace)?;
    let (resolved_url, _, _) = resolve_server_base(cfg)?;
    let client = build_client(20)?;

    let url = format!("{resolved_url}/v1/sync/{ns}/catalog");
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .send()
        .map_err(|e| format!("获取云端目录失败: {e}"))?;
    let status = resp.status();
    let text = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(extract_error_msg(status, &text));
    }
    let catalog: CatalogResp =
        serde_json::from_str(&text).map_err(|e| format!("解析云端目录 JSON 失败: {e}"))?;

    let local_skills = scan_all_skills(hub_root, &state.agents);
    let local_map: BTreeMap<String, &crate::model::SkillInfo> =
        local_skills.iter().map(|s| (s.id.clone(), s)).collect();
    let cloud_map: BTreeMap<String, &CloudSkillMeta> =
        catalog.skills.iter().map(|s| (s.id.clone(), s)).collect();

    let mut all_ids: BTreeSet<String> = BTreeSet::new();
    all_ids.extend(local_map.keys().cloned());
    all_ids.extend(cloud_map.keys().cloned());

    let hub_skills = skills_hub_dir(hub_root);
    let mut diffs = Vec::new();
    let mut synced_count = 0usize;
    let mut local_only_count = 0usize;
    let mut cloud_only_count = 0usize;
    let mut diff_count = 0usize;

    for id in all_ids {
        let local_opt = local_map.get(&id).copied();
        let cloud_opt = cloud_map.get(&id).copied();

        let (local_digest, local_agents) = if let Some(ls) = local_opt {
            let dir = if ls.in_hub {
                hub_skills.join(&id)
            } else {
                ls.deployments
                    .iter()
                    .find(|d| d.state == "local_copy")
                    .map(|d| PathBuf::from(&d.target_path))
                    .unwrap_or_else(|| hub_skills.join(&id))
            };
            let dig = if dir.is_dir() {
                digest_skill_dir(&dir).ok()
            } else {
                None
            };
            let agents: Vec<String> = ls
                .deployments
                .iter()
                .map(|d| d.agent_name.clone())
                .collect();
            (dig, agents)
        } else {
            (None, vec![])
        };

        let has_local = local_digest.is_some();
        let has_cloud = cloud_opt.is_some();

        let status_str = match (&local_digest, cloud_opt) {
            (Some(ld), Some(cm)) => {
                if ld.content_sha256 == cm.content_sha256 {
                    synced_count += 1;
                    "synced"
                } else {
                    diff_count += 1;
                    let cloud_dt = DateTime::parse_from_rfc3339(&cm.updated_at)
                        .ok()
                        .map(|d| d.with_timezone(&Utc));
                    match (ld.latest_mtime, cloud_dt) {
                        (Some(lt), Some(ct)) if lt > ct + chrono::Duration::seconds(5) => {
                            "local_newer"
                        }
                        (Some(lt), Some(ct)) if ct > lt + chrono::Duration::seconds(5) => {
                            "cloud_newer"
                        }
                        _ => "modified",
                    }
                }
            }
            (Some(_), None) => {
                local_only_count += 1;
                "local_only"
            }
            (None, Some(_)) => {
                cloud_only_count += 1;
                "cloud_only"
            }
            (None, None) => continue,
        };

        let name = local_opt
            .map(|l| l.name.clone())
            .or_else(|| cloud_opt.map(|c| c.name.clone()))
            .unwrap_or_else(|| id.clone());
        let description = local_opt
            .filter(|l| !l.description.is_empty())
            .map(|l| l.description.clone())
            .or_else(|| cloud_opt.map(|c| c.description.clone()))
            .unwrap_or_default();

        diffs.push(CloudSkillDiffItem {
            id,
            name,
            description,
            status: status_str.into(),
            has_local,
            in_hub: local_opt.map(|l| l.in_hub).unwrap_or(false),
            local_sha256: local_digest.as_ref().map(|d| d.content_sha256.clone()),
            local_file_count: local_digest.as_ref().map(|d| d.file_count).unwrap_or(0),
            local_size_bytes: local_digest.as_ref().map(|d| d.total_size).unwrap_or(0),
            local_modified_at: local_digest.as_ref().and_then(|d| {
                d.latest_mtime
                    .map(|t| t.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
            }),
            local_agents,
            has_cloud,
            cloud_sha256: cloud_opt.map(|c| c.content_sha256.clone()),
            cloud_file_count: cloud_opt.map(|c| c.file_count).unwrap_or(0),
            cloud_size_bytes: cloud_opt.map(|c| c.total_size).unwrap_or(0),
            cloud_updated_at: cloud_opt.map(|c| {
                DateTime::parse_from_rfc3339(&c.updated_at)
                    .map(|dt| dt.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string())
                    .unwrap_or_else(|_| c.updated_at.clone())
            }),
            cloud_device_name: cloud_opt
                .map(|c| c.device_name.clone())
                .filter(|s| !s.is_empty()),
        });
    }

    // 排序优先级：差异 / 仅云端 / 仅本地 在前，已一致在后
    let status_rank = |s: &str| -> u8 {
        match s {
            "cloud_newer" => 0,
            "local_newer" => 1,
            "modified" => 2,
            "cloud_only" => 3,
            "local_only" => 4,
            _ => 5,
        }
    };
    diffs.sort_by(|a, b| {
        status_rank(&a.status)
            .cmp(&status_rank(&b.status))
            .then_with(|| a.id.to_ascii_lowercase().cmp(&b.id.to_ascii_lowercase()))
    });

    Ok(CloudOverview {
        resolved_url,
        namespace: catalog.namespace,
        server_time: catalog.server_time,
        storage_bytes: catalog.storage_bytes,
        quota_bytes: catalog.quota_bytes,
        skills: diffs,
        cloud_config: catalog.config,
        cloud_rules: catalog.rules,
        local_mcp_count: state.mcps.len(),
        local_preset_count: state.presets.len(),
        local_cli_count: state.cli_tools.len(),
        local_rule_count: state.rules.len(),
        synced_count,
        local_only_count,
        cloud_only_count,
        diff_count,
    })
}

/// 若 Skill 仅存在于某个 AI 工具目录而尚未进入中央库，无损复制一份进入 `~/.easy-agenthub/skills/<id>`
fn ensure_skill_in_hub_for_push(
    hub_root: &Path,
    state: &HubState,
    skill_id: &str,
) -> Result<PathBuf, String> {
    let safe_id = validate_safe_slug(skill_id)?;
    let hub_target = skills_hub_dir(hub_root).join(&safe_id);
    if hub_target.is_dir() {
        return Ok(hub_target);
    }

    let mut best: Option<(SystemTime, PathBuf)> = None;
    for agent in &state.agents {
        let Some(ref raw_dir) = agent.skills_dir else {
            continue;
        };
        let cand = expand_path(raw_dir).join(&safe_id);
        if matches!(inspect_path(&cand), LinkInspect::RegularDir) {
            let mt = fs::metadata(&cand)
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            if best.as_ref().map(|(b, _)| mt > *b).unwrap_or(true) {
                best = Some((mt, cand));
            }
        }
    }
    let Some((_, src)) = best else {
        return Err(format!("本机未找到 Skill 目录: {safe_id}"));
    };
    copy_dir_recursive(&src, &hub_target)?;
    Ok(hub_target)
}

/// 将选中的本地 Skills 推送到云端服务器
pub fn push_skills_to_cloud(
    hub_root: &Path,
    state: &HubState,
    cfg: &CloudSyncConfig,
    skill_ids: &[String],
) -> Result<CloudBatchResult, String> {
    if skill_ids.is_empty() {
        return Err("请至少选择 1 个要推送的 Skill".into());
    }
    let token = cfg.token.trim();
    if token.is_empty() {
        return Err("请先填写云端访问令牌（Sync Token）".into());
    }
    let ns = validate_namespace(&cfg.namespace)?;
    let (resolved_url, _, _) = resolve_server_base(cfg)?;
    let client = build_client(120)?;

    let mut result = CloudBatchResult::default();
    for raw_id in skill_ids {
        let step = (|| -> Result<String, String> {
            let safe_id = validate_safe_slug(raw_id)?;
            let dir = ensure_skill_in_hub_for_push(hub_root, state, &safe_id)?;
            let bundle = pack_skill_dir(&safe_id, &dir, &cfg.device_name)?;
            let file_count = bundle.files.len();
            let gz = gzip_json(&bundle)?;
            let gz_kb = (gz.len() as f64) / 1024.0;
            let url = format!("{resolved_url}/v1/sync/{ns}/skills/{safe_id}");
            let resp = client
                .put(&url)
                .bearer_auth(token)
                .header("Content-Type", "application/gzip")
                .body(gz)
                .send()
                .map_err(|e| format!("网络请求失败: {e}"))?;
            let status = resp.status();
            let text = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(extract_error_msg(status, &text));
            }
            Ok(format!("已推送 {file_count} 个文件（传输 {gz_kb:.1} KB）"))
        })();

        match step {
            Ok(detail) => {
                result.total_ok += 1;
                result.logs.push(CloudItemActionLog {
                    id: raw_id.clone(),
                    action: "push".into(),
                    status: "ok".into(),
                    detail,
                });
            }
            Err(err) => {
                result.total_errors += 1;
                result.logs.push(CloudItemActionLog {
                    id: raw_id.clone(),
                    action: "push".into(),
                    status: "error".into(),
                    detail: err,
                });
            }
        }
    }

    Ok(result)
}

/// 将云端 Skill 数据包安全校验并原子解压到本地中央仓库 `~/.easy-agenthub/skills/<id>`
fn unpack_skill_bundle_safely(
    hub_root: &Path,
    expected_id: &str,
    bundle: &SkillBundlePayload,
    auto_backup: bool,
) -> Result<usize, String> {
    let safe_id = validate_safe_slug(expected_id)?;
    if bundle.id != safe_id {
        return Err(format!(
            "云端 Skill 标识不匹配：期望 {safe_id}，实际 {}",
            bundle.id
        ));
    }
    if bundle.files.is_empty() {
        return Err("云端 Skill 数据包为空".into());
    }

    let mut decoded_files: Vec<(String, Vec<u8>, u32)> = Vec::with_capacity(bundle.files.len());
    let mut hash_entries: Vec<(String, u64, String)> = Vec::with_capacity(bundle.files.len());
    let mut seen_lower: HashSet<String> = HashSet::new();

    for f in &bundle.files {
        validate_rel_path(&f.path)?;
        if !seen_lower.insert(f.path.to_ascii_lowercase()) {
            return Err(format!("数据包存在重复文件路径: {}", f.path));
        }
        let bytes = B64
            .decode(f.content_b64.as_bytes())
            .map_err(|e| format!("Base64 解码失败 ({}): {e}", f.path))?;
        if bytes.len() as u64 != f.size {
            return Err(format!("文件大小校验未通过: {}", f.path));
        }
        let actual_sha = sha256_hex(&bytes);
        if actual_sha != f.sha256 {
            return Err(format!("文件 SHA-256 校验未通过: {}", f.path));
        }
        hash_entries.push((f.path.clone(), f.size, actual_sha));
        decoded_files.push((f.path.clone(), bytes, f.mode));
    }

    let computed_hash = compute_canonical_skill_hash(&hash_entries);
    if !bundle.content_sha256.is_empty() && computed_hash != bundle.content_sha256 {
        return Err("Skill 整包 SHA-256 校验未通过，已中止写入".into());
    }

    let hub_skills = skills_hub_dir(hub_root);
    fs::create_dir_all(&hub_skills).map_err(|e| format!("创建中央 Skills 目录失败: {e}"))?;

    let stage_dir = hub_skills.join(format!(".tmp-pull-{}", uuid::Uuid::new_v4().simple()));
    let write_res = (|| -> Result<(), String> {
        fs::create_dir_all(&stage_dir).map_err(|e| format!("创建暂存目录失败: {e}"))?;
        for (rel, bytes, mode) in &decoded_files {
            let dest = stage_dir.join(rel);
            if let Some(p) = dest.parent() {
                fs::create_dir_all(p).map_err(|e| format!("创建子目录失败: {e}"))?;
            }
            fs::write(&dest, bytes).map_err(|e| format!("写入文件失败 ({rel}): {e}"))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&dest, fs::Permissions::from_mode(*mode & 0o777));
            }
            let _ = mode;
        }
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_dir_all(&stage_dir);
        return Err(err);
    }

    let final_dir = hub_skills.join(&safe_id);
    if final_dir.exists() {
        if auto_backup {
            let _ = backup_dir_before_overwrite(hub_root, &final_dir, &format!("cloud_pull_{safe_id}"));
        }
        let swap_old = hub_skills.join(format!(".tmp-old-{}", uuid::Uuid::new_v4().simple()));
        if let Err(e) = fs::rename(&final_dir, &swap_old) {
            let _ = fs::remove_dir_all(&stage_dir);
            return Err(format!("替换本地旧 Skill 目录失败（可能被其他程序占用）: {e}"));
        }
        if let Err(e) = fs::rename(&stage_dir, &final_dir) {
            let _ = fs::rename(&swap_old, &final_dir);
            let _ = fs::remove_dir_all(&stage_dir);
            return Err(format!("落盘新 Skill 目录失败，已自动回滚旧版本: {e}"));
        }
        let _ = fs::remove_dir_all(&swap_old);
    } else if let Err(e) = fs::rename(&stage_dir, &final_dir) {
        let _ = fs::remove_dir_all(&stage_dir);
        return Err(format!("写入中央 Skill 目录失败: {e}"));
    }

    Ok(decoded_files.len())
}

/// 从云端下载选中的 Skills 到本地中央仓库，并可选自动软连分发到指定 AI 工具
pub fn pull_skills_from_cloud(
    hub_root: &Path,
    state: &mut HubState,
    settings: &AppSettings,
    cfg: &CloudSyncConfig,
    skill_ids: &[String],
    link_to_agents: Option<&[String]>,
) -> Result<CloudBatchResult, String> {
    if skill_ids.is_empty() {
        return Err("请至少选择 1 个要下载的 Skill".into());
    }
    let token = cfg.token.trim();
    if token.is_empty() {
        return Err("请先填写云端访问令牌（Sync Token）".into());
    }
    let ns = validate_namespace(&cfg.namespace)?;
    let (resolved_url, _, _) = resolve_server_base(cfg)?;
    let client = build_client(120)?;

    let mut result = CloudBatchResult::default();
    let mut pulled_ids: Vec<String> = Vec::new();

    for raw_id in skill_ids {
        let step = (|| -> Result<String, String> {
            let safe_id = validate_safe_slug(raw_id)?;
            let url = format!("{resolved_url}/v1/sync/{ns}/skills/{safe_id}");
            let resp = client
                .get(&url)
                .bearer_auth(token)
                .send()
                .map_err(|e| format!("网络请求失败: {e}"))?;
            let status = resp.status();
            if !status.is_success() {
                let text = resp.text().unwrap_or_default();
                return Err(extract_error_msg(status, &text));
            }
            let raw_bytes = resp
                .bytes()
                .map_err(|e| format!("读取响应数据失败: {e}"))?;
            let json_bytes = bounded_gunzip(&raw_bytes, MAX_DECOMPRESSED_BYTES)?;
            let bundle: SkillBundlePayload = serde_json::from_slice(&json_bytes)
                .map_err(|e| format!("解析云端 Skill 数据包失败: {e}"))?;
            let count = unpack_skill_bundle_safely(hub_root, &safe_id, &bundle, settings.auto_backup)?;
            pulled_ids.push(safe_id);
            Ok(format!("已下载校验并写入中央仓库（{count} 个文件）"))
        })();

        match step {
            Ok(detail) => {
                result.total_ok += 1;
                result.logs.push(CloudItemActionLog {
                    id: raw_id.clone(),
                    action: "pull".into(),
                    status: "ok".into(),
                    detail,
                });
            }
            Err(err) => {
                result.total_errors += 1;
                result.logs.push(CloudItemActionLog {
                    id: raw_id.clone(),
                    action: "pull".into(),
                    status: "error".into(),
                    detail: err,
                });
            }
        }
    }

    // 下载后自动软连到选定 AI 工具
    if !pulled_ids.is_empty() {
        if let Some(target_agents) = link_to_agents {
            if !target_agents.is_empty() {
                let mut linked_agents = 0usize;
                for agent in &mut state.agents {
                    if !target_agents.contains(&agent.id) || agent.skills_dir.is_none() {
                        continue;
                    }
                    for sid in &pulled_ids {
                        if !agent.assigned_skills.contains(sid) {
                            agent.assigned_skills.push(sid.clone());
                        }
                    }
                }
                let _ = save_hub_state(hub_root, state);

                for aid in target_agents {
                    if let Some(agent) = state.agents.iter().find(|a| &a.id == aid) {
                        if agent.skills_dir.is_some() {
                            let logs = sync_agent_skills(
                                hub_root,
                                agent,
                                &settings.link_mode,
                                settings.auto_backup,
                            );
                            if logs.iter().all(|l| l.status != "error") {
                                linked_agents += 1;
                            }
                        }
                    }
                }
                result.logs.push(CloudItemActionLog {
                    id: "auto-link".into(),
                    action: "pull".into(),
                    status: "ok".into(),
                    detail: format!(
                        "已为 {} 个已选 AI 工具建立/刷新软连接",
                        linked_agents
                    ),
                });
            }
        }
    }

    Ok(result)
}

/// 从云端删除选中的 Skills（仅删除云端副本，绝不触碰本机文件）
pub fn delete_cloud_skills(
    cfg: &CloudSyncConfig,
    skill_ids: &[String],
) -> Result<CloudBatchResult, String> {
    if skill_ids.is_empty() {
        return Err("请至少选择 1 个要删除的云端 Skill".into());
    }
    let token = cfg.token.trim();
    if token.is_empty() {
        return Err("请先填写云端访问令牌（Sync Token）".into());
    }
    let ns = validate_namespace(&cfg.namespace)?;
    let (resolved_url, _, _) = resolve_server_base(cfg)?;
    let client = build_client(30)?;

    let mut result = CloudBatchResult::default();
    for raw_id in skill_ids {
        let step = (|| -> Result<String, String> {
            let safe_id = validate_safe_slug(raw_id)?;
            let url = format!("{resolved_url}/v1/sync/{ns}/skills/{safe_id}");
            let resp = client
                .delete(&url)
                .bearer_auth(token)
                .send()
                .map_err(|e| format!("网络请求失败: {e}"))?;
            let status = resp.status();
            let text = resp.text().unwrap_or_default();
            if !status.is_success() {
                return Err(extract_error_msg(status, &text));
            }
            Ok("已从云端移除（本机文件完好保留）".into())
        })();

        match step {
            Ok(detail) => {
                result.total_ok += 1;
                result.logs.push(CloudItemActionLog {
                    id: raw_id.clone(),
                    action: "delete".into(),
                    status: "ok".into(),
                    detail,
                });
            }
            Err(err) => {
                result.total_errors += 1;
                result.logs.push(CloudItemActionLog {
                    id: raw_id.clone(),
                    action: "delete".into(),
                    status: "error".into(),
                    detail: err,
                });
            }
        }
    }

    Ok(result)
}

/// 将脱敏后的中央配置（MCP / 套件 / CLI / 工具分配）与全部全局规则推送到云端
pub fn push_config_to_cloud(
    hub_root: &Path,
    state: &HubState,
    cfg: &CloudSyncConfig,
) -> Result<String, String> {
    let token = cfg.token.trim();
    if token.is_empty() {
        return Err("请先填写云端访问令牌（Sync Token）".into());
    }
    let ns = validate_namespace(&cfg.namespace)?;
    let (resolved_url, _, _) = resolve_server_base(cfg)?;

    let clean = sanitize_hub_state(state);
    let hub_sanitized_json = serde_json::to_string_pretty(&clean)
        .map(|s| format!("{s}\n"))
        .map_err(|e| format!("序列化脱敏配置失败: {e}"))?;

    let rdir = rules_hub_dir(hub_root);
    let mut rules_payload = Vec::new();
    if rdir.is_dir() {
        if let Ok(rd) = fs::read_dir(&rdir) {
            for ent in rd.flatten() {
                let path = ent.path();
                if !path.is_file() {
                    continue;
                }
                let fname = ent.file_name().to_string_lossy().to_string();
                if fname.starts_with('.') || validate_safe_slug(&fname).is_err() {
                    continue;
                }
                let bytes = fs::read(&path)
                    .map_err(|e| format!("读取规则文件失败 ({fname}): {e}"))?;
                rules_payload.push(RuleBundleItem {
                    filename: fname,
                    size: bytes.len() as u64,
                    sha256: sha256_hex(&bytes),
                    content_b64: B64.encode(&bytes),
                });
            }
        }
    }
    rules_payload.sort_by(|a, b| a.filename.cmp(&b.filename));
    let rules_count = rules_payload.len();

    let payload = ConfigBundlePayload {
        schema: 1,
        device_name: cfg.device_name.trim().to_string(),
        updated_at: Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        hub_sanitized_json,
        rules: rules_payload,
    };
    let gz = gzip_json(&payload)?;
    let client = build_client(60)?;
    let url = format!("{resolved_url}/v1/sync/{ns}/config");
    let resp = client
        .put(&url)
        .bearer_auth(token)
        .header("Content-Type", "application/gzip")
        .body(gz)
        .send()
        .map_err(|e| format!("上传配置失败: {e}"))?;
    let status = resp.status();
    let text = resp.text().unwrap_or_default();
    if !status.is_success() {
        return Err(extract_error_msg(status, &text));
    }

    Ok(format!(
        "已推送脱敏配置（{} MCP、{} 套件、{} CLI）与 {} 个全局规则到云端（所有明文密钥已自动屏蔽）",
        clean.mcps.len(),
        clean.presets.len(),
        clean.cli_tools.len(),
        rules_count
    ))
}

/// 从云端拉取脱敏配置与全局规则并安全合并到本机（保留本机真实 API Key）
pub fn pull_config_from_cloud(
    hub_root: &Path,
    state: &mut HubState,
    settings: &AppSettings,
    cfg: &CloudSyncConfig,
    sync_after: bool,
) -> Result<String, String> {
    let token = cfg.token.trim();
    if token.is_empty() {
        return Err("请先填写云端访问令牌（Sync Token）".into());
    }
    let ns = validate_namespace(&cfg.namespace)?;
    let (resolved_url, _, _) = resolve_server_base(cfg)?;
    let client = build_client(60)?;
    let url = format!("{resolved_url}/v1/sync/{ns}/config");
    let resp = client
        .get(&url)
        .bearer_auth(token)
        .send()
        .map_err(|e| format!("拉取云端配置失败: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        let text = resp.text().unwrap_or_default();
        return Err(extract_error_msg(status, &text));
    }

    let raw = resp
        .bytes()
        .map_err(|e| format!("读取云端配置响应失败: {e}"))?;
    let json_bytes = bounded_gunzip(&raw, 32 * 1024 * 1024)?;
    let payload: ConfigBundlePayload = serde_json::from_slice(&json_bytes)
        .map_err(|e| format!("解析云端配置包失败: {e}"))?;

    // 1. 写入全局规则文件（覆写前自动备份）
    let rdir = rules_hub_dir(hub_root);
    fs::create_dir_all(&rdir).map_err(|e| format!("创建中央规则目录失败: {e}"))?;
    let mut rules_written = 0usize;
    for r in &payload.rules {
        let safe_name = validate_safe_slug(&r.filename)?;
        let bytes = B64
            .decode(r.content_b64.as_bytes())
            .map_err(|e| format!("解码规则文件失败 ({safe_name}): {e}"))?;
        if sha256_hex(&bytes) != r.sha256 {
            return Err(format!("规则文件 {safe_name} SHA-256 校验未通过"));
        }
        let dest = rdir.join(&safe_name);
        if dest.is_file() && settings.auto_backup {
            let _ = backup_file_before_overwrite(hub_root, &dest, "cloud_rule");
        }
        atomic_write(&dest, &bytes)?;
        rules_written += 1;
    }

    // 2. 合并规则档案元数据（import_bundle_merge 合并 MCP/套件/CLI/供应商/Agent 分配）
    if let Ok(incoming) = serde_json::from_str::<HubState>(&payload.hub_sanitized_json) {
        for rule in incoming.rules {
            if let Some(pos) = state.rules.iter().position(|x| x.id == rule.id) {
                state.rules[pos] = rule;
            } else {
                state.rules.push(rule);
            }
        }
    }

    let merge_msg = import_bundle_merge(hub_root, state, &payload.hub_sanitized_json)?;

    if sync_after {
        let sync_res = sync_everything(hub_root, state, settings);
        Ok(format!(
            "{merge_msg}；已同步 {rules_written} 个规则文件，并完成全机同步（成功 {} 项，失败 {} 项）",
            sync_res.total_ok, sync_res.total_errors
        ))
    } else {
        Ok(format!("{merge_msg}；已写入 {rules_written} 个规则文件"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_candidates_handles_ip_domain_and_explicit_urls() {
        let ip_cands = normalize_candidate_urls("203.0.113.10").unwrap();
        assert_eq!(
            ip_cands,
            vec![
                "http://203.0.113.10/agenthub-sync",
                "http://203.0.113.10:9446",
                "http://203.0.113.10",
            ]
        );

        let port_cands = normalize_candidate_urls("192.168.1.5:9446").unwrap();
        assert_eq!(
            port_cands,
            vec![
                "http://192.168.1.5:9446",
                "http://192.168.1.5:9446/agenthub-sync",
            ]
        );

        // 显式 https:// 绝不降级为 http://
        let https_cands = normalize_candidate_urls("https://sync.example.com").unwrap();
        assert!(https_cands.iter().all(|u| u.starts_with("https://")));

        let exact = normalize_candidate_urls("http://10.0.0.2/custom-sync/").unwrap();
        assert_eq!(exact, vec!["http://10.0.0.2/custom-sync"]);
    }

    #[test]
    fn skill_pack_gzip_unpack_roundtrip_and_hash_stability() {
        let base = std::env::temp_dir().join(format!("eah-cloud-test-{}", uuid::Uuid::new_v4()));
        let src_skill = base.join("src").join("demo-skill");
        fs::create_dir_all(src_skill.join("scripts")).unwrap();
        fs::create_dir_all(src_skill.join("__pycache__")).unwrap();
        fs::write(
            src_skill.join("SKILL.md"),
            "---\nname: demo-skill\ndescription: Cloud sync test\n---\n# Hi\n",
        )
        .unwrap();
        fs::write(src_skill.join("scripts").join("run.py"), "print(42)\n").unwrap();
        // 噪声目录应被跳过
        fs::write(src_skill.join("__pycache__").join("run.cpython-312.pyc"), b"junk").unwrap();

        let bundle = pack_skill_dir("demo-skill", &src_skill, "PC-TEST").unwrap();
        assert_eq!(bundle.files.len(), 2);
        let gz = gzip_json(&bundle).unwrap();
        let raw = bounded_gunzip(&gz, 1024 * 1024).unwrap();
        let decoded: SkillBundlePayload = serde_json::from_slice(&raw).unwrap();

        let hub_root = base.join("hub");
        let n = unpack_skill_bundle_safely(&hub_root, "demo-skill", &decoded, true).unwrap();
        assert_eq!(n, 2);

        let dest = skills_hub_dir(&hub_root).join("demo-skill");
        let digest = digest_skill_dir(&dest).unwrap();
        assert_eq!(digest.content_sha256, bundle.content_sha256);
        assert_eq!(digest.file_count, 2);

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn unpack_rejects_path_traversal_and_bad_hash() {
        let base = std::env::temp_dir().join(format!("eah-cloud-sec-{}", uuid::Uuid::new_v4()));
        let data = b"evil";
        let bad = SkillBundlePayload {
            schema: 1,
            id: "demo".into(),
            name: "demo".into(),
            description: "".into(),
            version: None,
            device_name: "X".into(),
            updated_at: "".into(),
            content_sha256: "".into(),
            files: vec![SkillBundleFile {
                path: "../escape.txt".into(),
                size: data.len() as u64,
                sha256: sha256_hex(data),
                mode: 0o644,
                content_b64: B64.encode(data),
            }],
        };
        assert!(unpack_skill_bundle_safely(&base, "demo", &bad, false).is_err());
        let _ = fs::remove_dir_all(&base);
    }
}
