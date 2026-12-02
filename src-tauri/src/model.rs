use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 链接策略
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LinkMode {
    /// Windows 优先目录使用 NTFS Junction（免管理员），文件优先 Symlink → HardLink → Copy
    Auto,
    /// 强制 Symlink（Windows 需开发者模式或管理员权限）
    Symlink,
    /// 仅镜像复制（兼容极端不支持联接的软件）
    Copy,
}

impl Default for LinkMode {
    fn default() -> Self {
        Self::Auto
    }
}

/// 应用全局设置（持久化到 ~/.easy-agenthub/settings.json）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: String, // "dark" | "light"
    pub link_mode: LinkMode,
    pub auto_backup: bool,
    pub hub_root_override: Option<String>,
    pub update_channel: String, // "stable" | "beta"
    pub update_auto_check: bool,
    pub minimize_to_tray: bool,
    #[serde(default)]
    pub instant_sync: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            link_mode: LinkMode::Auto,
            auto_backup: true,
            hub_root_override: None,
            update_channel: "stable".into(),
            update_auto_check: true,
            minimize_to_tray: false,
            instant_sync: false,
        }
    }
}

/// MCP 配置文件格式
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum McpConfigFormat {
    /// JSON 文件，键名为 `mcpServers`（Claude Code / Antigravity / Cursor / ZCode / WorkBuddy / CherryNeo / LM Studio 等）
    JsonMcpServers,
    /// JSON 文件，键名为 `servers`（VS Code）
    JsonServers,
    /// JSON 文件，键名为 `mcp`（OpenCode）
    JsonMcp,
    /// TOML 文件，表名为 `[mcp_servers.<id>]`（Codex / Grok）
    TomlMcpServers,
}

/// Skill 同步粒度
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SkillLinkGranularity {
    /// 按单个 Skill 独立建立目录联接（保留工具自带 .system 等内置 skill）
    PerSkill,
    /// 整个 skills 目录直接联接到中央库
    WholeDir,
}

impl Default for SkillLinkGranularity {
    fn default() -> Self {
        Self::PerSkill
    }
}

/// AI Agent / 大模型工具定义（支持内置 + 用户自定义）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentProfile {
    pub id: String,
    pub name: String,
    pub category: String, // "cli" | "ide" | "desktop" | "llm" | "custom"
    pub badge: String,    // 简短徽标文字，如 "CC" / "CDX" / "AGY"
    pub color: String,    // 主题标识色
    pub description: String,
    pub builtin: bool,
    pub enabled: bool,
    /// 探测本机是否安装的特征路径（支持 ~ / %APPDATA% / %LOCALAPPDATA%）
    pub detect_paths: Vec<String>,
    /// 关联的 CLI 可执行名（如 "claude", "codex", "agy"）
    pub cli_binary: Option<String>,
    /// MCP 配置文件路径
    pub mcp_config_path: Option<String>,
    pub mcp_format: McpConfigFormat,
    /// Skills 目录路径
    pub skills_dir: Option<String>,
    #[serde(default)]
    pub skill_granularity: SkillLinkGranularity,
    /// 全局指令/规则文件路径（CLAUDE.md / AGENTS.md / GEMINI.md 等）
    pub rules_file: Option<String>,
    /// 供应商/环境配置文件路径（可选，如 ~/.claude/settings.json）
    pub env_config_path: Option<String>,
    /// 分配给该工具的 MCP ID 列表
    #[serde(default)]
    pub assigned_mcps: Vec<String>,
    /// 分配给该工具的 Skill ID（目录名）列表
    #[serde(default)]
    pub assigned_skills: Vec<String>,
    /// 绑定的全局规则 ID
    pub assigned_rule_id: Option<String>,
    /// 绑定的模型供应商档案 ID
    pub assigned_provider_id: Option<String>,
    /// 是否自动同步 MCP / Skills
    #[serde(default = "default_true")]
    pub sync_mcp: bool,
    #[serde(default = "default_true")]
    pub sync_skills: bool,
}

fn default_true() -> bool {
    true
}

/// Agent 运行时探测状态（返回给前端展示）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRuntimeStatus {
    pub profile: AgentProfile,
    pub installed: bool,
    pub cli_resolved_path: Option<String>,
    pub mcp_config_resolved: Option<String>,
    pub mcp_config_exists: bool,
    pub current_mcp_count: usize,
    pub current_mcp_names: Vec<String>,
    pub skills_dir_resolved: Option<String>,
    pub skills_dir_exists: bool,
    pub linked_skills_count: usize,
    pub local_only_skills_count: usize,
    pub broken_links_count: usize,
    pub rules_file_resolved: Option<String>,
    pub rules_link_state: String, // "linked" | "hardlink" | "local" | "missing" | "none"
}

