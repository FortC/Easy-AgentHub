<template>
  <div class="page">
    <div class="page-header">
      <div>
        <h1 class="page-title">Skills 中央仓库与软连接矩阵</h1>
        <p class="page-sub">
          所有 Skill 唯一真源保存在 <code>~/.easy-agenthub/skills/</code>，各 AI 工具通过免提权 NTFS Junction / Symlink 实时共享，一处修改全网生效。
        </p>
      </div>
      <div class="actions-row">
        <button
          v-if="trueDupCount > 0"
          class="btn btn-sm btn-success"
          :disabled="adoptingAll"
          @click="adoptCrossToolOnly"
        >
          <Icon name="link" :size="13" />
          <span>{{ adoptingAll ? "去重中…" : `仅合并跨工具重复 (${trueDupCount})` }}</span>
        </button>
        <button class="btn btn-sm" @click="hub.activeTab = 'cloud'">
          <Icon name="cloud" :size="13" /> 云端同步
        </button>
        <button class="btn btn-sm" @click="importFolder">
          <Icon name="folder" :size="13" /> 从本地导入目录
        </button>
        <button class="btn btn-sm btn-primary" @click="createOpen = true">
          <Icon name="plus" :size="13" /> 新建 Skill
        </button>
      </div>
    </div>

    <div class="filter-bar">
      <div class="actions-row">
        <input
          v-model="search"
          class="input"
          style="width: 240px"
          placeholder="搜索 Skill 名称或描述…"
        />
        <select v-model="agentFilter" class="select" style="width: 190px">
          <option value="">全部 AI 工具来源</option>
          <option v-for="a in hub.agentsRuntime.filter((x) => x.installed)" :key="a.profile.id" :value="a.profile.id">
            仅看 {{ a.profile.name }}
          </option>
        </select>
        <div class="seg-tabs">
          <button class="seg-tab" :class="{ active: viewMode === 'card' }" @click="viewMode = 'card'">
            卡片
          </button>
          <button class="seg-tab" :class="{ active: viewMode === 'list' }" @click="viewMode = 'list'">
            紧凑列表
          </button>
        </div>
      </div>

      <div class="seg-tabs">
        <button class="seg-tab" :class="{ active: filter === 'all' }" @click="filter = 'all'">
          全部 ({{ hub.skills.length }})
        </button>
        <button class="seg-tab" :class="{ active: filter === 'hub' }" @click="filter = 'hub'">
          中央已纳管 ({{ hubCount }})
        </button>
        <button class="seg-tab" :class="{ active: filter === 'true_dup' }" @click="filter = 'true_dup'">
          跨工具重复 ({{ trueDupCount }})
        </button>
        <button class="seg-tab" :class="{ active: filter === 'dup' }" @click="filter = 'dup'">
          未纳管 ({{ unmanagedCount }})
        </button>
      </div>
    </div>

    <!-- 批量多选工具栏 -->
    <div v-if="selectedIds.length > 0" class="batch-bar">
      <div class="actions-row">
        <strong>已勾选 {{ selectedIds.length }} 个 Skill</strong>
        <button class="btn btn-xs" @click="selectAllFiltered">全选当前筛选 ({{ filteredSkills.length }})</button>
        <button class="btn btn-xs" @click="selectedIds = []">清空勾选</button>
      </div>
      <div class="actions-row">
        <button class="btn btn-xs btn-success" :disabled="batchBusy" @click="batchAdoptSelected">
          <Icon name="link" :size="12" /> {{ batchBusy ? "处理中…" : "批量纳管并转软连" }}
        </button>
        <button class="btn btn-xs btn-primary" @click="openPackPresetModal">
          <Icon name="layers" :size="12" /> 打包为场景套件
        </button>
      </div>
    </div>

    <div v-if="filteredSkills.length === 0" class="empty-state">
      <h4>暂无匹配的 Skill</h4>
      <p>可点击右上角新建空白 Skill、导入本地目录，或切换到「全部」查看本机发现的 Skill。</p>
    </div>

    <!-- 卡片视图 -->
    <div v-else-if="viewMode === 'card'" class="skill-grid">
      <div
        v-for="s in filteredSkills"
        :key="s.id"
        class="card skill-card"
        :class="{ 'is-selected': selectedIds.includes(s.id) }"
      >
        <div class="sk-head">
          <div class="sk-title-wrap">
            <input
              type="checkbox"
              :checked="selectedIds.includes(s.id)"
              title="勾选用于批量纳管或打包为场景套件"
              @change="toggleSelect(s.id)"
            />
            <strong class="mono sk-id">{{ s.id }}</strong>
            <span v-if="s.in_hub" class="pill pill-violet">中央真源</span>
            <span v-else class="pill pill-amber">未纳管</span>
            <span v-if="s.duplicate_copies.length >= 2" class="pill pill-rose">
              重复 {{ s.duplicate_copies.length }} 份
            </span>
          </div>
          <span class="faint mono" style="font-size: 11px">
            {{ s.file_count }} 文件 · {{ formatBytes(s.size_bytes) }}
          </span>
        </div>

        <p class="sk-desc">{{ s.description || "无 SKILL.md 描述" }}</p>

        <div class="sk-deps">
          <span v-if="s.deployments.length === 0" class="faint" style="font-size: 11.5px">尚未软连到任何工具</span>
          <span
            v-for="d in s.deployments"
            :key="`${d.agent_id}-${d.target_path}`"
            class="pill"
            :class="depClass(d.state)"
            :title="d.points_to ? `指向: ${d.points_to}` : d.target_path"
          >
            {{ d.agent_name }} · {{ depText(d.state) }}
          </span>
        </div>

        <div class="sk-actions">
          <button
            v-if="!s.in_hub || s.duplicate_copies.length > 0"
            class="btn btn-xs btn-success"
            @click="adoptOne(s.id)"
          >
            <Icon name="link" :size="12" /> 纳管转软连
          </button>
          <button
            v-if="s.in_hub"
            class="btn btn-xs btn-primary"
            @click="openLinkMatrix(s)"
          >
            <Icon name="bot" :size="12" /> 软连分发
          </button>
          <button
            v-if="s.in_hub"
            class="btn btn-xs"
            @click="openDocEditor(s)"
          >
            <Icon name="edit" :size="12" /> 编辑
          </button>
          <button
            v-if="s.in_hub"
            class="btn btn-xs"
            title="打开中央目录"
            @click="api.openPath(s.hub_path)"
          >
            <Icon name="folder" :size="12" />
          </button>
          <button
            v-if="s.in_hub"
            class="btn btn-xs btn-danger"
            title="从中央仓库删除并清理所有软连接"
            @click="deleteHubSkill(s.id)"
          >
            <Icon name="trash" :size="12" />
          </button>
        </div>
      </div>
    </div>

    <!-- 紧凑列表视图（适合浏览 100+ Skills） -->
    <div v-else class="card list-table-wrap" style="padding: 0">
      <div
        v-for="s in filteredSkills"
        :key="s.id"
        class="list-row"
        :class="{ 'is-selected': selectedIds.includes(s.id) }"
      >
        <input
          type="checkbox"
          :checked="selectedIds.includes(s.id)"
          @change="toggleSelect(s.id)"
        />
        <div class="lr-main">
          <div class="lr-top">
            <strong class="mono">{{ s.id }}</strong>
            <span v-if="s.in_hub" class="pill pill-violet">中央</span>
            <span v-else class="pill pill-amber">本地</span>
            <span v-if="s.duplicate_copies.length >= 2" class="pill pill-rose">
              重复 {{ s.duplicate_copies.length }} 份
            </span>
            <span
              v-for="d in s.deployments.slice(0, 4)"
              :key="`${d.agent_id}-${d.target_path}`"
              class="pill"
              :class="depClass(d.state)"
            >
              {{ d.agent_name }}
            </span>
          </div>
          <div class="faint truncate" style="font-size: 11.5px">{{ s.description || "—" }}</div>
        </div>
        <div class="actions-row" style="flex-shrink: 0">
          <button
            v-if="!s.in_hub || s.duplicate_copies.length > 0"
            class="btn btn-xs btn-success"
            @click="adoptOne(s.id)"
          >
            纳管软连
          </button>
          <button v-if="s.in_hub" class="btn btn-xs btn-primary" @click="openLinkMatrix(s)">
            软连
          </button>
          <button v-if="s.in_hub" class="btn btn-xs" @click="openDocEditor(s)">
            编辑
          </button>
          <button v-if="s.in_hub" class="btn btn-xs btn-danger" @click="deleteHubSkill(s.id)">
            <Icon name="trash" :size="12" />
          </button>
        </div>
      </div>
    </div>

    <!-- 新建空白 Skill 弹窗 -->
    <Modal :open="createOpen" title="在中央仓库新建共享 Skill" @close="createOpen = false">
      <div class="form-group">
        <label class="form-label">Skill 标识名（目录名，如 git-commit-helper）</label>
        <input v-model="createForm.id" class="input mono" placeholder="my-shared-skill" />
      </div>
      <div class="form-group">
        <label class="form-label">一句话用途说明</label>
        <input v-model="createForm.desc" class="input" placeholder="描述该 Skill 触发场景与核心能力" />
      </div>
      <template #footer>
        <button class="btn" @click="createOpen = false">取消</button>
        <button class="btn btn-primary" @click="createSkill">创建并生成 SKILL.md</button>
      </template>
    </Modal>

    <!-- 批量打包为场景套件弹窗 -->
    <Modal :open="packOpen" :title="`将已选 ${selectedIds.length} 个 Skill 打包为场景套件`" width="500px" @close="packOpen = false">
      <div class="form-row">
        <div class="form-group">
          <label class="form-label">套件 ID</label>
          <input v-model="packForm.id" class="input mono" placeholder="如 daily-skills" />
        </div>
        <div class="form-group">
          <label class="form-label">套件名称</label>
          <input v-model="packForm.name" class="input" placeholder="如 日常核心 Skill 包" />
        </div>
      </div>
      <div class="form-group">
        <label class="form-label">说明</label>
        <input v-model="packForm.desc" class="input" placeholder="可选描述" />
      </div>
      <p class="faint" style="margin: 0; font-size: 12px">
        提示：若选中项中含尚未纳管的本地副本，将自动先纳管到中央仓库并转为软连接。
      </p>
      <template #footer>
        <button class="btn" @click="packOpen = false">取消</button>
        <button class="btn btn-primary" @click="confirmPackPreset">确认生成场景套件</button>
      </template>
    </Modal>

    <!-- SKILL.md 实时编辑器（支持 Ctrl+S 快捷保存） -->
    <Modal :open="docOpen" :title="`编辑中央 Skill：${docSkillId}/SKILL.md`" width="820px" @close="docOpen = false">
      <div class="faint" style="font-size: 11.5px; margin-bottom: 8px">
        包含文件：{{ docFiles.join(" · ") || "SKILL.md" }}（按 <code>Ctrl+S</code> 保存，所有软连工具立即生效）
      </div>
      <textarea
        v-model="docContent"
        class="textarea"
        rows="18"
        @keydown.ctrl.s.prevent="saveDoc"
        @keydown.meta.s.prevent="saveDoc"
      />
      <template #footer>
        <button class="btn" @click="docOpen = false">关闭</button>
        <button class="btn btn-primary" @click="saveDoc">保存 SKILL.md (Ctrl+S)</button>
      </template>
    </Modal>

    <!-- 多工具软连接矩阵弹窗 -->
    <Modal :open="matrixOpen" :title="`软连接分发 Skill「${matrixSkill?.id || ''}」`" width="620px" @close="matrixOpen = false">
      <p class="muted" style="margin: 0 0 12px; font-size: 12.5px">
        勾选目标工具并点击「立即建立软连接」，Windows 默认采用免提权 NTFS Junction，绝不产生多份冗余副本。
      </p>
      <div class="matrix-grid">
        <label
          v-for="a in hub.agentsRuntime.filter((x) => x.profile.skills_dir)"
          :key="a.profile.id"
          class="matrix-item"
          :class="{ checked: matrixSelection.includes(a.profile.id) }"
        >
          <input
            type="checkbox"
            :checked="matrixSelection.includes(a.profile.id)"
            @change="toggleMatrixAgent(a.profile.id)"
          />
          <span class="m-badge" :style="{ background: a.profile.color }">{{ a.profile.badge }}</span>
          <span class="truncate" style="flex: 1; min-width: 0">{{ a.profile.name }}</span>
          <span v-if="a.installed" class="pill pill-emerald">已装</span>
        </label>
      </div>
      <template #footer>
        <button class="btn" @click="selectAllInstalled">全选已安装工具</button>
        <button class="btn" @click="saveMatrix(false)">仅保存勾选</button>
        <button class="btn btn-primary" @click="saveMatrix(true)">立即建立软连接</button>
      </template>
    </Modal>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import Icon from "../components/Icon.vue";
