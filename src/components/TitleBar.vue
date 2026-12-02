<template>
  <header class="titlebar" data-tauri-drag-region>
    <div class="tb-left" data-tauri-drag-region>
      <div class="tb-logo">
        <span class="dot-c" />
        <span class="dot-s dot-1" />
        <span class="dot-s dot-2" />
      </div>
      <span class="tb-brand">Easy-AgentHub</span>
      <span class="tb-sub">AI Agent 能力统一控制中心</span>
    </div>

    <div class="tb-actions">
      <button
        class="tb-search-pill"
        title="打开快捷命令面板 (Ctrl+K)"
        @click="hub.paletteOpen = true"
      >
        <Icon name="search" :size="12" />
        <span>快速跳转 / 命令</span>
        <kbd>Ctrl+K</kbd>
      </button>

      <button
        class="btn btn-sm"
        title="重新扫描本机全部 AI 工具状态"
        :disabled="hub.loading"
        @click="hub.refresh()"
      >
        <Icon name="sync" :size="13" :class="{ spin: hub.loading }" />
        <span>刷新扫描</span>
      </button>

      <button
        class="btn btn-sm btn-primary tb-sync-btn"
        title="按当前分配矩阵一键同步全部 Agent 的 MCP、Skills 软连接与 CLI Shim"
        :disabled="hub.syncing"
        @click="hub.syncAll()"
      >
        <span v-if="hub.hasPendingSync" class="dirty-dot" title="有待同步的配置变更" />
        <Icon name="zap" :size="13" />
        <span>{{ hub.syncing ? "同步中…" : hub.hasPendingSync ? "同步变更" : "一键全局同步" }}</span>
      </button>

      <button
        class="tb-icon-btn"
        :title="hub.settings.theme === 'dark' ? '切换浅色主题' : '切换深色主题'"
        @click="hub.toggleTheme()"
      >
        <Icon :name="hub.settings.theme === 'dark' ? 'sun' : 'moon'" :size="14" />
      </button>

      <div class="tb-sep" />

      <button class="tb-win-btn" title="最小化" @click="minimize">
        <Icon name="minus" :size="13" />
      </button>
      <button class="tb-win-btn" title="最大化 / 还原" @click="toggleMaximize">
        <Icon name="square" :size="11" />
      </button>
      <button class="tb-win-btn tb-close" title="关闭" @click="closeWin">
        <Icon name="x" :size="14" />
      </button>
    </div>
  </header>
</template>

<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import Icon from "./Icon.vue";
import { useHubStore } from "../stores/hub";

const hub = useHubStore();

async function minimize() {
  try {
    await getCurrentWindow().minimize();
  } catch {
    /* 浏览器预览忽略 */
  }
}

async function toggleMaximize() {
  try {
    await getCurrentWindow().toggleMaximize();
  } catch {
    /* 忽略 */
  }
}

async function closeWin() {
  try {
    await getCurrentWindow().close();
  } catch {
    /* 忽略 */
  }
}
</script>

<style scoped>
.titlebar {
  height: var(--titlebar-h);
  background: var(--bg-sidebar);
  border-bottom: 1px solid var(--border);
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 0 6px 0 14px;
  flex-shrink: 0;
}
.tb-left {
  display: flex;
  align-items: center;
  gap: 9px;
}
.tb-logo {
  position: relative;
  width: 22px;
  height: 22px;
  border-radius: 6px;
  background: linear-gradient(135deg, #22305a 0%, #3b58d9 100%);
  display: flex;
  align-items: center;
  justify-content: center;
}
.dot-c {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #ffffff;
}
.dot-s {
  position: absolute;
  width: 4px;
  height: 4px;
  border-radius: 50%;
}
.dot-1 {
  top: 3px;
  right: 3px;
  background: #38bdf8;
}
.dot-2 {
  bottom: 3px;
  left: 3px;
  background: #34d399;
}
.tb-brand {
  font-weight: 700;
  font-size: 13.5px;
  letter-spacing: -0.01em;
}
.tb-sub {
  font-size: 11.5px;
  color: var(--text-3);
}
.tb-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}
.tb-icon-btn,
.tb-win-btn {
  width: 30px;
  height: 28px;
  border: none;
  border-radius: var(--radius-xs);
  background: transparent;
  color: var(--text-2);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition: background var(--dur-fast), color var(--dur-fast);
}
.tb-icon-btn:hover,
.tb-win-btn:hover {
  background: var(--bg-hover);
  color: var(--text-1);
}
.tb-close:hover {
  background: var(--rose);
  color: #ffffff;
}
.tb-sep {
  width: 1px;
  height: 16px;
  background: var(--border);
  margin: 0 2px;
}
.spin {
  animation: rot 0.8s linear infinite;
}
.tb-search-pill {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  height: 27px;
  padding: 0 9px;
  border-radius: var(--radius-s);
  border: 1px solid var(--border);
  background: var(--bg-surface);
  color: var(--text-3);
  font-family: inherit;
  font-size: 12px;
  cursor: pointer;
  transition: border-color var(--dur-fast), color var(--dur-fast);
}
.tb-search-pill:hover {
  border-color: var(--border-strong);
  color: var(--text-1);
}
.tb-search-pill kbd {
  font-family: var(--font-mono);
  font-size: 10px;
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--bg-elevated);
  border: 1px solid var(--border);
}
.tb-sync-btn {
  position: relative;
}
.dirty-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--amber);
  box-shadow: 0 0 0 2px rgba(251, 191, 36, 0.35);
}
@keyframes rot {
  to {
    transform: rotate(360deg);
  }
}
</style>
