import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AgentProfile,
  AppSettings,
  BackupRecord,
  BootstrapPayload,
  CapabilityPreset,
  CliToolEntry,
  CloudBatchResult,
  CloudConnectionInfo,
  CloudOverview,
  CloudSyncConfig,
  ConfigDiffPreview,
  DiscoveredCli,
  DiscoveryReport,
  DoctorIssue,
  GitSyncStatus,
  McpEntry,
  McpProbeResult,
  ProjectMount,
  ProviderProfile,
  RuleProfile,
  SyncActionLog,
  SyncSummary,
  UpdateCheckResult,
  UpdaterInfo,
  UpdaterProgress,
  UpdateStageSummary,
} from "../types";

export const api = {
  bootstrap: () => invoke<BootstrapPayload>("app_bootstrap"),
  saveSettings: (settings: AppSettings) =>
    invoke<AppSettings>("settings_save", { settings }),

  // 生态发现与一键导入
  discoveryScan: () => invoke<DiscoveryReport>("discovery_scan"),
  discoveryImportMcps: (entries: McpEntry[], bindSourceAgents = true) =>
    invoke<number>("discovery_import_mcps", {
      entries,
      bindSourceAgents,
    }),

  // Agent 适配管理
  agentUpsert: (profile: AgentProfile) =>
    invoke<AgentProfile>("agent_upsert", { profile }),
  agentDelete: (agentId: string) =>
    invoke<void>("agent_delete", { agentId }),
  agentPreviewMcp: (agentId: string) =>
    invoke<ConfigDiffPreview>("agent_preview_mcp", { agentId }),
  agentSyncOne: (agentId: string) =>
    invoke<SyncSummary>("agent_sync_one", { agentId }),
  agentReadRawConfig: (path: string) =>
    invoke<string>("agent_read_raw_config", { path }),
  agentCloneFrom: (
    sourceAgentId: string,
    targetAgentId: string,
    cloneMcps: boolean,
    cloneSkills: boolean,
    cloneRule: boolean,
    syncNow: boolean,
  ) =>
    invoke<SyncSummary>("agent_clone_from", {
      sourceAgentId,
      targetAgentId,
      cloneMcps,
      cloneSkills,
      cloneRule,
      syncNow,
    }),
  agentImportUnmanagedMcps: (agentId: string) =>
    invoke<number>("agent_import_unmanaged_mcps", { agentId }),
  hubSyncAll: () => invoke<SyncSummary>("hub_sync_all"),

  // MCP 仓库
  mcpUpsert: (entry: McpEntry, assignToAgents?: string[]) =>
    invoke<McpEntry>("mcp_upsert", {
      entry,
      assignToAgents: assignToAgents ?? null,
    }),
  mcpDelete: (mcpId: string) => invoke<void>("mcp_delete", { mcpId }),
  mcpParseSnippet: (snippet: string) =>
    invoke<McpEntry[]>("mcp_parse_snippet", { snippet }),
  mcpProbe: (entry: McpEntry) =>
    invoke<McpProbeResult>("mcp_probe", { entry }),
  mcpAssignMatrix: (mcpId: string, agentIds: string[], syncNow: boolean) =>
    invoke<SyncSummary>("mcp_assign_matrix", { mcpId, agentIds, syncNow }),

  // Skills 软连接与去重
  skillAdopt: (skillId: string, preferredAgentId?: string) =>
    invoke<SyncActionLog[]>("skill_adopt", {
      skillId,
      preferredAgentId: preferredAgentId ?? null,
    }),
  skillAdoptAllDuplicates: (onlyCrossTool = false) =>
    invoke<SyncActionLog[]>("skill_adopt_all_duplicates", {
      onlyCrossTool,
    }),
  skillAdoptBatch: (skillIds: string[]) =>
    invoke<SyncActionLog[]>("skill_adopt_batch", { skillIds }),
  skillAssignMatrix: (skillId: string, agentIds: string[], syncNow: boolean) =>
    invoke<SyncSummary>("skill_assign_matrix", { skillId, agentIds, syncNow }),
  skillImportFolder: (sourceDir: string, customId?: string) =>
    invoke<string>("skill_import_folder", {
      sourceDir,
      customId: customId ?? null,
    }),
  skillCreate: (skillId: string, description: string) =>
    invoke<string>("skill_create", { skillId, description }),
  skillReadDoc: (skillId: string) =>
    invoke<{ content: string; files: string[] }>("skill_read_doc", { skillId }),
  skillSaveDoc: (skillId: string, content: string) =>
    invoke<void>("skill_save_doc", { skillId, content }),
  skillDeleteFromHub: (skillId: string) =>
    invoke<void>("skill_delete_from_hub", { skillId }),

  // CLI 工具中心
  cliDiscover: (probeVersions = false) =>
    invoke<DiscoveredCli[]>("cli_discover", { probeVersions }),
  cliUpsert: (entry: CliToolEntry) =>
    invoke<SyncActionLog[]>("cli_upsert", { entry }),
  cliDelete: (cliId: string) => invoke<void>("cli_delete", { cliId }),
  cliRegisterPath: () => invoke<string>("cli_register_path"),
  cliExportSkill: () => invoke<string>("cli_export_skill"),

  // 全局规则 / 供应商 / 备份
  ruleRead: (filename: string) => invoke<string>("rule_read", { filename }),
  ruleSave: (profile: RuleProfile, content: string) =>
    invoke<RuleProfile>("rule_save", { profile, content }),
  ruleDelete: (ruleId: string) => invoke<void>("rule_delete", { ruleId }),
  ruleApplyToAgents: (ruleId: string, agentIds: string[]) =>
    invoke<SyncSummary>("rule_apply_to_agents", { ruleId, agentIds }),

  providerUpsert: (profile: ProviderProfile) =>
    invoke<ProviderProfile>("provider_upsert", { profile }),
  providerDelete: (providerId: string) =>
    invoke<void>("provider_delete", { providerId }),
  providerApply: (providerId: string, agentIds: string[]) =>
    invoke<SyncSummary>("provider_apply", { providerId, agentIds }),

  backupList: () => invoke<BackupRecord[]>("backup_list"),
  backupRestore: (backupId: string) =>
    invoke<string>("backup_restore", { backupId }),

  // 体检 Doctor & 系统
  doctorAudit: () => invoke<DoctorIssue[]>("doctor_audit"),
  doctorCleanBrokenLinks: () => invoke<number>("doctor_clean_broken_links"),
  openPath: (path: string) => invoke<void>("os_open_path", { path }),
  openUrl: (url: string) => invoke<void>("os_open_url", { url }),

  // DownloadCenter 灰度增量更新
  updaterInfo: () => invoke<UpdaterInfo>("updater_info"),
  updaterCheck: (channel?: string) =>
    invoke<UpdateCheckResult>("updater_check", { channel: channel ?? null }),
  updaterDownload: (channel?: string) =>
    invoke<UpdateStageSummary>("updater_download", { channel: channel ?? null }),
  updaterApplyAndRestart: () => invoke<void>("updater_apply_and_restart"),
  onUpdaterProgress: (cb: (p: UpdaterProgress) => void): Promise<UnlistenFn> =>
    listen<UpdaterProgress>("updater-progress", (ev) => cb(ev.payload)),

  // 场景能力套件 (Presets)
  presetUpsert: (preset: CapabilityPreset) =>
    invoke<CapabilityPreset>("preset_upsert", { preset }),
  presetDelete: (presetId: string) =>
    invoke<void>("preset_delete", { presetId }),
  presetSnapshotAgent: (
    agentId: string,
    presetId: string,
    name: string,
    description: string,
  ) =>
    invoke<CapabilityPreset>("preset_snapshot_agent", {
      agentId,
      presetId,
      name,
      description,
    }),
  presetApply: (
    presetId: string,
    agentIds: string[],
    replaceMode: boolean,
    syncNow: boolean,
  ) =>
    invoke<SyncSummary>("preset_apply", {
      presetId,
      agentIds,
      replaceMode,
      syncNow,
    }),

  // 项目级能力挂载 (Project Mounts)
  projectMountUpsert: (mount: ProjectMount) =>
    invoke<ProjectMount>("project_mount_upsert", { mount }),
  projectMountDelete: (mountId: string, cleanLinks: boolean) =>
    invoke<number>("project_mount_delete", { mountId, cleanLinks }),
  projectMountSync: (mountId: string) =>
    invoke<SyncSummary>("project_mount_sync", { mountId }),
  projectMountUnmount: (mountId: string) =>
    invoke<number>("project_mount_unmount", { mountId }),

  // 脱敏导入导出 & Git 云同步
  cloudExportSanitized: () => invoke<string>("cloud_export_sanitized"),
  cloudImportBundle: (rawJson: string) =>
    invoke<string>("cloud_import_bundle", { rawJson }),
  cloudGitStatus: () => invoke<GitSyncStatus>("cloud_git_status"),
  cloudGitInit: (remoteUrl?: string) =>
    invoke<string>("cloud_git_init", { remoteUrl: remoteUrl ?? null }),
  cloudGitPush: (commitMsg?: string) =>
    invoke<string>("cloud_git_push", { commitMsg: commitMsg ?? null }),
  cloudGitPull: () => invoke<string>("cloud_git_pull"),

  // 自建云端多机同步服务器
  cloudServerSaveConfig: (config: CloudSyncConfig) =>
    invoke<CloudSyncConfig>("cloud_server_save_config", { config }),
  cloudServerTest: (config?: CloudSyncConfig) =>
    invoke<CloudConnectionInfo>("cloud_server_test", {
      config: config ?? null,
    }),
  cloudServerOverview: (config?: CloudSyncConfig) =>
    invoke<CloudOverview>("cloud_server_overview", {
      config: config ?? null,
    }),
  cloudServerPushSkills: (skillIds: string[]) =>
    invoke<CloudBatchResult>("cloud_server_push_skills", { skillIds }),
  cloudServerPullSkills: (skillIds: string[], autoLinkAgents?: string[]) =>
    invoke<CloudBatchResult>("cloud_server_pull_skills", {
      skillIds,
      autoLinkAgents: autoLinkAgents ?? null,
    }),
  cloudServerDeleteSkills: (skillIds: string[]) =>
    invoke<CloudBatchResult>("cloud_server_delete_skills", { skillIds }),
  cloudServerPushConfig: () => invoke<string>("cloud_server_push_config"),
  cloudServerPullConfig: (syncAfter: boolean) =>
    invoke<string>("cloud_server_pull_config", { syncAfter }),
};

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  let idx = 0;
  let val = bytes;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx++;
  }
  return `${val >= 100 || idx === 0 ? val.toFixed(0) : val.toFixed(1)} ${units[idx]}`;
}