import Modal from "../components/Modal.vue";
import { api, formatBytes } from "../ipc/api";
import { useHubStore } from "../stores/hub";
import type { SkillInfo } from "../types";

const hub = useHubStore();
const search = ref("");
const agentFilter = ref("");
const filter = ref<"all" | "hub" | "true_dup" | "dup">("all");
const viewMode = ref<"card" | "list">("card");
const adoptingAll = ref(false);
const batchBusy = ref(false);
const selectedIds = ref<string[]>([]);

const hubCount = computed(() => hub.skills.filter((s) => s.in_hub).length);
const trueDupCount = computed(
  () => hub.skills.filter((s) => s.duplicate_copies.length >= 2).length,
);
const unmanagedCount = computed(
  () => hub.skills.filter((s) => !s.in_hub || s.duplicate_copies.length > 0).length,
);

const filteredSkills = computed(() => {
  const q = search.value.trim().toLowerCase();
  const af = agentFilter.value;
  return hub.skills
    .filter((s) => {
      if (filter.value === "hub") return s.in_hub;
      if (filter.value === "true_dup") return s.duplicate_copies.length >= 2;
      if (filter.value === "dup") return !s.in_hub || s.duplicate_copies.length > 0;
      return true;
    })
    .filter((s) =>
      !af ? true : s.deployments.some((d) => d.agent_id === af),
    )
    .filter((s) =>
      !q
        ? true
        : s.id.toLowerCase().includes(q) ||
          s.name.toLowerCase().includes(q) ||
          s.description.toLowerCase().includes(q),
    );
});

