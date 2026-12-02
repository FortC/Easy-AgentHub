<template>
  <div class="page">
    <div class="page-header">
      <div>
        <h1 class="page-title">项目级能力挂载 (Project Mounts)</h1>
        <p class="page-sub">
          为单个代码仓库按需软连项目专属 Skills（<code>.claude/skills</code>、<code>.codex/skills</code>、<code>.gemini/skills</code>）并合并生成项目根 <code>.mcp.json</code>，绝不污染全局环境。
        </p>
      </div>
      <div class="actions-row">
        <button class="btn btn-sm btn-primary" @click="openEditor()">
          <Icon name="plus" :size="13" /> 添加项目挂载
        </button>
      </div>
    </div>

    <div v-if="hub.projectMountsRuntime.length === 0" class="empty-state">
      <h4>尚未配置项目级能力挂载</h4>
      <p>
        例如：企业业务仓库仅挂载公司框架类 Skills，个人开源项目仅挂载发布与前端类 Skills，换项目切分支互不干扰。
      </p>
      <button class="btn btn-sm btn-primary" @click="openEditor()">选择代码仓库目录</button>
    </div>

    <div v-else class="pm-grid">
      <div v-for="st in hub.projectMountsRuntime" :key="st.mount.id" class="card pm-card">
        <div class="pm-top">
          <div style="min-width: 0">
            <div style="display: flex; align-items: center; gap: 7px">
              <strong>{{ st.mount.name }}</strong>
              <span class="pill" :class="st.dir_exists ? 'pill-emerald' : 'pill-rose'">
                {{ st.dir_exists ? "目录就绪" : "目录缺失" }}
              </span>
              <span v-if="st.mcp_json_exists" class="pill pill-cyan">.mcp.json</span>
            </div>
            <div class="mono faint truncate" style="font-size: 11.5px; margin-top: 2px" :title="st.mount.project_dir">
              {{ st.mount.project_dir }}
            </div>
          </div>
          <button class="btn btn-xs" title="打开项目目录" @click="api.openPath(st.mount.project_dir)">
            <Icon name="folder" :size="12" />
          </button>
        </div>

        <div class="pm-meta">
          <span class="pill pill-cyan">MCP × {{ st.mount.mcp_ids.length }}</span>
          <span class="pill pill-violet">计划 Skill × {{ st.mount.skill_ids.length }}</span>
          <span class="pill pill-emerald">已生效软连 × {{ st.linked_skills_count }}</span>
          <span v-if="st.broken_links_count > 0" class="pill pill-rose">失效 × {{ st.broken_links_count }}</span>
        </div>

        <div class="faint mono" style="font-size: 11px">
          目标子目录：{{ st.mount.skill_targets.join(" · ") }}
        </div>

        <div class="pm-actions">
          <button class="btn btn-xs btn-primary" @click="syncProject(st.mount.id, st.mount.name)">
            <Icon name="zap" :size="12" /> 立即挂载 / 同步
          </button>
          <button class="btn btn-xs" @click="openEditor(st.mount)">
            <Icon name="edit" :size="12" /> 配置
          </button>
          <button class="btn btn-xs" @click="unmountProject(st.mount.id, st.mount.name)">
            卸载软连
          </button>
          <button class="btn btn-xs btn-danger" @click="deleteProject(st.mount)">
            <Icon name="trash" :size="12" />
          </button>
        </div>
      </div>
    </div>

    <!-- 新建/编辑项目挂载弹窗 -->
    <Modal :open="editorOpen" :title="editingNew ? '新增项目级能力挂载' : `编辑项目挂载：${form.name}`" width="740px" @close="editorOpen = false">
      <div class="form-group">
        <label class="form-label">项目代码仓库目录</label>
        <div style="display: flex; align-items: center; gap: 6px">
          <input v-model="form.project_dir" class="input mono" placeholder="如 E:\projects\my-service" />
          <button class="btn" @click="pickDir">选择目录</button>
        </div>
      </div>

      <div class="form-row">
        <div class="form-group">
          <label class="form-label">项目名称</label>
          <input v-model="form.name" class="input" placeholder="留空自动取目录名" />
        </div>
        <div class="form-group">
          <label class="form-label">从场景套件快速填充（可选）</label>
          <select class="select" @change="fillFromPreset">
            <option value="">手动勾选 MCP 与 Skills…</option>
            <option v-for="p in hub.state.presets" :key="p.id" :value="p.id">
              {{ p.name }} (MCP {{ p.mcp_ids.length }} / Skill {{ p.skill_ids.length }})
            </option>
          </select>
        </div>
      </div>

      <div class="form-group">
        <label class="form-label">项目内 Skills 软连接目标子目录</label>
        <div class="chip-grid">
          <label
            v-for="t in TARGET_OPTIONS"
            :key="t"
            class="pick-chip"
            :class="{ checked: form.skill_targets.includes(t) }"
          >
            <input type="checkbox" :checked="form.skill_targets.includes(t)" @change="toggleArr(form.skill_targets, t)" />
            <span class="mono">{{ t }}</span>
          </label>
        </div>
      </div>

      <div class="toggle-row" style="margin-bottom: 12px">
        <span>同步在项目根目录生成/合并 <code>.mcp.json</code></span>
        <label class="switch">
          <input v-model="form.write_mcp_json" type="checkbox" />
          <span class="switch-track" />
        </label>
      </div>

      <div class="form-group">
        <label class="form-label">挂载项目级 MCP（已选 {{ form.mcp_ids.length }}）</label>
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

      <div class="form-group">
        <label class="form-label">挂载项目级 Skills（已选 {{ form.skill_ids.length }}）</label>
        <div class="chip-grid" style="max-height: 180px; overflow-y: auto">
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
        <button class="btn btn-primary" @click="saveAndOptionallyMount(true)">保存并立即挂载</button>
      </template>
    </Modal>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import Icon from "../components/Icon.vue";
