export type LinkMode = "auto" | "symlink" | "copy";
export type McpConfigFormat =
  | "json_mcp_servers"
  | "json_servers"
  | "json_mcp"
  | "toml_mcp_servers";
export type SkillLinkGranularity = "per_skill" | "whole_dir";
export type McpTransport = "stdio" | "sse" | "http";

export interface CloudSyncConfig {
  server_url: string;
  resolved_url: string | null;
  token: string;
  namespace: string;
  device_name: string;
  auto_link_after_pull: boolean;
  last_cloud_sync_at: string | null;
}

export interface AppSettings {
  theme: "dark" | "light" | string;
  link_mode: LinkMode;
  auto_backup: boolean;
  hub_root_override: string | null;
  update_channel: string;
  update_auto_check: boolean;
  minimize_to_tray: boolean;
  instant_sync: boolean;
  cloud_sync: CloudSyncConfig;
}

export interface AgentProfile {
  id: string;
  name: string;
  category: string;
  badge: string;
  color: string;
  description: string;
  builtin: boolean;
  enabled: boolean;
  detect_paths: string[];
  cli_binary: string | null;
  mcp_config_path: string | null;
  mcp_format: McpConfigFormat;
  skills_dir: string | null;
  skill_granularity: SkillLinkGranularity;
  rules_file: string | null;
  env_config_path: string | null;
  assigned_mcps: string[];
  assigned_skills: string[];
  assigned_rule_id: string | null;
  assigned_provider_id: string | null;
  sync_mcp: boolean;
  sync_skills: boolean;
}

export interface AgentRuntimeStatus {
  profile: AgentProfile;
  installed: boolean;
  cli_resolved_path: string | null;
  mcp_config_resolved: string | null;
  mcp_config_exists: boolean;
  current_mcp_count: number;
  current_mcp_names: string[];
  skills_dir_resolved: string | null;
  skills_dir_exists: boolean;
  linked_skills_count: number;
  local_only_skills_count: number;
  broken_links_count: number;
  rules_file_resolved: string | null;
  rules_link_state: string;
}

export interface McpEntry {
  id: string;
  name: string;
  description: string;
  transport: McpTransport;
  command: string | null;
  args: string[];
  env: Record<string, string>;
  cwd: string | null;
  url: string | null;
  headers: Record<string, string>;
  timeout_sec: number | null;
  tags: string[];
  enabled: boolean;
  source: string;
}

export interface McpToolBrief {
  name: string;
  description: string;
}

export interface McpProbeResult {
  id: string;
  ok: boolean;
  latency_ms: number;
  server_name: string | null;
  server_version: string | null;
  tools: McpToolBrief[];
  message: string;
}

export interface LinkTargetState {
  agent_id: string;
  agent_name: string;
  target_path: string;
  state: "junction" | "symlink" | "hardlink" | "local_copy" | "broken" | "conflict" | "missing" | string;
  points_to: string | null;
  matches_hub: boolean;
}

export interface SkillInfo {
  id: string;
  name: string;
  description: string;
  version: string | null;
  hub_path: string;
  in_hub: boolean;
  has_skill_md: boolean;
  file_count: number;
  size_bytes: number;
  modified_at: string;
  deployments: LinkTargetState[];
  duplicate_copies: string[];
}

export interface CliToolEntry {
  id: string;
  name: string;
  command: string;
  target_path: string;
  interpreter: string | null;
  default_args: string[];
  env: Record<string, string>;
  description: string;
  usage_hint: string;
  tags: string[];
  expose_shim: boolean;
  builtin_detected: boolean;
}

export interface DiscoveredCli {
  name: string;
  category: string;
  resolved_path: string | null;
  version: string | null;
  installed: boolean;
  in_hub_shim: boolean;
  description: string;
}

export interface RuleProfile {
  id: string;
  name: string;
  description: string;
  filename: string;
  updated_at: string;
}

export interface ProviderProfile {
  id: string;
  name: string;
  kind: string;
  base_url: string;
  api_key: string;
  default_model: string;
  extra_env: Record<string, string>;
  notes: string;
}

export interface CapabilityPreset {
  id: string;
  name: string;
  description: string;
  color: string;
  mcp_ids: string[];
  skill_ids: string[];
  rule_id: string | null;
  tags: string[];
  updated_at: string;
}

export interface ProjectMount {
  id: string;
  name: string;
  project_dir: string;
  mcp_ids: string[];
  skill_ids: string[];
  skill_targets: string[];
  write_mcp_json: boolean;
  preset_id: string | null;
  last_mounted_at: string | null;
}

export interface ProjectMountStatus {
  mount: ProjectMount;
  dir_exists: boolean;
  mcp_json_exists: boolean;
  linked_skills_count: number;
  broken_links_count: number;
}

export interface GitSyncStatus {
  git_available: boolean;
  is_repo: boolean;
  remote_url: string | null;
  branch: string | null;
  dirty_files: number;
  last_commit: string | null;
  sanitized_manifest_exists: boolean;
}

export interface CloudConnectionInfo {
  ok: boolean;
  auth_ok: boolean;
  resolved_url: string;
  server_version: string;
  latency_ms: number;
  storage_bytes: number;
  quota_bytes: number;
  namespaces: string[];
  message: string;
}

export interface CloudSkillMeta {
  id: string;
  name: string;
  description: string;
  version: string | null;
  content_sha256: string;
  file_count: number;
  total_size: number;
  updated_at: string;
  device_name: string;
}

export interface CloudRuleMeta {
  filename: string;
  sha256: string;
  size: number;
  updated_at: string;
  device_name: string;
}