function toggleSelect(id: string) {
  const i = selectedIds.value.indexOf(id);
  if (i >= 0) selectedIds.value.splice(i, 1);
  else selectedIds.value.push(id);
}

function selectAllFiltered() {
  selectedIds.value = filteredSkills.value.map((s) => s.id);
}

function depText(state: string) {
  const m: Record<string, string> = {
    junction: "Junction",
    symlink: "Symlink",
    local_copy: "本地副本",
    broken: "已失效",
    conflict: "冲突",
  };
  return m[state] ?? state;
}

function depClass(state: string) {
  if (state === "junction" || state === "symlink") return "pill-emerald";
  if (state === "local_copy") return "pill-amber";
  if (state === "broken" || state === "conflict") return "pill-rose";
  return "";
}

async function adoptOne(skillId: string) {
  try {
    await api.skillAdopt(skillId);
    hub.notify(`Skill「${skillId}」已收归中央库并转为软连接`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`纳管失败：${String(e)}`, "error");
  }
}

async function adoptCrossToolOnly() {
  adoptingAll.value = true;
  try {
    const logs = await api.skillAdoptAllDuplicates(true);
    const ok = logs.filter((l) => l.status === "ok").length;
    hub.notify(`已合并全部跨工具重复副本，共处理 ${ok} 项（已自动备份）`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`合并失败：${String(e)}`, "error");
  } finally {
    adoptingAll.value = false;
  }
}

