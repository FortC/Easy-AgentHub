<template>
  <div class="app-shell">
    <TitleBar />
    <div class="app-body">
      <Sidebar />
      <main class="app-main">
        <DashboardView v-if="hub.activeTab === 'dashboard'" />
        <MatrixView v-else-if="hub.activeTab === 'matrix'" />
        <AgentsView v-else-if="hub.activeTab === 'agents'" />
        <McpView v-else-if="hub.activeTab === 'mcps'" />
        <SkillsView v-else-if="hub.activeTab === 'skills'" />
        <PresetsView v-else-if="hub.activeTab === 'presets'" />
        <ProjectsView v-else-if="hub.activeTab === 'projects'" />
        <CliView v-else-if="hub.activeTab === 'clis'" />
        <CloudSyncView v-else-if="hub.activeTab === 'cloud'" />
        <GlobalConfigView v-else-if="hub.activeTab === 'global'" />
        <DoctorView v-else-if="hub.activeTab === 'doctor'" />
        <SettingsAboutView v-else-if="hub.activeTab === 'settings'" />
      </main>
    </div>
    <ToastStack />
    <ConfirmDialog />
    <CommandPalette />

    <!-- 底部浮动待同步操作条（防止勾选后忘记落盘） -->
    <div v-if="hub.hasPendingSync && !hub.settings.instant_sync" class="pending-bar">
      <div class="pb-left">
        <span class="pb-dot" />
        <span>你有尚未写入磁盘的配置 / 软连接变更</span>
      </div>
      <div class="actions-row">
        <button class="btn btn-xs" @click="hub.hasPendingSync = false">稍后</button>
        <button
          class="btn btn-xs btn-primary"
          :disabled="hub.syncing"
          @click="hub.syncAll()"
        >
          {{ hub.syncing ? "同步中…" : "立即一键同步 (Ctrl+Shift+S)" }}
        </button>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted } from "vue";
import TitleBar from "./components/TitleBar.vue";
import Sidebar from "./components/Sidebar.vue";
import ToastStack from "./components/ToastStack.vue";
import ConfirmDialog from "./components/ConfirmDialog.vue";
import CommandPalette from "./components/CommandPalette.vue";
import DashboardView from "./views/DashboardView.vue";
import MatrixView from "./views/MatrixView.vue";
import AgentsView from "./views/AgentsView.vue";
import McpView from "./views/McpView.vue";
import SkillsView from "./views/SkillsView.vue";
import PresetsView from "./views/PresetsView.vue";
import ProjectsView from "./views/ProjectsView.vue";
import CliView from "./views/CliView.vue";
import CloudSyncView from "./views/CloudSyncView.vue";
import GlobalConfigView from "./views/GlobalConfigView.vue";
import DoctorView from "./views/DoctorView.vue";
import SettingsAboutView from "./views/SettingsAboutView.vue";
import { useHubStore } from "./stores/hub";

const hub = useHubStore();

function onGlobalKey(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    hub.paletteOpen = !hub.paletteOpen;
  } else if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key.toLowerCase() === "s") {
    e.preventDefault();
    void hub.syncAll();
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onGlobalKey);
  await hub.refresh();
  setTimeout(() => {
    void hub.silentUpdateCheck();
  }, 2000);
});

onUnmounted(() => {
  window.removeEventListener("keydown", onGlobalKey);
});
</script>

<style scoped>
.app-shell {
  width: 100%;
  height: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--bg-app);
}
.app-body {
  flex: 1;
  display: flex;
  min-height: 0;
  overflow: hidden;
}
.app-main {
  flex: 1;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
}
.pending-bar {
  position: fixed;
  left: 50%;
  bottom: 18px;
  transform: translateX(-50%);
  max-width: calc(100vw - 32px);
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 10px 18px;
  padding: 9px 14px;
  border-radius: var(--radius-m);
  background: var(--bg-elevated);
  border: 1px solid rgba(91, 124, 255, 0.55);
  box-shadow: var(--shadow-modal);
  z-index: 1200;
  font-size: 12.5px;
}
.pb-left {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-weight: 500;
}
.pb-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--amber);
}
</style>
