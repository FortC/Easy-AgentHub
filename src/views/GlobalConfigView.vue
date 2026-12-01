<template>
  <div class="page">
    <div class="page-header">
      <div>
        <h1 class="page-title">全局配置中心与快照回滚</h1>
        <p class="page-sub">
          统一托管全局 Agent 提示词规则（CLAUDE.md / AGENTS.md / GEMINI.md）、大模型供应商配置档案，并支持任意历史快照一键无损回滚。
        </p>
      </div>
      <div class="seg-tabs">
        <button class="seg-tab" :class="{ active: tab === 'rules' }" @click="tab = 'rules'">
          全局规则 ({{ hub.state.rules.length }})
        </button>
        <button class="seg-tab" :class="{ active: tab === 'providers' }" @click="tab = 'providers'">
          模型供应商 ({{ hub.state.providers.length }})
        </button>
        <button class="seg-tab" :class="{ active: tab === 'backups' }" @click="loadBackupsTab">
          快照备份 ({{ backups.length }})
        </button>
      </div>
    </div>

    <!-- Tab 1: 全局规则 -->
    <div v-if="tab === 'rules'" class="rules-grid">
      <div class="card rules-list">
        <div class="rl-head">
          <strong>规则档案</strong>
          <button class="btn btn-xs btn-primary" @click="newRule">
            <Icon name="plus" :size="12" /> 新建
          </button>
        </div>
        <button
          v-for="r in hub.state.rules"
          :key="r.id"
          class="rl-item"
          :class="{ active: selectedRuleId === r.id }"
          @click="selectRule(r)"
        >
          <div style="font-weight: 600">{{ r.name }}</div>
          <div class="mono faint" style="font-size: 11px">{{ r.filename }}</div>
        </button>
      </div>

      <div v-if="editingRule" class="card rules-editor">
        <div class="form-row">
          <div class="form-group">
            <label class="form-label">规则名称</label>
            <input v-model="editingRule.name" class="input" />
          </div>
          <div class="form-group">
            <label class="form-label">中央文件名（位于 ~/.easy-agenthub/rules/）</label>
            <input v-model="editingRule.filename" class="input mono" />
          </div>
        </div>
        <div class="form-group">
          <label class="form-label">规则正文（Markdown，保存后通过软连 / 硬链同步给各 Agent）</label>
          <textarea v-model="ruleContent" class="textarea" rows="13" />
        </div>

        <div class="rule-targets">
          <div class="form-label" style="margin-bottom: 6px">一键软连 / 硬链分发到以下工具的全局规则文件：</div>
          <div class="chip-wrap">
            <label
              v-for="a in agentsWithRuleFile"
              :key="a.profile.id"
              class="rule-chip"
              :class="{ checked: ruleTargetAgents.includes(a.profile.id) }"
            >
              <input
                type="checkbox"
                :checked="ruleTargetAgents.includes(a.profile.id)"
                @change="toggleRuleTarget(a.profile.id)"
              />
              <span>{{ a.profile.name }}</span>
              <span class="mono faint" style="font-size: 10.5px">({{ shortRuleFile(a.profile.rules_file) }})</span>
            </label>
          </div>
        </div>

        <div class="actions-row" style="justify-content: space-between; margin-top: 14px">
          <button
            v-if="hub.state.rules.length > 1"
            class="btn btn-sm btn-danger"
            @click="deleteRule(editingRule.id)"
          >
            删除规则
          </button>
          <span v-else />
          <div class="actions-row">
            <button class="btn btn-sm" @click="saveCurrentRule">仅保存正文</button>
            <button class="btn btn-sm btn-primary" @click="saveAndApplyRule">
              <Icon name="link" :size="13" /> 保存并软连至所选工具
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Tab 2: 模型供应商档案 -->
    <div v-if="tab === 'providers'">
      <div class="actions-row" style="justify-content: space-between; margin-bottom: 12px">
        <span class="muted" style="font-size: 12.5px">
          统一登记 OpenAI / Anthropic / Gemini / MiniMax / MiMo / DeepSeek / 本地 Ollama 等端点档案，仅保存在本机。
        </span>
        <button class="btn btn-sm btn-primary" @click="openProviderEditor()">
          <Icon name="plus" :size="13" /> 新增供应商档案
        </button>
      </div>

      <div v-if="hub.state.providers.length === 0" class="empty-state">
        <h4>尚未登记大模型供应商档案</h4>
        <p>登记后可一键切换并写入 Claude Code / Codex 等工具配置，避免反复手动改环境变量。</p>
        <button class="btn btn-sm btn-primary" @click="openProviderEditor()">新增档案</button>
      </div>

      <div v-else class="prov-grid">
        <div v-for="p in hub.state.providers" :key="p.id" class="card prov-card">
          <div class="pc-head">
            <div>
              <strong>{{ p.name }}</strong>
              <span class="pill pill-violet" style="margin-left: 6px">{{ p.kind }}</span>
            </div>
            <div class="actions-row">
              <button class="btn btn-xs btn-primary" @click="openApplyProvider(p)">应用到工具</button>
              <button class="btn btn-xs" @click="openProviderEditor(p)">编辑</button>
              <button class="btn btn-xs btn-danger" @click="deleteProvider(p.id)">
                <Icon name="trash" :size="12" />
              </button>
            </div>
          </div>
          <div class="mono faint truncate" style="font-size: 11.5px">{{ p.base_url || "默认官方端点" }}</div>
          <div style="font-size: 12px">
            默认模型：<code class="mono">{{ p.default_model || "未指定" }}</code> · Key：<code>{{ maskKey(p.api_key) }}</code>
          </div>
        </div>
      </div>
    </div>

    <!-- Tab 3: 快照备份与回滚 -->
    <div v-if="tab === 'backups'">
      <div class="actions-row" style="justify-content: space-between; margin-bottom: 12px">
        <span class="muted" style="font-size: 12.5px">
          每次写入任意 Agent 配置文件或替换本地副本前，均会自动生成时间戳快照，支持随时一键无损还原。
        </span>
        <button class="btn btn-xs" @click="refreshBackups">
          <Icon name="sync" :size="12" /> 刷新列表
        </button>
      </div>

      <div v-if="backups.length === 0" class="empty-state">
        <h4>暂无配置快照</h4>
        <p>执行任意同步或配置写入操作后，此处将自动记录历史快照以便一键回滚。</p>
      </div>

      <div v-else class="bak-list">
        <div v-for="b in backups" :key="b.id" class="card bak-row">
          <div style="min-width: 0; flex: 1">
            <div style="display: flex; align-items: center; gap: 8px">
              <strong class="mono">{{ b.label }}</strong>
              <span class="pill">{{ formatBytes(b.size_bytes) }}</span>
              <span class="faint" style="font-size: 11.5px">{{ b.created_at }}</span>
            </div>
            <div class="mono faint truncate" style="font-size: 11.5px; margin-top: 3px">
              原路径：{{ b.original_path }}
            </div>
          </div>
          <button class="btn btn-xs btn-primary" @click="restoreOne(b.id)">
            <Icon name="restore" :size="12" /> 一键还原
          </button>
        </div>
      </div>
    </div>

    <!-- 新增/编辑供应商弹窗 -->
    <Modal :open="provModalOpen" title="编辑大模型供应商档案" width="580px" @close="provModalOpen = false">
      <div class="form-row">
        <div class="form-group">
          <label class="form-label">档案 ID</label>
          <input v-model="provForm.id" class="input mono" placeholder="如 minimax-pro" />
        </div>
        <div class="form-group">
          <label class="form-label">显示名称</label>
          <input v-model="provForm.name" class="input" placeholder="如 MiniMax / MiMo / Anthropic" />
        </div>
      </div>
      <div class="form-row">
        <div class="form-group">
          <label class="form-label">协议类型</label>
          <select v-model="provForm.kind" class="select">
            <option value="anthropic">Anthropic 协议</option>
            <option value="openai">OpenAI 兼容协议</option>
            <option value="gemini">Google Gemini</option>
            <option value="minimax">MiniMax</option>
            <option value="mimo">Xiaomi MiMo</option>
            <option value="deepseek">DeepSeek</option>
            <option value="ollama">本地 Ollama / LM Studio</option>
            <option value="custom">自定义</option>
          </select>
        </div>
        <div class="form-group">
          <label class="form-label">默认模型 ID</label>
          <input v-model="provForm.default_model" class="input mono" placeholder="如 claude-sonnet-4-6 / gpt-5" />
        </div>
      </div>
      <div class="form-group">
        <label class="form-label">API Base URL</label>
        <input v-model="provForm.base_url" class="input mono" placeholder="https://api.example.com/v1" />
      </div>
      <div class="form-group">
        <label class="form-label">API Key / Auth Token（仅保存在本机 ~/.easy-agenthub）</label>
        <input v-model="provForm.api_key" type="password" class="input mono" placeholder="sk-..." />
      </div>
      <template #footer>
        <button class="btn" @click="provModalOpen = false">取消</button>
        <button class="btn btn-primary" @click="saveProvider">保存档案</button>
      </template>
    </Modal>

    <!-- 应用供应商到工具弹窗 -->
    <Modal :open="applyProvOpen" :title="`应用供应商「${applyProvTarget?.name || ''}」到工具`" @close="applyProvOpen = false">
      <div class="chip-wrap">
        <label
          v-for="a in hub.agentsRuntime"
          :key="a.profile.id"
          class="rule-chip"
          :class="{ checked: applyProvAgents.includes(a.profile.id) }"
        >
          <input
            type="checkbox"
            :checked="applyProvAgents.includes(a.profile.id)"
            @change="toggleApplyProvAgent(a.profile.id)"
          />
          <span>{{ a.profile.name }}</span>
        </label>
      </div>
      <template #footer>
        <button class="btn" @click="applyProvOpen = false">取消</button>
        <button class="btn btn-primary" @click="confirmApplyProvider">确认写入（自动备份）</button>
      </template>
    </Modal>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import Icon from "../components/Icon.vue";