async function batchAdoptSelected() {
  if (selectedIds.value.length === 0) return;
  batchBusy.value = true;
  try {
    const logs = await api.skillAdoptBatch([...selectedIds.value]);
    const ok = logs.filter((l) => l.status === "ok").length;
    selectedIds.value = [];
    hub.notify(`批量纳管完成：执行 ${ok} 项软连接替换（原副本已自动备份）`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`批量纳管失败：${String(e)}`, "error");
  } finally {
    batchBusy.value = false;
  }
}

const packOpen = ref(false);
const packForm = reactive({ id: "", name: "", desc: "" });

function openPackPresetModal() {
  packForm.id = `pack-${Date.now().toString().slice(-4)}`;
  packForm.name = "自定义 Skill 场景包";
  packForm.desc = `由 ${selectedIds.value.length} 个精选 Skill 打包生成`;
  packOpen.value = true;
}

async function confirmPackPreset() {
  if (!packForm.id.trim()) {
    hub.notify("请填写套件 ID", "warn");
    return;
  }
  try {
    // 若有尚未纳管的项，先自动纳管为中央真源
    const needAdopt = selectedIds.value.filter(
      (id) => !hub.skills.find((s) => s.id === id)?.in_hub,
    );
    if (needAdopt.length > 0) {
      await api.skillAdoptBatch(needAdopt);
    }
    await api.presetUpsert({
      id: packForm.id.trim(),
      name: packForm.name.trim() || packForm.id.trim(),
      description: packForm.desc.trim(),
      color: "#10b981",
      mcp_ids: [],
      skill_ids: [...selectedIds.value],
      rule_id: null,
      tags: [],
      updated_at: "",
    });
    packOpen.value = false;
    selectedIds.value = [];
    hub.notify("场景套件已创建，可前往「场景能力套件」一键应用到任意工具", "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`打包失败：${String(e)}`, "error");
  }
}

async function importFolder() {
  try {
    const picked = await openDialog({ directory: true, multiple: false, title: "选择要导入的 Skill 文件夹" });
    if (!picked || typeof picked !== "string") return;
    const id = await api.skillImportFolder(picked);
    hub.notify(`已导入 Skill「${id}」至中央库`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`导入失败：${String(e)}`, "error");
  }
}

const createOpen = ref(false);
const createForm = reactive({ id: "", desc: "" });

async function createSkill() {
  if (!createForm.id.trim()) {
    hub.notify("请填写 Skill 标识名", "warn");
    return;
  }
  try {
    await api.skillCreate(createForm.id.trim(), createForm.desc.trim());
    createOpen.value = false;
    createForm.id = "";
    createForm.desc = "";
    hub.notify("空白 Skill 创建成功", "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`创建失败：${String(e)}`, "error");
  }
}

const docOpen = ref(false);
const docSkillId = ref("");
const docContent = ref("");
const docFiles = ref<string[]>([]);

async function openDocEditor(s: SkillInfo) {
  try {
    const res = await api.skillReadDoc(s.id);
    docSkillId.value = s.id;
    docContent.value = res.content;
    docFiles.value = res.files;
    docOpen.value = true;
  } catch (e) {
    hub.notify(`读取 SKILL.md 失败：${String(e)}`, "error");
  }
}

async function saveDoc() {
  try {
    await api.skillSaveDoc(docSkillId.value, docContent.value);
    docOpen.value = false;
    hub.notify("SKILL.md 已保存，所有软连工具立即同步生效", "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`保存失败：${String(e)}`, "error");
  }
}

async function deleteHubSkill(id: string) {
  const ok = await hub.confirm(
    `确定从中央仓库删除 Skill「${id}」？\n将同步移除所有工具中指向该 Skill 的软连接，中央真源目录将被删除且不可撤销。`,
    { title: "删除中央 Skill", confirmText: "确认删除", danger: true },
  );
  if (!ok) return;
  try {
    await api.skillDeleteFromHub(id);
    hub.notify(`已删除中央 Skill「${id}」并清理关联软连接`, "info");
    await hub.refresh();
  } catch (e) {
    hub.notify(`删除失败：${String(e)}`, "error");
  }
}

const matrixOpen = ref(false);
const matrixSkill = ref<SkillInfo | null>(null);
const matrixSelection = ref<string[]>([]);

function openLinkMatrix(s: SkillInfo) {
  matrixSkill.value = s;
  matrixSelection.value = hub.state.agents
    .filter((a) => a.assigned_skills.includes(s.id))
    .map((a) => a.id);
  matrixOpen.value = true;
}

function toggleMatrixAgent(aid: string) {
  const idx = matrixSelection.value.indexOf(aid);
  if (idx >= 0) matrixSelection.value.splice(idx, 1);
  else matrixSelection.value.push(aid);
}

function selectAllInstalled() {
  matrixSelection.value = hub.agentsRuntime
    .filter((a) => a.installed && a.profile.skills_dir)
    .map((a) => a.profile.id);
}

async function saveMatrix(syncNow: boolean) {
  if (!matrixSkill.value) return;
  try {
    const res = await api.skillAssignMatrix(
      matrixSkill.value.id,
      matrixSelection.value,
      syncNow,
    );
    matrixOpen.value = false;
    if (syncNow) {
      hub.lastSyncSummary = res;
      hub.notify(
        `软连接同步完成：成功 ${res.total_ok} 项，失败 ${res.total_errors} 项`,
        res.total_errors ? "warn" : "success",
      );
    } else {
      hub.markPendingSync();
      hub.notify("软连接分配已保存", "success");
    }
    await hub.refresh();
  } catch (e) {
    hub.notify(`操作失败：${String(e)}`, "error");
  }
}
</script>

<style scoped>
.filter-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 14px;
}
.batch-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px 12px;
  padding: 10px 14px;
  margin-bottom: 14px;
  border-radius: var(--radius-s);
  background: var(--bg-active);
  border: 1px solid rgba(91, 124, 255, 0.4);
}
.skill-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(330px, 1fr));
  gap: 12px;
}
.skill-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.skill-card.is-selected {
  border-color: var(--accent);
  background: var(--bg-active);
}
.sk-head {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 8px;
}
.sk-head > span:last-child {
  flex-shrink: 0;
  white-space: nowrap;
  margin-top: 2px;
}
.sk-title-wrap {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  min-width: 0;
}
.sk-id {
  font-size: 14px;
}
.sk-desc {
  margin: 0;
  font-size: 12.5px;
  color: var(--text-2);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  min-height: 36px;
}
.sk-deps {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}
.sk-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  margin-top: auto;
  padding-top: 4px;
}
.list-table-wrap {
  overflow: hidden;
}
.list-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 9px 14px;
  border-bottom: 1px solid var(--border);
}
.list-row:last-child {
  border-bottom: none;
}
.list-row.is-selected {
  background: var(--bg-active);
}
.lr-main {
  flex: 1;
  min-width: 0;
}
.lr-top {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.matrix-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.matrix-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border-radius: var(--radius-s);
  border: 1px solid var(--border);
  background: var(--bg-elevated);
  cursor: pointer;
  min-width: 0;
}
.matrix-item.checked {
  border-color: var(--accent);
  background: var(--bg-active);
}
.m-badge {
  width: 24px;
  height: 24px;
  border-radius: 5px;
  color: #fff;
  font-size: 10px;
  font-weight: 700;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
</style>
