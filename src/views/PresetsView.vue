<template>
  <div class="page">
    <div class="page-header">
      <div>
        <h1 class="page-title">场景能力套件 (Presets)</h1>
        <p class="page-sub">
          将 MCP、Skills 与全局规则按工作场景打包成轻量化套件，支持「独占切换」或「追加挂载」一键应用到任意 AI 工具，避免一次加载上百个工具造成 Token 膨胀。
        </p>
      </div>
      <div class="actions-row">
        <button class="btn btn-sm" @click="snapOpen = true">
          <Icon name="copy" :size="13" /> 从已有工具快照生成
        </button>
        <button class="btn btn-sm btn-primary" @click="openEditor()">
          <Icon name="plus" :size="13" /> 新建场景套件
        </button>
      </div>
    </div>

    <div v-if="hub.state.presets.length === 0" class="empty-state">
      <h4>暂未创建场景能力套件</h4>
      <p>
        推荐创建几个高频场景包（例如「日常全栈精简包」「企业开发套件」「浏览器与内容运营包」），
        需要哪个场景就给指定 Agent 一键切换，省心又省上下文 Token。
      </p>
      <div class="actions-row" style="justify-content: center">
        <button class="btn btn-sm" @click="snapOpen = true">从现有工具克隆快照</button>
        <button class="btn btn-sm btn-primary" @click="openEditor()">新建第一个套件</button>
      </div>
    </div>

    <div v-else class="preset-grid">
      <div v-for="p in hub.state.presets" :key="p.id" class="card preset-card">
        <div class="pc-top">
          <div style="display: flex; align-items: center; gap: 9px">
            <span class="pc-dot" :style="{ background: p.color }" />
            <div>
              <strong>{{ p.name }}</strong>
              <div class="mono faint" style="font-size: 11px">{{ p.id }}</div>
            </div>
          </div>
          <span class="pill" :class="loadClass(p)">
            {{ loadLabel(p) }}
          </span>
        </div>

        <p class="muted" style="margin: 0; font-size: 12.5px">
          {{ p.description || "无描述" }}
        </p>

        <div class="pc-stats">
          <span class="pill pill-cyan">MCP × {{ p.mcp_ids.length }}</span>
          <span class="pill pill-violet">Skills × {{ p.skill_ids.length }}</span>
          <span v-if="p.rule_id" class="pill pill-amber">规则: {{ p.rule_id }}</span>
        </div>

        <div v-if="p.mcp_ids.length || p.skill_ids.length" class="pc-preview">
          <span v-for="mid in p.mcp_ids.slice(0, 5)" :key="`m-${mid}`" class="pill mono">{{ mid }}</span>
          <span v-for="sid in p.skill_ids.slice(0, 6)" :key="`s-${sid}`" class="pill mono">{{ sid }}</span>
          <span v-if="p.mcp_ids.length + p.skill_ids.length > 11" class="faint" style="font-size: 11px">
            +{{ p.mcp_ids.length + p.skill_ids.length - 11 }} 项
          </span>
        </div>

        <div class="pc-actions">
          <button class="btn btn-xs btn-primary" @click="openApply(p)">
            <Icon name="zap" :size="12" /> 应用到工具
          </button>
          <button class="btn btn-xs" @click="openEditor(p)">
            <Icon name="edit" :size="12" /> 编辑
          </button>
          <button class="btn btn-xs btn-danger" @click="removePreset(p)">
            <Icon name="trash" :size="12" />
          </button>
        </div>
      </div>
    </div>

    <!-- 新建/编辑套件弹窗 -->
    <Modal :open="editorOpen" :title="editingNew ? '新建场景能力套件' : `编辑套件：${form.name}`" width="720px" @close="editorOpen = false">
      <div class="form-row">
        <div class="form-group">
          <label class="form-label">套件 ID（英文/连字符，CLI 调用也用此 ID）</label>
          <input v-model="form.id" class="input mono" :disabled="!editingNew" placeholder="如 dev-lite" />
        </div>
        <div class="form-group">
          <label class="form-label">展示名称</label>
          <input v-model="form.name" class="input" placeholder="如 日常开发精简包" />
        </div>
      </div>
      <div class="form-row">
        <div class="form-group">
          <label class="form-label">绑定全局规则（可选）</label>
          <select v-model="form.rule_id" class="select">
            <option value="">不修改工具现有规则</option>
            <option v-for="r in hub.state.rules" :key="r.id" :value="r.id">{{ r.name }}</option>
          </select>
        </div>
        <div class="form-group">
          <label class="form-label">标识颜色</label>
          <input v-model="form.color" type="color" class="input" style="padding: 3px 5px; cursor: pointer" />
        </div>
      </div>
      <div class="form-group">
        <label class="form-label">场景说明</label>
        <input v-model="form.description" class="input" placeholder="简述适用场景与预期 Token 负载" />
      </div>

      <div class="pick-section">
        <div class="form-label" style="margin-bottom: 6px">包含 MCP（已选 {{ form.mcp_ids.length }}）</div>
        <div class="chip-grid">
          <label
            v-for="m in hub.state.mcps"
            :key="m.id"
            class="pick-chip"
            :class="{ checked: form.mcp_ids.includes(m.id) }"
          >
            <input type="checkbox" :checked="form.mcp_ids.includes(m.id)" @change="toggleArr(form.mcp_ids, m.id)" />
            <span class="mono">{{ m.id }}</span>
          </label>
        </div>
      </div>

      <div class="pick-section" style="margin-top: 12px">
        <div class="form-label" style="margin-bottom: 6px">包含中央 Skills（已选 {{ form.skill_ids.length }}）</div>
        <div class="chip-grid" style="max-height: 200px; overflow-y: auto">
          <label
            v-for="s in hubSkills"
            :key="s.id"
            class="pick-chip"
            :class="{ checked: form.skill_ids.includes(s.id) }"
          >
            <input type="checkbox" :checked="form.skill_ids.includes(s.id)" @change="toggleArr(form.skill_ids, s.id)" />
            <span class="mono">{{ s.id }}</span>
          </label>
        </div>
      </div>

      <template #footer>
        <button class="btn" @click="editorOpen = false">取消</button>
        <button class="btn btn-primary" @click="savePreset">保存套件</button>
      </template>
    </Modal>

    <!-- 从已有工具快照生成弹窗 -->
    <Modal :open="snapOpen" title="从已有 AI 工具快照生成场景套件" width="520px" @close="snapOpen = false">
      <div class="form-group">
        <label class="form-label">源 AI 工具</label>
        <select v-model="snapForm.agentId" class="select">
          <option v-for="a in hub.agentsRuntime" :key="a.profile.id" :value="a.profile.id">
            {{ a.profile.name }}（MCP {{ a.profile.assigned_mcps.length }} / Skill {{ a.profile.assigned_skills.length }}）
          </option>
        </select>
      </div>
      <div class="form-row">
        <div class="form-group">
          <label class="form-label">新套件 ID</label>
          <input v-model="snapForm.presetId" class="input mono" placeholder="如 my-claude-pack" />
        </div>
        <div class="form-group">
          <label class="form-label">套件名称</label>
          <input v-model="snapForm.name" class="input" placeholder="如 Claude 主力开发包" />
        </div>
      </div>
      <div class="form-group">
        <label class="form-label">描述</label>
        <input v-model="snapForm.desc" class="input" placeholder="可选描述" />
      </div>
      <template #footer>
        <button class="btn" @click="snapOpen = false">取消</button>
        <button class="btn btn-primary" @click="createFromSnapshot">生成快照套件</button>
      </template>
    </Modal>

    <!-- 应用套件到目标工具弹窗 -->
    <Modal :open="applyOpen" :title="`应用套件「${applyTarget?.name || ''}」到 AI 工具`" width="620px" @close="applyOpen = false">
      <div class="form-group">
        <label class="form-label">应用模式</label>
        <select v-model="applyReplace" class="select">
          <option :value="true">独占切换（推荐：清空工具原有分配，仅挂载本套件，严格控制上下文 Token）</option>
          <option :value="false">追加挂载（保留工具原有分配，额外叠加本套件内容）</option>
        </select>
      </div>
      <div class="form-label" style="margin-bottom: 6px">选择目标工具</div>
      <div class="chip-grid">
        <label
          v-for="a in hub.agentsRuntime"
          :key="a.profile.id"
          class="pick-chip"
          :class="{ checked: applyAgents.includes(a.profile.id) }"
        >
          <input
            type="checkbox"
            :checked="applyAgents.includes(a.profile.id)"
            @change="toggleArr(applyAgents, a.profile.id)"
          />
          <span>{{ a.profile.name }}</span>
          <span v-if="a.installed" class="pill pill-emerald">已装</span>
        </label>
      </div>
      <template #footer>
        <button class="btn" @click="applyOpen = false">取消</button>
        <button class="btn" @click="doApply(false)">仅更新分配</button>
        <button class="btn btn-primary" @click="doApply(true)">应用并立即同步磁盘</button>
      </template>
    </Modal>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref } from "vue";