import Modal from "../components/Modal.vue";
import { api } from "../ipc/api";
import { useHubStore } from "../stores/hub";
import type { ProjectMount } from "../types";

const TARGET_OPTIONS = [
  ".claude/skills",
  ".codex/skills",
  ".gemini/skills",
  ".cursor/skills",
  ".agents/skills",
];

const hub = useHubStore();
const hubSkills = computed(() => hub.skills.filter((s) => s.in_hub));

const editorOpen = ref(false);
const editingNew = ref(true);
const form = reactive({
  id: "",
  name: "",
  project_dir: "",
  mcp_ids: [] as string[],
  skill_ids: [] as string[],
  skill_targets: [".claude/skills", ".codex/skills", ".gemini/skills"] as string[],
  write_mcp_json: true,
  preset_id: null as string | null,
});

function toggleArr(arr: string[], id: string) {
  const i = arr.indexOf(id);
  if (i >= 0) arr.splice(i, 1);
  else arr.push(id);
}

function openEditor(m?: ProjectMount) {
  if (m) {
    editingNew.value = false;
    form.id = m.id;
    form.name = m.name;
    form.project_dir = m.project_dir;
    form.mcp_ids = [...m.mcp_ids];
    form.skill_ids = [...m.skill_ids];
    form.skill_targets = [...m.skill_targets];
    form.write_mcp_json = m.write_mcp_json;
    form.preset_id = m.preset_id;
  } else {
    editingNew.value = true;
    form.id = "";
    form.name = "";
    form.project_dir = "";
    form.mcp_ids = [];
    form.skill_ids = [];
    form.skill_targets = [".claude/skills", ".codex/skills", ".gemini/skills"];
    form.write_mcp_json = true;
    form.preset_id = null;
  }
  editorOpen.value = true;
}