export interface CloudConfigMeta {
  exists: boolean;
  sha256: string;
  size: number;
  updated_at: string;
  device_name: string;
  mcp_count: number;
  preset_count: number;
  cli_count: number;
  agent_count: number;
  rule_count: number;
}

export interface CloudSkillDiffItem {
  id: string;
  name: string;
  description: string;
  status:
    | "synced"
    | "local_only"
    | "cloud_only"
    | "local_newer"
    | "cloud_newer"
    | "modified"
    | string;
  has_local: boolean;
  in_hub: boolean;
  local_sha256: string | null;
  local_file_count: number;
  local_size_bytes: number;
  local_modified_at: string | null;
  local_agents: string[];
  has_cloud: boolean;
  cloud_sha256: string | null;
  cloud_file_count: number;
  cloud_size_bytes: number;
  cloud_updated_at: string | null;
  cloud_device_name: string | null;
}

export interface CloudOverview {
  resolved_url: string;
  namespace: string;
  server_time: string;
  storage_bytes: number;
  quota_bytes: number;
  skills: CloudSkillDiffItem[];
  cloud_config: CloudConfigMeta;
  cloud_rules: CloudRuleMeta[];
  local_mcp_count: number;
  local_preset_count: number;
  local_cli_count: number;
  local_rule_count: number;
  synced_count: number;
  local_only_count: number;
  cloud_only_count: number;
  diff_count: number;
}

export interface CloudItemActionLog {
  id: string;
  action: "push" | "pull" | "delete" | "config" | string;
  status: "ok" | "skipped" | "error" | string;
  detail: string;
}

export interface CloudBatchResult {
  total_ok: number;
  total_skipped: number;
  total_errors: number;
  logs: CloudItemActionLog[];
}

export interface HubState {
  schema_version: number;
  agents: AgentProfile[];
  mcps: McpEntry[];
  cli_tools: CliToolEntry[];
  rules: RuleProfile[];
  providers: ProviderProfile[];
  presets: CapabilityPreset[];
  project_mounts: ProjectMount[];
  active_provider_id: string | null;
  last_sync_at: string | null;
}

export interface SyncActionLog {
  target: string;
  kind: string;
  status: "ok" | "skipped" | "error" | string;
  detail: string;
}

export interface SyncSummary {
  total_ok: number;
  total_skipped: number;
  total_errors: number;
  backup_id: string | null;
  logs: SyncActionLog[];
}

export interface ConfigDiffPreview {
  agent_id: string;
  target_path: string;
  format: string;
  before: string;
  after: string;
  changed: boolean;
}

export interface DiscoveredMcpItem {
  id: string;
  from_agent_id: string;
  from_agent_name: string;
  already_in_hub: boolean;
  entry: McpEntry;
}

export interface DiscoveredSkillItem {
  id: string;
  name: string;
  description: string;
  from_agents: string[];
  source_path: string;
  already_in_hub: boolean;
  is_duplicate: boolean;
}

export interface DiscoveredRuleItem {
  agent_id: string;
  agent_name: string;
  path: string;
  size_bytes: number;
}

export interface DiscoveryReport {
  installed_agents: number;
  discovered_mcps: DiscoveredMcpItem[];
  discovered_skills: DiscoveredSkillItem[];
  duplicate_skill_count: number;
  discovered_rules: DiscoveredRuleItem[];
}

export interface BackupRecord {
  id: string;
  created_at: string;
  label: string;
  original_path: string;
  backup_path: string;
  size_bytes: number;
}

export interface DoctorIssue {
  severity: "error" | "warn" | "info" | string;
  category: string;
  title: string;
  detail: string;
  target_path: string | null;
  fix_hint: string;
}

export interface DashboardSnapshot {
  hub_root: string;
  bin_dir: string;
  bin_in_user_path: boolean;
  installed_agents_count: number;
  total_agents_count: number;
  mcp_count: number;
  skill_hub_count: number;
  duplicate_skill_count: number;
  true_duplicate_skill_count: number;
  active_links_count: number;
  broken_links_count: number;
  cli_count: number;
  rules_count: number;
  providers_count: number;
  presets_count: number;
  project_mounts_count: number;
  backup_count: number;
  last_sync_at: string | null;
}

export interface BootstrapPayload {
  settings: AppSettings;
  state: HubState;
  dashboard: DashboardSnapshot;
  agents_runtime: AgentRuntimeStatus[];
  skills: SkillInfo[];
  project_mounts_runtime: ProjectMountStatus[];
  mcp_templates: McpEntry[];
}

export interface UpdaterInfo {
  app_id: string;
  platform: string;
  current_version: string;
  channel: string;
  auto_check: boolean;
  cohort: number;
  base_url: string;
  install_dir: string;
  exe_name: string;
  staged_version: string | null;
}

export interface UpdateCheckResult {
  app: string;
  platform: string;
  channel: string;
  current_version: string;
  latest_version: string;
  sequence: number;
  rollout_percent: number;
  bucket: number;
  eligible: boolean;
  has_update: boolean;
  notes: string;
  published_at: string;
  total_size: number;
  files_count: number;
  installer_url: string | null;
  channel_empty: boolean;
}

export interface UpdaterProgress {
  phase: string;
  done: number;
  total: number;
  downloaded_bytes: number;
  reused_bytes: number;
  total_bytes: number;
  message: string;
}

export interface UpdateStageSummary {
  version: string;
  channel: string;
  downloaded_bytes: number;
  reused_bytes: number;
  total_bytes: number;
  files_count: number;
  stage_dir: string;
}