import Icon from "../components/Icon.vue";
import Modal from "../components/Modal.vue";
import { api } from "../ipc/api";
import { useHubStore } from "../stores/hub";
import type { CapabilityPreset } from "../types";

const hub = useHubStore();
const hubSkills = computed(() => hub.skills.filter((s) => s.in_hub));

function loadLabel(p: CapabilityPreset) {
  const score = p.mcp_ids.length * 3 + p.skill_ids.length;
  if (score <= 10) return "轻量低耗 Token";
  if (score <= 25) return "均衡负载";
  return "重度全能包";
}

function loadClass(p: CapabilityPreset) {
  const score = p.mcp_ids.length * 3 + p.skill_ids.length;
  if (score <= 10) return "pill-emerald";
  if (score <= 25) return "pill-cyan";
  return "pill-amber";
}

function toggleArr(arr: string[], id: string) {
  const i = arr.indexOf(id);
  if (i >= 0) arr.splice(i, 1);
  else arr.push(id);
}

const editorOpen = ref(false);
const editingNew = ref(true);
const form = reactive({
  id: "",
  name: "",
  description: "",
  color: "#5b7cff",
  mcp_ids: [] as string[],
  skill_ids: [] as string[],
  rule_id: "",
});

function openEditor(p?: CapabilityPreset) {
  if (p) {
    editingNew.value = false;
    form.id = p.id;
    form.name = p.name;
    form.description = p.description;
    form.color = p.color || "#5b7cff";
    form.mcp_ids = [...p.mcp_ids];
    form.skill_ids = [...p.skill_ids];
    form.rule_id = p.rule_id ?? "";
  } else {
    editingNew.value = true;
    form.id = "";
    form.name = "";
    form.description = "";
    form.color = "#5b7cff";
    form.mcp_ids = [];
    form.skill_ids = [];
    form.rule_id = "";
  }
  editorOpen.value = true;
}

