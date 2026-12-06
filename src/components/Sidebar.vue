<template>
  <aside class="sidebar">
    <nav class="nav-list">
      <div class="nav-section-label">核心控制台</div>
      <button
        v-for="item in mainItems"
        :key="item.id"
        class="nav-item"
        :class="{ active: hub.activeTab === item.id }"
        @click="hub.activeTab = item.id"
      >
        <Icon :name="item.icon" :size="15" />
        <span class="nav-text">{{ item.label }}</span>
        <span v-if="item.badge" class="nav-badge" :class="item.badgeClass">
          {{ item.badge }}
        </span>
      </button>

      <div class="nav-section-label">系统与治理</div>
      <button
        v-for="item in sysItems"
        :key="item.id"
        class="nav-item"
        :class="{ active: hub.activeTab === item.id }"
        @click="hub.activeTab = item.id"
      >
        <Icon :name="item.icon" :size="15" />
        <span class="nav-text">{{ item.label }}</span>
        <span v-if="item.badge" class="nav-badge" :class="item.badgeClass">
          {{ item.badge }}
        </span>
      </button>
    </nav>

    <div class="sb-footer">
      <button
        class="sb-vault-btn"
        title="点击打开中央仓库目录"
        @click="openHubDir"
      >
        <Icon name="folder" :size="13" />
        <span class="mono truncate">~/.easy-agenthub</span>
      </button>
      <div class="sb-meta">
        <span>已连 {{ hub.dashboard.active_links_count }} 条软连接</span>
        <span v-if="hub.latestUpdate?.has_update" class="upd-dot" title="发现新版本">
          新版本 v{{ hub.latestUpdate.latest_version }}
        </span>
      </div>
    </div>
  </aside>
</template>

<script setup lang="ts">
import { computed } from "vue";
import Icon from "./Icon.vue";
import { api } from "../ipc/api";
import { useHubStore, type NavTab } from "../stores/hub";

const hub = useHubStore();

interface NavItem {
  id: NavTab;
  label: string;
  icon: string;
  badge?: string;
  badgeClass?: string;
}

const mainItems = computed<NavItem[]>(() => [
  {
    id: "dashboard",
    label: "总览与发现",
    icon: "dashboard",
  },
  {
    id: "matrix",
    label: "双向分发矩阵",
    icon: "grid",
  },
  {
    id: "agents",
    label: "AI 工具适配",
    icon: "bot",
    badge: `${hub.dashboard.installed_agents_count}/${hub.dashboard.total_agents_count}`,
  },
  {
    id: "mcps",
    label: "MCP 服务仓库",
    icon: "plug",
    badge: hub.dashboard.mcp_count > 0 ? String(hub.dashboard.mcp_count) : undefined,
    badgeClass: "b-cyan",
  },
  {
    id: "skills",
    label: "Skills 软连接",
    icon: "sparkles",
    badge:
      hub.dashboard.duplicate_skill_count > 0
        ? `${hub.dashboard.duplicate_skill_count} 重复`
        : hub.dashboard.skill_hub_count > 0
          ? String(hub.dashboard.skill_hub_count)
          : undefined,
    badgeClass: hub.dashboard.duplicate_skill_count > 0 ? "b-amber" : "b-violet",
  },
  {
    id: "presets",
    label: "场景能力套件",
    icon: "layers",
    badge: hub.dashboard.presets_count > 0 ? String(hub.dashboard.presets_count) : undefined,
    badgeClass: "b-accent",
  },
  {
    id: "projects",
    label: "项目级挂载",
    icon: "folder",
    badge:
      hub.dashboard.project_mounts_count > 0
        ? String(hub.dashboard.project_mounts_count)
        : undefined,
    badgeClass: "b-cyan",
  },
  {
    id: "clis",
    label: "CLI 工具箱",
    icon: "terminal",
    badge: hub.dashboard.cli_count > 0 ? String(hub.dashboard.cli_count) : undefined,
    badgeClass: "b-emerald",
  },
]);

