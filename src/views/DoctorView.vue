<template>
  <div class="page">
    <div class="page-header">
      <div>
        <h1 class="page-title">健康体检与链接审计 (Doctor)</h1>
        <p class="page-sub">
          全面排查失效软连接、跨工具重复 Skill 副本、缺失的 MCP 启动命令、配置文件语法错误与环境变量问题。
        </p>
      </div>
      <div class="actions-row">
        <button class="btn btn-sm" :disabled="auditing" @click="runAudit">
          <Icon name="sync" :size="13" /> {{ auditing ? "体检中…" : "重新体检" }}
        </button>
        <button
          v-if="brokenCount > 0"
          class="btn btn-sm btn-danger"
          @click="cleanBroken"
        >
          一键清理失效软连接 ({{ brokenCount }})
        </button>
      </div>
    </div>

    <div v-if="issues.length === 0 && !auditing" class="card ok-banner">
      <div class="ok-icon"><Icon name="check" :size="22" /></div>
      <div>
        <h3 style="margin: 0">全机 AI 工具链状态健康</h3>
        <p class="muted" style="margin: 4px 0 0">
          未检测到失效软连接、跨工具重复 Skill 副本或配置解析异常。
        </p>
      </div>
    </div>

    <div v-else class="issue-list">
      <div
        v-for="(it, idx) in issues"
        :key="idx"
        class="card issue-card"
        :class="`sev-${it.severity}`"
      >
        <div class="ic-head">
          <span class="pill" :class="sevClass(it.severity)">{{ sevLabel(it.severity) }}</span>
          <strong>{{ it.title }}</strong>
        </div>
        <p class="muted" style="margin: 6px 0; font-size: 12.5px">{{ it.detail }}</p>
        <div class="ic-foot">
          <span class="faint" style="font-size: 12px">建议：{{ it.fix_hint }}</span>
          <button
            v-if="it.category === 'duplicate_skill'"
            class="btn btn-xs btn-primary"
            @click="hub.activeTab = 'skills'"
          >
            前往去重
          </button>
          <button
            v-else-if="it.category === 'path_env'"
            class="btn btn-xs btn-primary"
            @click="hub.activeTab = 'clis'"
          >
            去注册 PATH
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import Icon from "../components/Icon.vue";
import { api } from "../ipc/api";
import { useHubStore } from "../stores/hub";
import type { DoctorIssue } from "../types";

const hub = useHubStore();
const issues = ref<DoctorIssue[]>([]);
const auditing = ref(false);

const brokenCount = computed(
  () => issues.value.filter((i) => i.category === "broken_link").length,
);

function sevLabel(s: string) {
  if (s === "error") return "严重异常";
  if (s === "warn") return "建议优化";
  return "提示";
}

function sevClass(s: string) {
  if (s === "error") return "pill-rose";
  if (s === "warn") return "pill-amber";
  return "pill-cyan";
}

async function runAudit() {
  auditing.value = true;
  try {
    issues.value = await api.doctorAudit();
  } catch (e) {
    hub.notify(`体检失败：${String(e)}`, "error");
  } finally {
    auditing.value = false;
  }
}

async function cleanBroken() {
  try {
    const n = await api.doctorCleanBrokenLinks();
    hub.notify(`已安全清理 ${n} 条失效软连接`, "success");
    await hub.refresh();
    await runAudit();
  } catch (e) {
    hub.notify(`清理失败：${String(e)}`, "error");
  }
}

onMounted(() => {
  void runAudit();
});
</script>

<style scoped>
.ok-banner {
  display: flex;
  align-items: center;
  gap: 14px;
  border-color: rgba(52, 211, 153, 0.4);
}
.ok-icon {
  width: 42px;
  height: 42px;
  border-radius: 50%;
  background: var(--emerald-soft);
  color: var(--emerald);
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.issue-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.issue-card.sev-error {
  border-left: 3px solid var(--rose);
}
.issue-card.sev-warn {
  border-left: 3px solid var(--amber);
}
.issue-card.sev-info {
  border-left: 3px solid var(--cyan);
}
.ic-head {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
}
.ic-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px 10px;
}
.issue-card p {
  word-break: break-word;
}
</style>