import Modal from "../components/Modal.vue";
import { api, formatBytes } from "../ipc/api";
import { useHubStore } from "../stores/hub";
import type { BackupRecord, ProviderProfile, RuleProfile } from "../types";

const hub = useHubStore();
const tab = ref<"rules" | "providers" | "backups">("rules");

// ---- 全局规则 ----
const selectedRuleId = ref<string | null>(null);
const editingRule = ref<RuleProfile | null>(null);
const ruleContent = ref("");
const ruleTargetAgents = ref<string[]>([]);

const agentsWithRuleFile = computed(() =>
  hub.agentsRuntime.filter((a) => !!a.profile.rules_file),
);

function shortRuleFile(raw: string | null) {
  if (!raw) return "";
  const segs = raw.replace(/\\/g, "/").split("/");
  return segs[segs.length - 1] || raw;
}

async function selectRule(r: RuleProfile) {
  selectedRuleId.value = r.id;
  editingRule.value = { ...r };
  ruleTargetAgents.value = hub.state.agents
    .filter((a) => a.assigned_rule_id === r.id)
    .map((a) => a.id);
  try {
    ruleContent.value = await api.ruleRead(r.filename);
  } catch (e) {
    hub.notify(`读取规则失败：${String(e)}`, "error");
  }
}

