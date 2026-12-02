<template>
  <Modal
    :open="hub.confirmState.open"
    :title="hub.confirmState.title"
    width="440px"
    @close="hub.finishConfirm(false)"
  >
    <p class="confirm-msg">{{ hub.confirmState.message }}</p>
    <template #footer>
      <button class="btn" @click="hub.finishConfirm(false)">取消</button>
      <button
        class="btn"
        :class="hub.confirmState.danger ? 'btn-danger' : 'btn-primary'"
        @click="hub.finishConfirm(true)"
      >
        {{ hub.confirmState.confirmText }}
      </button>
    </template>
  </Modal>
</template>

<script setup lang="ts">
import Modal from "./Modal.vue";
import { useHubStore } from "../stores/hub";

const hub = useHubStore();
</script>

<style scoped>
.confirm-msg {
  margin: 0;
  font-size: 13px;
  line-height: 1.6;
  color: var(--text-2);
  white-space: pre-wrap;
}
</style>