/// MCP 传输类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum McpTransport {
    Stdio,
    Sse,
    Http,
}

impl Default for McpTransport {
    fn default() -> Self {
        Self::Stdio
    }
}

/// 中央托管的 MCP 服务定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpEntry {
    pub id: String, // 配置键名（如 "easybow", "codegraph", "filesystem"）
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub transport: McpTransport,
    /// stdio 模式字段
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    pub cwd: Option<String>,
    /// sse / http 模式字段
    pub url: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    /// 可选启动超时（秒）
    pub timeout_sec: Option<u64>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// 来源标记（如 "imported:claude-code", "template", "manual"）
    #[serde(default)]
    pub source: String,
}

/// MCP 实时连通性探测结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpProbeResult {
    pub id: String,
    pub ok: bool,
    pub latency_ms: u64,
    pub server_name: Option<String>,
    pub server_version: Option<String>,
    pub tools: Vec<McpToolBrief>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolBrief {
    pub name: String,
    pub description: String,
}

/// 单个目标工具上的链接状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinkTargetState {
    pub agent_id: String,
    pub agent_name: String,
    pub target_path: String,
    /// "junction" | "symlink" | "hardlink" | "local_copy" | "broken" | "conflict" | "missing"
    pub state: String,
    pub points_to: Option<String>,
    pub matches_hub: bool,
}

/// 中央或本机发现的 Skill 信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillInfo {
    pub id: String, // 目录名（唯一标识）
    pub name: String,
    pub description: String,
    pub version: Option<String>,
    pub hub_path: String,
    pub in_hub: bool,
    pub has_skill_md: bool,
    pub file_count: usize,
    pub size_bytes: u64,
    pub modified_at: String,
    /// 在各个已配置工具中的链接/副本分布
    pub deployments: Vec<LinkTargetState>,
    /// 在哪些工具里存在独立物理副本（未走软连接，可一键纳管去重）
    pub duplicate_copies: Vec<String>,
}

/// CLI 工具登记项
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CliToolEntry {
    pub id: String,
    pub name: String,
    pub command: String,          // 暴露的命令名（生成 shim 时的文件名，如 "mytool"）
    pub target_path: String,      // 真实可执行文件或脚本路径
    pub interpreter: Option<String>, // 可选解释器（如 "node" / "python" / None）
    #[serde(default)]
    pub default_args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    pub description: String,
    pub usage_hint: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_true")]
    pub expose_shim: bool,
    #[serde(default)]
    pub builtin_detected: bool,
}

/// 运行时探测到的本机 CLI
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredCli {
    pub name: String,
    pub category: String, // "agent" | "runtime" | "mcp_runner" | "tool"
    pub resolved_path: Option<String>,
    pub version: Option<String>,
    pub installed: bool,
    pub in_hub_shim: bool,
    pub description: String,
}

/// 全局提示词 / 规则档案
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuleProfile {
    pub id: String,
    pub name: String,
    pub description: String,
    pub filename: String, // 存于 ~/.easy-agenthub/rules/<filename>
    pub updated_at: String,
}

/// 模型供应商与全局环境变量档案
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderProfile {
    pub id: String,
    pub name: String,
    pub kind: String, // "openai" | "anthropic" | "gemini" | "minimax" | "mimo" | "deepseek" | "ollama" | "custom"
    pub base_url: String,
    pub api_key: String,
    pub default_model: String,
    #[serde(default)]
    pub extra_env: BTreeMap<String, String>,
    pub notes: String,
}

/// 场景能力套件（Preset）：打包一组 MCP + Skills + 全局规则，解决上下文 Token 膨胀问题
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityPreset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color: String,
    #[serde(default)]
    pub mcp_ids: Vec<String>,
    #[serde(default)]
    pub skill_ids: Vec<String>,
    pub rule_id: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub updated_at: String,
}

/// 项目级能力挂载（不污染全局配置，按代码仓库按需软连 Skills + 写入项目 .mcp.json）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMount {
    pub id: String,
    pub name: String,
    pub project_dir: String,
    #[serde(default)]
    pub mcp_ids: Vec<String>,
    #[serde(default)]
    pub skill_ids: Vec<String>,
    #[serde(default = "default_project_skill_targets")]
    pub skill_targets: Vec<String>,
    #[serde(default = "default_true")]
    pub write_mcp_json: bool,
    pub preset_id: Option<String>,
    pub last_mounted_at: Option<String>,
}