function newRule() {
  const slug = `rule-${Date.now().toString().slice(-4)}`;
  editingRule.value = {
    id: slug,
    name: "新建协作规则",
    description: "",
    filename: `${slug}.md`,
    updated_at: "",
  };
  selectedRuleId.value = slug;
  ruleContent.value = "# 自定义全局协作规则\n\n- 请用中文回答。\n";
  ruleTargetAgents.value = [];
}

function toggleRuleTarget(aid: string) {
  const i = ruleTargetAgents.value.indexOf(aid);
  if (i >= 0) ruleTargetAgents.value.splice(i, 1);
  else ruleTargetAgents.value.push(aid);
}

async function saveCurrentRule() {
  if (!editingRule.value) return;
  try {
    const saved = await api.ruleSave(editingRule.value, ruleContent.value);
    editingRule.value = saved;
    selectedRuleId.value = saved.id;
    hub.notify("全局规则已保存", "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`保存失败：${String(e)}`, "error");
  }
}

async function saveAndApplyRule() {
  if (!editingRule.value) return;
  try {
    const saved = await api.ruleSave(editingRule.value, ruleContent.value);
    editingRule.value = saved;
    selectedRuleId.value = saved.id;
    const res = await api.ruleApplyToAgents(saved.id, ruleTargetAgents.value);
    hub.notify(
      `规则已链接到 ${res.total_ok} 个工具（异常 ${res.total_errors}）`,
      res.total_errors ? "warn" : "success",
    );
    await hub.refresh();
  } catch (e) {
    hub.notify(`分发失败：${String(e)}`, "error");
  }
}

async function deleteRule(id: string) {
  try {
    await api.ruleDelete(id);
    hub.notify("已删除规则档案", "info");
    await hub.refresh();
    if (hub.state.rules.length > 0) await selectRule(hub.state.rules[0]);
  } catch (e) {
    hub.notify(`删除失败：${String(e)}`, "error");
  }
}

// ---- 模型供应商 ----
const provModalOpen = ref(false);
const provForm = reactive<ProviderProfile>({
  id: "",
  name: "",
  kind: "openai",
  base_url: "",
  api_key: "",
  default_model: "",
  extra_env: {},
  notes: "",
});

function maskKey(k: string) {
  if (!k) return "未填写";
  if (k.length <= 8) return "****";
  return `${k.slice(0, 4)}****${k.slice(-4)}`;
}

function openProviderEditor(p?: ProviderProfile) {
  if (p) {
    Object.assign(provForm, p);
  } else {
    Object.assign(provForm, {
      id: "",
      name: "",
      kind: "openai",
      base_url: "",
      api_key: "",
      default_model: "",
      extra_env: {},
      notes: "",
    });
  }
  provModalOpen.value = true;
}

async function saveProvider() {
  if (!provForm.id.trim() || !provForm.name.trim()) {
    hub.notify("请填写档案 ID 和名称", "warn");
    return;
  }
  try {
    await api.providerUpsert({ ...provForm });
    provModalOpen.value = false;
    hub.notify("供应商档案已保存", "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`保存失败：${String(e)}`, "error");
  }
}

async function deleteProvider(id: string) {
  try {
    await api.providerDelete(id);
    hub.notify("已删除供应商档案", "info");
    await hub.refresh();
  } catch (e) {
    hub.notify(`删除失败：${String(e)}`, "error");
  }
}

const applyProvOpen = ref(false);
const applyProvTarget = ref<ProviderProfile | null>(null);
const applyProvAgents = ref<string[]>([]);

function openApplyProvider(p: ProviderProfile) {
  applyProvTarget.value = p;
  applyProvAgents.value = ["claude-code"];
  applyProvOpen.value = true;
}

function toggleApplyProvAgent(aid: string) {
  const i = applyProvAgents.value.indexOf(aid);
  if (i >= 0) applyProvAgents.value.splice(i, 1);
  else applyProvAgents.value.push(aid);
}

async function confirmApplyProvider() {
  if (!applyProvTarget.value || applyProvAgents.value.length === 0) return;
  try {
    const res = await api.providerApply(applyProvTarget.value.id, applyProvAgents.value);
    applyProvOpen.value = false;
    hub.notify(`已同步到 ${res.total_ok} 个工具（已自动备份）`, res.total_errors ? "warn" : "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`应用失败：${String(e)}`, "error");
  }
}

// ---- 备份快照 ----
const backups = ref<BackupRecord[]>([]);

async function refreshBackups() {
  try {
    backups.value = await api.backupList();
  } catch {
    /* 忽略 */
  }
}

async function loadBackupsTab() {
  tab.value = "backups";
  await refreshBackups();
}

async function restoreOne(id: string) {
  try {
    const msg = await api.backupRestore(id);
    hub.notify(msg, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`还原失败：${String(e)}`, "error");
  }
}

onMounted(async () => {
  if (hub.state.rules.length > 0) {
    await selectRule(hub.state.rules[0]);
  }
  await refreshBackups();
});
</script>

<style scoped>
.rules-grid {
  display: grid;
  grid-template-columns: 240px 1fr;
  gap: 14px;
}
.rules-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.rl-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
}
.rl-item {
  width: 100%;
  text-align: left;
  padding: 9px 10px;
  border-radius: var(--radius-s);
  border: 1px solid transparent;
  background: transparent;
  color: var(--text-1);
  cursor: pointer;
}
.rl-item:hover {
  background: var(--bg-hover);
}
.rl-item.active {
  background: var(--bg-active);
  border-color: rgba(91, 124, 255, 0.35);
}
.chip-wrap {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
}
.rule-chip {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  border-radius: var(--radius-s);
  border: 1px solid var(--border);
  background: var(--bg-elevated);
  font-size: 12px;
  cursor: pointer;
}
.rule-chip.checked {
  border-color: var(--accent);
  background: var(--bg-active);
}
.prov-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
  gap: 12px;
}
.prov-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.pc-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.bak-list {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.bak-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 14px;
}
</style>
