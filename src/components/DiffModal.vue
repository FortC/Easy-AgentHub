<template>
  <Modal :open="open" title="配置文件写入预览（无损合并）" width="900px" @close="$emit('close')">
    <div v-if="preview" class="diff-wrap">
      <div class="diff-meta">
        <span class="mono">{{ preview.target_path }}</span>
        <span class="pill" :class="preview.changed ? 'pill-amber' : 'pill-emerald'">
          {{ preview.changed ? "存在待写入变更（写入前自动备份）" : "内容已完全一致，无需写入" }}
        </span>
      </div>
      <div class="diff-grid">
        <div class="diff-col">
          <div class="diff-col-title">当前磁盘内容 (Before)</div>
          <pre class="diff-code">{{ preview.before || "（文件尚不存在，将自动新建）" }}</pre>
        </div>
        <div class="diff-col">
          <div class="diff-col-title">同步后内容 (After)</div>
          <pre class="diff-code">{{ preview.after }}</pre>
        </div>
      </div>
    </div>
    <template #footer>
      <button class="btn" @click="$emit('close')">关闭</button>
      <button
        v-if="preview?.changed"
        class="btn btn-primary"
        @click="$emit('confirm')"
      >
        <Icon name="check" :size="14" /> 确认备份并写入
      </button>
    </template>
  </Modal>
</template>

<script setup lang="ts">
import Modal from "./Modal.vue";
import Icon from "./Icon.vue";
import type { ConfigDiffPreview } from "../types";

defineProps<{
  open: boolean;
  preview: ConfigDiffPreview | null;
}>();

defineEmits<{
  close: [];
  confirm: [];
}>();
</script>

<style scoped>
.diff-meta {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px 12px;
  margin-bottom: 12px;
  font-size: 12px;
  color: var(--text-2);
}
.diff-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 12px;
}
.diff-col {
  border: 1px solid var(--border);
  border-radius: var(--radius-s);
  overflow: hidden;
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.diff-col-title {
  padding: 7px 10px;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--text-2);
  background: var(--bg-elevated);
  border-bottom: 1px solid var(--border);
}
.diff-code {
  margin: 0;
  padding: 12px;
  background: var(--bg-code);
  font-family: var(--font-mono);
  font-size: 11.5px;
  line-height: 1.55;
  max-height: 440px;
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-all;
}
</style>
