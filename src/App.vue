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
        <GlobalConfigView v-else-if="hub.activeTab === 'global'" />
        <DoctorView v-else-if="hub.activeTab === 'doctor'" />
        <SettingsAboutView v-else-if="hub.activeTab === 'settings'" />
      </main>
    </div>
    <ToastStack />
    <ConfirmDialog />
    <CommandPalette />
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
import GlobalConfigView from "./views/GlobalConfigView.vue";
import DoctorView from "./views/DoctorView.vue";
import SettingsAboutView from "./views/SettingsAboutView.vue";
import { useHubStore } from "./stores/hub";

const hub = useHubStore();

function onGlobalKey(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
    e.preventDefault();
    hub.paletteOpen = !hub.paletteOpen;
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
</style>
