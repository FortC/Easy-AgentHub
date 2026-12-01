<template>
  <div class="toast-stack">
    <div
      v-for="t in hub.toasts"
      :key="t.id"
      class="toast"
      :class="`is-${t.type}`"
    >
      <Icon :name="iconOf(t.type)" :size="14" />
      <span>{{ t.message }}</span>
    </div>
  </div>
</template>

<script setup lang="ts">
import Icon from "./Icon.vue";
import { useHubStore } from "../stores/hub";

const hub = useHubStore();

function iconOf(type: string) {
  if (type === "success") return "check";
  if (type === "error" || type === "warn") return "alert";
  return "sparkles";
}
</script>

<style scoped>
.toast-stack {
  position: fixed;
  right: 18px;
  bottom: 18px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  z-index: 2000;
  pointer-events: none;
}
.toast {
  pointer-events: auto;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 14px;
  border-radius: var(--radius-s);
  background: var(--bg-elevated);
  border: 1px solid var(--border-strong);
  color: var(--text-1);
  font-size: 12.5px;
  box-shadow: var(--shadow-modal);
  max-width: 420px;
  animation: toast-in 160ms var(--ease-out);
}
.toast.is-success {
  border-color: rgba(52, 211, 153, 0.5);
  color: var(--emerald);
}
.toast.is-warn {
  border-color: rgba(251, 191, 36, 0.5);
  color: var(--amber);
}
.toast.is-error {
  border-color: rgba(244, 63, 94, 0.5);
  color: var(--rose);
}
@keyframes toast-in {
  from {
    opacity: 0;
    transform: translateY(8px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}
</style>
