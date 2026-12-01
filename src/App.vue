<template>
  <div class="app-shell">
    <TitleBar />
    <div class="app-body">
      <Sidebar />
      <main class="app-main">
        <DashboardView v-if="hub.activeTab === 'dashboard'" />
        <AgentsView v-else-if="hub.activeTab === 'agents'" />
        <McpView v-else-if="hub.activeTab === 'mcps'" />
        <SkillsView v-else-if="hub.activeTab === 'skills'" />
        <CliView v-else-if="hub.activeTab === 'clis'" />
        <GlobalConfigView v-else-if="hub.activeTab === 'global'" />
        <DoctorView v-else-if="hub.activeTab === 'doctor'" />
        <SettingsAboutView v-else-if="hub.activeTab === 'settings'" />
      </main>
    </div>
    <ToastStack />
  </div>
</template>

<script setup lang="ts">
import { onMounted } from "vue";
import TitleBar from "./components/TitleBar.vue";
import Sidebar from "./components/Sidebar.vue";
import ToastStack from "./components/ToastStack.vue";
import DashboardView from "./views/DashboardView.vue";
import AgentsView from "./views/AgentsView.vue";
import McpView from "./views/McpView.vue";
import SkillsView from "./views/SkillsView.vue";
import CliView from "./views/CliView.vue";
import GlobalConfigView from "./views/GlobalConfigView.vue";
import DoctorView from "./views/DoctorView.vue";
import SettingsAboutView from "./views/SettingsAboutView.vue";
import { useHubStore } from "./stores/hub";

const hub = useHubStore();

onMounted(async () => {
  await hub.refresh();
  setTimeout(() => {
    void hub.silentUpdateCheck();
  }, 2000);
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
