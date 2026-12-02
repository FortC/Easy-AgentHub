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
          v-if="duplicateCount > 0"
          class="btn btn-sm btn-success"
          :disabled="adoptingAll"
          @click="adoptAll"
        >
          <Icon name="link" :size="13" />
          <span>{{ adoptingAll ? "去重中…" : `一键纳管全部副本 (${duplicateCount})` }}</span>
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
          style="width: 260px"
          placeholder="搜索 Skill 名称或描述…"
        />
        <select v-model="agentFilter" class="select" style="width: 200px">
          <option value="">全部 AI 工具来源</option>
          <option v-for="a in hub.agentsRuntime.filter((x) => x.installed)" :key="a.profile.id" :value="a.profile.id">
            仅看 {{ a.profile.name }}
          </option>
        </select>
      </div>
      <div class="seg-tabs">
        <button class="seg-tab" :class="{ active: filter === 'all' }" @click="filter = 'all'">
          全部 ({{ hub.skills.length }})
        </button>
        <button class="seg-tab" :class="{ active: filter === 'hub' }" @click="filter = 'hub'">
          中央已纳管 ({{ hubCount }})
        </button>
        <button class="seg-tab" :class="{ active: filter === 'dup' }" @click="filter = 'dup'">
          待纳管 / 重复 ({{ duplicateCount }})
        </button>
      </div>
    </div>

    <div v-if="filteredSkills.length === 0" class="empty-state">
      <h4>暂无匹配的 Skill</h4>
      <p>可点击右上角新建空白 Skill、导入本地目录，或切换到「全部」查看本机发现的 Skill。</p>
    </div>

    <div v-else class="skill-grid">
      <div v-for="s in filteredSkills" :key="s.id" class="card skill-card">
        <div class="sk-head">
          <div class="sk-title-wrap">
            <strong class="mono sk-id">{{ s.id }}</strong>
            <span v-if="s.in_hub" class="pill pill-violet">中央真源</span>
            <span v-else class="pill pill-amber">未纳管</span>
            <span v-if="s.duplicate_copies.length >= 2" class="pill pill-rose">
              重复 {{ s.duplicate_copies.length }} 份副本
            </span>
          </div>
          <span class="faint mono" style="font-size: 11px">
            {{ s.file_count }} 文件 · {{ formatBytes(s.size_bytes) }}
          </span>
        </div>

        <p class="sk-desc">{{ s.description || "无 SKILL.md 描述" }}</p>

        <!-- 部署状态标签 -->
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
            <Icon name="link" :size="12" /> 一键纳管转软连
          </button>
          <button
            v-if="s.in_hub"
            class="btn btn-xs btn-primary"
            @click="openLinkMatrix(s)"
          >
            <Icon name="bot" :size="12" /> 软连分发矩阵
          </button>
          <button
            v-if="s.in_hub"
            class="btn btn-xs"
            @click="openDocEditor(s)"
          >
            <Icon name="edit" :size="12" /> 编辑 SKILL.md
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

    <!-- SKILL.md 实时编辑器 -->
    <Modal :open="docOpen" :title="`编辑中央 Skill：${docSkillId}/SKILL.md`" width="820px" @close="docOpen = false">
      <div class="faint" style="font-size: 11.5px; margin-bottom: 8px">
        包含文件：{{ docFiles.join(" · ") || "SKILL.md" }}（保存后所有软连此 Skill 的 Agent 立即生效）
      </div>
      <textarea v-model="docContent" class="textarea" rows="18" />
      <template #footer>
        <button class="btn" @click="docOpen = false">关闭</button>
        <button class="btn btn-primary" @click="saveDoc">保存 SKILL.md</button>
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
          <span style="flex: 1">{{ a.profile.name }}</span>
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
const filter = ref<"all" | "hub" | "dup">("all");
const adoptingAll = ref(false);

const hubCount = computed(() => hub.skills.filter((s) => s.in_hub).length);
const duplicateCount = computed(
  () => hub.skills.filter((s) => !s.in_hub || s.duplicate_copies.length > 0).length,
);

const filteredSkills = computed(() => {
  const q = search.value.trim().toLowerCase();
  const af = agentFilter.value;
  return hub.skills
    .filter((s) => {
      if (filter.value === "hub") return s.in_hub;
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

async function adoptAll() {
  adoptingAll.value = true;
  try {
    const logs = await api.skillAdoptAllDuplicates();
    const ok = logs.filter((l) => l.status === "ok").length;
    hub.notify(`全部副本纳管完成，共处理 ${ok} 项（已自动备份原目录）`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`批量纳管失败：${String(e)}`, "error");
  } finally {
    adoptingAll.value = false;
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
  margin-bottom: 16px;
}
.skill-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
  gap: 12px;
}
.skill-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.sk-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.sk-title-wrap {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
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
.matrix-grid {
  display: grid;
  grid-template-columns: 1fr 1fr;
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
