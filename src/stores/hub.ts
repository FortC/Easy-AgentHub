import { defineStore } from "pinia";
import { ref } from "vue";
import { api } from "../ipc/api";
import type {
  AgentRuntimeStatus,
  AppSettings,
  DashboardSnapshot,
  HubState,
  McpEntry,
  SkillInfo,
  SyncSummary,
  UpdateCheckResult,
} from "../types";

export type NavTab =
  | "dashboard"
  | "agents"
  | "mcps"
  | "skills"
  | "clis"
  | "global"
  | "doctor"
  | "settings";

export interface ToastItem {
  id: number;
  message: string;
  type: "info" | "success" | "warn" | "error";
}

export const useHubStore = defineStore("hub", () => {
  const activeTab = ref<NavTab>("dashboard");
  const selectedAgentId = ref<string | null>(null);
  const loading = ref(false);
  const syncing = ref(false);

  const settings = ref<AppSettings>({
    theme: "dark",
    link_mode: "auto",
    auto_backup: true,
    hub_root_override: null,
    update_channel: "stable",
    update_auto_check: true,
    minimize_to_tray: false,
  });

  const state = ref<HubState>({
    schema_version: 1,
    agents: [],
    mcps: [],
    cli_tools: [],
    rules: [],
    providers: [],
    active_provider_id: null,
    last_sync_at: null,
  });

  const dashboard = ref<DashboardSnapshot>({
    hub_root: "",
    bin_dir: "",
    bin_in_user_path: false,
    installed_agents_count: 0,
    total_agents_count: 0,
    mcp_count: 0,
    skill_hub_count: 0,
    duplicate_skill_count: 0,
    active_links_count: 0,
    broken_links_count: 0,
    cli_count: 0,
    rules_count: 0,
    providers_count: 0,
    backup_count: 0,
    last_sync_at: null,
  });

  const agentsRuntime = ref<AgentRuntimeStatus[]>([]);
  const skills = ref<SkillInfo[]>([]);
  const mcpTemplates = ref<McpEntry[]>([]);
  const latestUpdate = ref<UpdateCheckResult | null>(null);
  const lastSyncSummary = ref<SyncSummary | null>(null);

  const toasts = ref<ToastItem[]>([]);
  let toastSeq = 1;

  function notify(
    message: string,
    type: "info" | "success" | "warn" | "error" = "info",
  ) {
    const id = toastSeq++;
    toasts.value.push({ id, message, type });
    setTimeout(() => {
      toasts.value = toasts.value.filter((t) => t.id !== id);
    }, 3800);
  }

  function applyTheme(theme: string) {
    document.documentElement.setAttribute(
      "data-theme",
      theme === "light" ? "light" : "dark",
    );
  }

  async function refresh() {
    loading.value = true;
    try {
      const data = await api.bootstrap();
      settings.value = data.settings;
      state.value = data.state;
      dashboard.value = data.dashboard;
      agentsRuntime.value = data.agents_runtime;
      skills.value = data.skills;
      mcpTemplates.value = data.mcp_templates;
      applyTheme(data.settings.theme);

      if (!selectedAgentId.value && data.agents_runtime.length > 0) {
        const firstInstalled = data.agents_runtime.find((a) => a.installed);
        selectedAgentId.value = (firstInstalled ?? data.agents_runtime[0]).profile.id;
      }
    } catch (e) {
      notify(`加载数据失败：${String(e)}`, "error");
    } finally {
      loading.value = false;
    }
  }

  async function toggleTheme() {
    const next = settings.value.theme === "dark" ? "light" : "dark";
    settings.value = { ...settings.value, theme: next };
    applyTheme(next);
    try {
      await api.saveSettings(settings.value);
    } catch {
      /* 忽略 */
    }
  }

  async function saveSettings(next: AppSettings) {
    settings.value = await api.saveSettings(next);
    applyTheme(settings.value.theme);
    notify("设置已保存", "success");
    await refresh();
  }

  async function syncAll() {
    if (syncing.value) return;
    syncing.value = true;
    try {
      const res = await api.hubSyncAll();
      lastSyncSummary.value = res;
      if (res.total_errors > 0) {
        notify(
          `同步完成：成功 ${res.total_ok} 项，失败 ${res.total_errors} 项`,
          "warn",
        );
      } else if (res.total_ok === 0) {
        notify("所有已配置的工具均已是最新状态", "info");
      } else {
        notify(`已同步 ${res.total_ok} 项配置与软连接`, "success");
      }
      await refresh();
    } catch (e) {
      notify(`全量同步失败：${String(e)}`, "error");
    } finally {
      syncing.value = false;
    }
  }

  function jumpToAgent(agentId: string) {
    selectedAgentId.value = agentId;
    activeTab.value = "agents";
  }

  async function silentUpdateCheck() {
    if (!settings.value.update_auto_check) return;
    try {
      const res = await api.updaterCheck(settings.value.update_channel);
      latestUpdate.value = res;
    } catch {
      /* 启动静默检查失败不打扰用户 */
    }
  }

  return {
    activeTab,
    selectedAgentId,
    loading,
    syncing,
    settings,
    state,
    dashboard,
    agentsRuntime,
    skills,
    mcpTemplates,
    latestUpdate,
    lastSyncSummary,
    toasts,
    notify,
    refresh,
    toggleTheme,
    saveSettings,
    syncAll,
    jumpToAgent,
    silentUpdateCheck,
  };
});