async function pickDir() {
  try {
    const picked = await openDialog({ directory: true, multiple: false, title: "选择代码仓库目录" });
    if (typeof picked === "string") {
      form.project_dir = picked;
      const segs = picked.replace(/\\/g, "/").split("/").filter(Boolean);
      const last = segs[segs.length - 1] || "project";
      if (!form.name.trim()) form.name = last;
      if (!form.id.trim()) {
        form.id = last.replace(/[^a-zA-Z0-9_-]/g, "-").toLowerCase() || `proj-${Date.now().toString().slice(-4)}`;
      }
    }
  } catch {
    /* 忽略 */
  }
}

function fillFromPreset(e: Event) {
  const pid = (e.target as HTMLSelectElement).value;
  if (!pid) return;
  const p = hub.state.presets.find((x) => x.id === pid);
  if (!p) return;
  form.preset_id = p.id;
  form.mcp_ids = [...p.mcp_ids];
  form.skill_ids = [...p.skill_ids];
}

async function saveAndOptionallyMount(syncNow: boolean) {
  if (!form.project_dir.trim()) {
    hub.notify("请选择项目目录", "warn");
    return;
  }
  const slug =
    form.id.trim() ||
    form.project_dir
      .replace(/\\/g, "/")
      .split("/")
      .filter(Boolean)
      .pop()
      ?.replace(/[^a-zA-Z0-9_-]/g, "-")
      .toLowerCase() ||
    `proj-${Date.now().toString().slice(-4)}`;

  try {
    const saved = await api.projectMountUpsert({
      id: slug,
      name: form.name.trim() || slug,
      project_dir: form.project_dir.trim(),
      mcp_ids: form.mcp_ids,
      skill_ids: form.skill_ids,
      skill_targets: form.skill_targets,
      write_mcp_json: form.write_mcp_json,
      preset_id: form.preset_id,
      last_mounted_at: null,
    });
    editorOpen.value = false;
    if (syncNow) {
      const res = await api.projectMountSync(saved.id);
      hub.notify(`项目「${saved.name}」挂载完成（成功 ${res.total_ok}，失败 ${res.total_errors}）`, res.total_errors ? "warn" : "success");
    } else {
      hub.notify("项目挂载配置已保存", "success");
    }
    await hub.refresh();
  } catch (e) {
    hub.notify(`保存失败：${String(e)}`, "error");
  }
}

async function syncProject(id: string, name: string) {
  try {
    const res = await api.projectMountSync(id);
    hub.notify(`项目「${name}」同步完成（成功 ${res.total_ok}，跳过 ${res.total_skipped}）`, res.total_errors ? "warn" : "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`挂载失败：${String(e)}`, "error");
  }
}

async function unmountProject(id: string, name: string) {
  const ok = await hub.confirm(
    `确定卸载项目「${name}」中所有指向中央仓库的 Skill 软连接？\n中央仓库真源与项目内原生非软连文件绝不会被删除。`,
    { title: "安全卸载项目软连接", confirmText: "确认卸载" },
  );
  if (!ok) return;
  try {
    const n = await api.projectMountUnmount(id);
    hub.notify(`已安全移除项目内 ${n} 条软连接`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`卸载失败：${String(e)}`, "error");
  }
}

async function deleteProject(m: ProjectMount) {
  const ok = await hub.confirm(
    `删除项目挂载记录「${m.name}」并同步清理项目内指向中央库的软连接？`,
    { title: "移除项目挂载", confirmText: "删除并清理软连", danger: true },
  );
  if (!ok) return;
  try {
    const n = await api.projectMountDelete(m.id, true);
    hub.notify(`已移除项目挂载并清理 ${n} 条软连接`, "info");
    await hub.refresh();
  } catch (e) {
    hub.notify(`删除失败：${String(e)}`, "error");
  }
}
</script>

<style scoped>
.pm-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(360px, 1fr));
  gap: 12px;
}
.pm-card {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.pm-top {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 10px;
}
.pm-top > div {
  flex: 1;
  min-width: 0;
}
.pm-meta,
.pm-actions,
.chip-grid {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.pm-actions {
  margin-top: auto;
  padding-top: 4px;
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