const sysItems = computed<NavItem[]>(() => [
  {
    id: "cloud",
    label: "云端多机同步",
    icon: "cloud",
    badge: hub.settings.cloud_sync?.server_url ? "已配" : undefined,
    badgeClass: "b-cyan",
  },
  {
    id: "global",
    label: "全局配置与快照",
    icon: "sliders",
  },
  {
    id: "doctor",
    label: "健康体检",
    icon: "heart",
    badge:
      hub.dashboard.broken_links_count > 0
        ? `${hub.dashboard.broken_links_count} 异常`
        : undefined,
    badgeClass: "b-rose",
  },
  {
    id: "settings",
    label: "设置与关于",
    icon: "settings",
    badge: hub.latestUpdate?.has_update ? "NEW" : undefined,
    badgeClass: "b-accent",
  },
]);

function openHubDir() {
  if (hub.dashboard.hub_root) {
    api.openPath(hub.dashboard.hub_root);
  }
}
</script>

<style scoped>
.sidebar {
  width: var(--sidebar-w);
  background: var(--bg-sidebar);
  border-right: 1px solid var(--border);
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  flex-shrink: 0;
  padding: 12px 10px;
}
.nav-list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: flex;
  flex-direction: column;
  gap: 3px;
  padding-bottom: 8px;
}
.nav-section-label {
  font-size: 11px;
  font-weight: 600;
  color: var(--text-3);
  padding: 10px 10px 4px;
  letter-spacing: 0.04em;
  text-transform: uppercase;
}
.nav-section-label:first-child {
  padding-top: 2px;
}
.nav-item {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 9px;
  padding: 8px 10px;
  border: 1px solid transparent;
  border-radius: var(--radius-s);
  background: transparent;
  color: var(--text-2);
  font-family: inherit;
  font-size: 13px;
  font-weight: 500;
  cursor: pointer;
  text-align: left;
  transition: background var(--dur-fast), color var(--dur-fast), border-color var(--dur-fast);
}
.nav-item:hover {
  background: var(--bg-hover);
  color: var(--text-1);
}
.nav-item.active {
  background: var(--bg-active);
  color: var(--accent);
  border-color: rgba(91, 124, 255, 0.25);
}
.nav-text {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.nav-badge {
  font-size: 10.5px;
  padding: 1px 6px;
  border-radius: 99px;
  background: var(--bg-elevated);
  color: var(--text-2);
  font-family: var(--font-mono);
  flex-shrink: 0;
  white-space: nowrap;
}
.nav-badge.b-cyan {
  background: var(--cyan-soft);
  color: var(--cyan);
}
.nav-badge.b-violet {
  background: var(--violet-soft);
  color: var(--violet);
}
.nav-badge.b-emerald {
  background: var(--emerald-soft);
  color: var(--emerald);
}
.nav-badge.b-amber {
  background: var(--amber-soft);
  color: var(--amber);
}
.nav-badge.b-rose {
  background: var(--rose-soft);
  color: var(--rose);
}
.nav-badge.b-accent {
  background: var(--accent);
  color: #fff;
}
.sb-footer {
  border-top: 1px solid var(--border);
  padding-top: 10px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.sb-vault-btn {
  display: flex;
  align-items: center;
  gap: 6px;
  width: 100%;
  padding: 6px 8px;
  border-radius: var(--radius-s);
  border: 1px solid var(--border);
  background: var(--bg-surface);
  color: var(--text-2);
  font-size: 11.5px;
  cursor: pointer;
}
.sb-vault-btn:hover {
  border-color: var(--border-strong);
  color: var(--text-1);
}
.sb-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 11px;
  color: var(--text-3);
  padding: 0 4px;
}
.upd-dot {
  color: var(--emerald);
  font-weight: 600;
}
</style>
