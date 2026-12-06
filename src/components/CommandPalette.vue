<template>
  <Teleport to="body">
    <div v-if="hub.paletteOpen" class="cp-mask" @click.self="close">
      <div class="cp-box">
        <div class="cp-input-row">
          <Icon name="search" :size="15" />
          <input
            ref="inputEl"
            v-model="query"
            class="cp-input"
            placeholder="快速跳转工具、MCP、Skill、套件，或输入命令（Esc 关闭）…"
            @keydown.down.prevent="move(1)"
            @keydown.up.prevent="move(-1)"
            @keydown.enter.prevent="runSelected"
            @keydown.esc.prevent="close"
          />
          <span class="cp-kbd">ESC</span>
        </div>

        <div class="cp-list">
          <div v-if="results.length === 0" class="cp-empty">未找到匹配项</div>
          <button
            v-for="(item, idx) in results"
            :key="item.key"
            class="cp-item"
            :class="{ active: idx === activeIdx }"
            @mouseenter="activeIdx = idx"
            @click="run(item)"
          >
            <Icon :name="item.icon" :size="14" />
            <div class="cp-item-body">
              <div class="cp-item-title">{{ item.title }}</div>
              <div v-if="item.sub" class="cp-item-sub truncate">{{ item.sub }}</div>
            </div>
            <span class="pill">{{ item.kind }}</span>
          </button>
        </div>
      </div>
    </div>
  </Teleport>
</template>

<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import Icon from "./Icon.vue";
import { api } from "../ipc/api";
import { useHubStore } from "../stores/hub";

interface PaletteItem {
  key: string;
  title: string;
  sub?: string;
  kind: string;
  icon: string;
  action: () => void | Promise<void>;
}

const hub = useHubStore();
const query = ref("");
const activeIdx = ref(0);
const inputEl = ref<HTMLInputElement | null>(null);

watch(
  () => hub.paletteOpen,
  async (open) => {
    if (open) {
      query.value = "";
      activeIdx.value = 0;
      await nextTick();
      inputEl.value?.focus();
    }
  },
);

const allItems = computed<PaletteItem[]>(() => {
  const list: PaletteItem[] = [
    {
      key: "act-sync-all",
      title: "一键全局同步（全部 Agent + CLI Shim）",
      sub: "自动备份并同步所有分配矩阵",
      kind: "操作",
      icon: "zap",
      action: () => hub.syncAll(),
    },
    {
      key: "act-refresh",
      title: "刷新扫描本机 AI 生态",
      sub: "重新探测已安装工具、MCP 与软连接状态",
      kind: "操作",
      icon: "sync",
      action: () => hub.refresh(),
    },
    {
      key: "act-theme",
      title: "切换深色 / 浅色主题",
      kind: "操作",
      icon: hub.settings.theme === "dark" ? "sun" : "moon",
      action: () => hub.toggleTheme(),
    },
    {
      key: "act-open-hub",
      title: "打开中央仓库目录 ~/.easy-agenthub",
      sub: hub.dashboard.hub_root,
      kind: "操作",
      icon: "folder",
      action: () => {
        if (hub.dashboard.hub_root) void api.openPath(hub.dashboard.hub_root);
      },
    },
    {
      key: "nav-matrix",
      title: "全局双向分发矩阵",
      sub: "网格化一键勾选 MCP / Skills 到所有 AI 工具",
      kind: "页面",
      icon: "grid",
      action: () => {
        hub.activeTab = "matrix";
      },
    },
    {
      key: "nav-presets",
      title: "场景能力套件 (Presets)",
      sub: "按场景打包 MCP + Skills，防止上下文 Token 膨胀",
      kind: "页面",
      icon: "layers",
      action: () => {
        hub.activeTab = "presets";
      },
    },
    {
      key: "nav-projects",
      title: "项目级能力挂载",
      sub: "为单个代码仓库按需挂载 .mcp.json 与软连 Skills",
      kind: "页面",
      icon: "folder",
      action: () => {
        hub.activeTab = "projects";
      },
    },
    {
      key: "nav-doctor",
      title: "健康体检与链接审计 (Doctor)",
      kind: "页面",
      icon: "heart",
      action: () => {
        hub.activeTab = "doctor";
      },
    },
    {
      key: "nav-cloud",
      title: "云端多机同步中心（推送 / 下载 Skills 与配置）",
      sub: "连接自建云端同步服务器，跨电脑双向同步",
      kind: "页面",
      icon: "cloud",
      action: () => {
        hub.activeTab = "cloud";
      },
    },
    {
      key: "nav-global",
      title: "全局配置、Git 同步与快照回滚",
      kind: "页面",
      icon: "sliders",
      action: () => {
        hub.activeTab = "global";
      },
    },
  ];

  for (const a of hub.agentsRuntime) {
    list.push({
      key: `agent-${a.profile.id}`,
      title: a.profile.name,
      sub: `${a.installed ? "本机已检测" : "未安装"} · MCP ${a.profile.assigned_mcps.length} · Skill ${a.profile.assigned_skills.length}`,
      kind: "AI 工具",
      icon: "bot",
      action: () => hub.jumpToAgent(a.profile.id),
    });
  }

  for (const m of hub.state.mcps) {
    list.push({
      key: `mcp-${m.id}`,
      title: m.id,
      sub: m.description || m.command || m.url || "",
      kind: "MCP",
      icon: "plug",
      action: () => {
        hub.activeTab = "mcps";
      },
    });
  }

  for (const p of hub.state.presets) {
    list.push({
      key: `preset-${p.id}`,
      title: p.name,
      sub: `MCP ${p.mcp_ids.length} · Skills ${p.skill_ids.length}`,
      kind: "套件",
      icon: "layers",
      action: () => {
        hub.activeTab = "presets";
      },
    });
  }

  for (const s of hub.skills.slice(0, 60)) {
    list.push({
      key: `skill-${s.id}`,
      title: s.id,
      sub: s.description || (s.in_hub ? "中央仓库" : "本地副本"),
      kind: "Skill",
      icon: "sparkles",
      action: () => {
        hub.activeTab = "skills";
      },
    });
  }

  return list;
});