async function savePreset() {
  if (!form.id.trim()) {
    hub.notify("请填写套件 ID", "warn");
    return;
  }
  try {
    await api.presetUpsert({
      id: form.id.trim(),
      name: form.name.trim() || form.id.trim(),
      description: form.description.trim(),
      color: form.color,
      mcp_ids: form.mcp_ids,
      skill_ids: form.skill_ids,
      rule_id: form.rule_id || null,
      tags: [],
      updated_at: "",
    });
    editorOpen.value = false;
    hub.notify("场景套件已保存", "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`保存失败：${String(e)}`, "error");
  }
}

async function removePreset(p: CapabilityPreset) {
  const ok = await hub.confirm(
    `确定删除场景套件「${p.name}」？此操作不会影响中央 MCP、Skills 或各工具当前已生效的配置。`,
    { title: "删除场景套件", confirmText: "确认删除", danger: true },
  );
  if (!ok) return;
  try {
    await api.presetDelete(p.id);
    hub.notify("已删除场景套件", "info");
    await hub.refresh();
  } catch (e) {
    hub.notify(`删除失败：${String(e)}`, "error");
  }
}

const snapOpen = ref(false);
const snapForm = reactive({
  agentId: "claude-code",
  presetId: "",
  name: "",
  desc: "",
});

async function createFromSnapshot() {
  if (!snapForm.presetId.trim()) {
    hub.notify("请填写新套件 ID", "warn");
    return;
  }
  try {
    await api.presetSnapshotAgent(
      snapForm.agentId,
      snapForm.presetId.trim(),
      snapForm.name.trim(),
      snapForm.desc.trim(),
    );
    snapOpen.value = false;
    snapForm.presetId = "";
    snapForm.name = "";
    snapForm.desc = "";
    hub.notify("已成功从工具配置快照生成套件", "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`快照失败：${String(e)}`, "error");
  }
}

const applyOpen = ref(false);
const applyTarget = ref<CapabilityPreset | null>(null);
const applyReplace = ref(true);
const applyAgents = ref<string[]>([]);

function openApply(p: CapabilityPreset) {
  applyTarget.value = p;
  applyReplace.value = true;
  applyAgents.value = [];
  applyOpen.value = true;
}

async function doApply(syncNow: boolean) {
  if (!applyTarget.value || applyAgents.value.length === 0) {
    hub.notify("请至少选择一个目标 AI 工具", "warn");
    return;
  }
  try {
    const res = await api.presetApply(
      applyTarget.value.id,
      applyAgents.value,
      applyReplace.value,
      syncNow,
    );
    applyOpen.value = false;
    if (syncNow) {
      hub.lastSyncSummary = res;
      hub.notify(`套件已应用并同步磁盘（成功 ${res.total_ok}，失败 ${res.total_errors}）`, res.total_errors ? "warn" : "success");
    } else {
      hub.markPendingSync();
      hub.notify("已更新目标工具分配列表", "success");
    }
    await hub.refresh();
  } catch (e) {
    hub.notify(`应用失败：${String(e)}`, "error");
  }
}
</script>

<style scoped>
.preset-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(330px, 1fr));
  gap: 12px;
}
.preset-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.pc-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
}
.pc-dot {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  flex-shrink: 0;
}
.pc-stats,
.pc-preview,
.pc-actions {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.pc-actions {
  margin-top: auto;
  padding-top: 4px;
}
.chip-grid {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
}
.pick-chip {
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
.pick-chip.checked {
  border-color: var(--accent);
  background: var(--bg-active);
}
</style>