fn default_project_skill_targets() -> Vec<String> {
    vec![
        ".claude/skills".into(),
        ".codex/skills".into(),
        ".gemini/skills".into(),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMountStatus {
    pub mount: ProjectMount,
    pub dir_exists: bool,
    pub mcp_json_exists: bool,
    pub linked_skills_count: usize,
    pub broken_links_count: usize,
}

/// 中央仓库脱敏 Git 云同步状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitSyncStatus {
    pub git_available: bool,
    pub is_repo: bool,
    pub remote_url: Option<String>,
    pub branch: Option<String>,
    pub dirty_files: usize,
    pub last_commit: Option<String>,
    pub sanitized_manifest_exists: bool,
}

/// 中央仓库持久化模型（~/.easy-agenthub/hub.json）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HubState {
    pub schema_version: u32,
    pub agents: Vec<AgentProfile>,
    pub mcps: Vec<McpEntry>,
    pub cli_tools: Vec<CliToolEntry>,
    pub rules: Vec<RuleProfile>,
    pub providers: Vec<ProviderProfile>,
    #[serde(default)]
    pub presets: Vec<CapabilityPreset>,
    #[serde(default)]
    pub project_mounts: Vec<ProjectMount>,
    pub active_provider_id: Option<String>,
    pub last_sync_at: Option<String>,
}

impl Default for HubState {
    fn default() -> Self {
        Self {
            schema_version: 2,
            agents: Vec::new(),
            mcps: Vec::new(),
            cli_tools: Vec::new(),
            rules: Vec::new(),
            providers: Vec::new(),
            presets: Vec::new(),
            project_mounts: Vec::new(),
            active_provider_id: None,
            last_sync_at: None,
        }
    }
}

/// 同步结果摘要
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SyncActionLog {
    pub target: String,
    pub kind: String, // "mcp" | "skill" | "rule" | "shim" | "provider"
    pub status: String, // "ok" | "skipped" | "error"
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SyncSummary {
    pub total_ok: usize,
    pub total_skipped: usize,
    pub total_errors: usize,
    pub backup_id: Option<String>,
    pub logs: Vec<SyncActionLog>,
}

/// 配置预览 Diff（写入前展示）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigDiffPreview {
    pub agent_id: String,
    pub target_path: String,
    pub format: String,
    pub before: String,
    pub after: String,
    pub changed: bool,
}

/// 一键发现报告（扫描本机已有配置）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DiscoveryReport {
    pub installed_agents: usize,
    pub discovered_mcps: Vec<DiscoveredMcpItem>,
    pub discovered_skills: Vec<DiscoveredSkillItem>,
    pub duplicate_skill_count: usize,
    pub discovered_rules: Vec<DiscoveredRuleItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredMcpItem {
    pub id: String,
    pub from_agent_id: String,
    pub from_agent_name: String,
    pub already_in_hub: bool,
    pub entry: McpEntry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredSkillItem {
    pub id: String,
    pub name: String,
    pub description: String,
    pub from_agents: Vec<String>,
    pub source_path: String,
    pub already_in_hub: bool,
    pub is_duplicate: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredRuleItem {
    pub agent_id: String,
    pub agent_name: String,
    pub path: String,
    pub size_bytes: u64,
}

/// 备份快照条目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupRecord {
    pub id: String,
    pub created_at: String,
    pub label: String,
    pub original_path: String,
    pub backup_path: String,
    pub size_bytes: u64,
}

/// 医生体检报告
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorIssue {
    pub severity: String, // "error" | "warn" | "info"
    pub category: String, // "broken_link" | "duplicate_skill" | "missing_bin" | "config_syntax" | "path_env"
    pub title: String,
    pub detail: String,
    pub target_path: Option<String>,
    pub fix_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardSnapshot {
    pub hub_root: String,
    pub bin_dir: String,
    pub bin_in_user_path: bool,
    pub installed_agents_count: usize,
    pub total_agents_count: usize,
    pub mcp_count: usize,
    pub skill_hub_count: usize,
    pub duplicate_skill_count: usize,
    #[serde(default)]
    pub true_duplicate_skill_count: usize,
    pub active_links_count: usize,
    pub broken_links_count: usize,
    pub cli_count: usize,
    pub rules_count: usize,
    pub providers_count: usize,
    pub presets_count: usize,
    pub project_mounts_count: usize,
    pub backup_count: usize,
    pub last_sync_at: Option<String>,
}