const results = computed(() => {
  const q = query.value.trim().toLowerCase();
  if (!q) return allItems.value.slice(0, 14);
  return allItems.value
    .filter(
      (x) =>
        x.title.toLowerCase().includes(q) ||
        (x.sub?.toLowerCase().includes(q) ?? false) ||
        x.kind.toLowerCase().includes(q),
    )
    .slice(0, 18);
});

watch(results, () => {
  activeIdx.value = 0;
});

function move(delta: number) {
  if (results.value.length === 0) return;
  activeIdx.value =
    (activeIdx.value + delta + results.value.length) % results.value.length;
}

function close() {
  hub.paletteOpen = false;
}

function run(item: PaletteItem) {
  close();
  void item.action();
}

function runSelected() {
  const item = results.value[activeIdx.value];
  if (item) run(item);
}
</script>

<style scoped>
.cp-mask {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.52);
  backdrop-filter: blur(3px);
  display: flex;
  align-items: flex-start;
  justify-content: center;
  padding-top: 11vh;
  z-index: 1800;
}
.cp-box {
  width: 100%;
  max-width: 580px;
  background: var(--bg-surface);
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-l);
  box-shadow: var(--shadow-modal);
  overflow: hidden;
}
.cp-input-row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--border);
  color: var(--text-2);
}
.cp-input {
  flex: 1;
  border: none;
  background: transparent;
  color: var(--text-1);
  font-family: inherit;
  font-size: 14px;
  outline: none;
}
.cp-kbd {
  font-size: 10px;
  font-family: var(--font-mono);
  padding: 2px 6px;
  border-radius: 4px;
  background: var(--bg-elevated);
  border: 1px solid var(--border);
  color: var(--text-3);
}
.cp-list {
  max-height: 380px;
  overflow-y: auto;
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.cp-empty {
  padding: 24px;
  text-align: center;
  color: var(--text-3);
}
.cp-item {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 10px;
  border: none;
  border-radius: var(--radius-s);
  background: transparent;
  color: var(--text-1);
  text-align: left;
  cursor: pointer;
}
.cp-item.active {
  background: var(--bg-active);
  color: var(--accent);
}
.cp-item-body {
  flex: 1;
  min-width: 0;
}
.cp-item-title {
  font-size: 13px;
  font-weight: 500;
}
.cp-item-sub {
  font-size: 11.5px;
  color: var(--text-3);
}
</style>
