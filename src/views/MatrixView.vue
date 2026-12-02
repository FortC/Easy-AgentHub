<template>
  <div class="page">
    <div class="page-header">
      <div>
        <h1 class="page-title">全局双向分发矩阵</h1>
        <p class="page-sub">
          在一张网格里直接管理所有 MCP 与中央 Skills 到各款 AI 工具的分配关系：点击单元格即时切换，点击表头快速全选或单列同步。
        </p>
      </div>
      <div class="actions-row">
        <div class="seg-tabs seg-tabs-sm">
          <button class="seg-tab" :class="{ active: mode === 'mcp' }" @click="mode = 'mcp'">
            MCP 矩阵 ({{ hub.state.mcps.length }})
          </button>
          <button class="seg-tab" :class="{ active: mode === 'skill' }" @click="mode = 'skill'">
            Skills 软连矩阵 ({{ hubSkills.length }})
          </button>
        </div>
        <label class="instant-pill" title="开启后点击网格内任意方块立即写入磁盘 / 建立软连接">
          <input
            type="checkbox"
            :checked="hub.settings.instant_sync"
            @change="hub.toggleInstantSync()"
          />
          <span>即时生效</span>
        </label>
        <button class="btn btn-sm" @click="onlyInstalled = !onlyInstalled">
          {{ onlyInstalled ? "仅已检测工具" : "显示全部工具" }}
        </button>
        <button class="btn btn-sm btn-primary" :disabled="hub.syncing" @click="hub.syncAll()">
          <Icon name="zap" :size="13" /> 一键同步全部变更
        </button>
      </div>
    </div>

    <div class="matrix-toolbar">
      <input
        v-model="search"
        class="input"
        style="max-width: 280px"
        :placeholder="mode === 'mcp' ? '筛选 MCP 名称…' : '筛选中央 Skill 名称…'"
      />
      <div class="legend">
        <span><i class="dot d-live" /> 已分配且磁盘生效</span>
        <span><i class="dot d-pending" /> 已勾选待同步</span>
        <span><i class="dot d-local" /> 磁盘本地副本（未纳管）</span>
        <span><i class="dot d-off" /> 未接入</span>
      </div>
    </div>

    <div v-if="rows.length === 0" class="empty-state">
      <h4>{{ mode === "mcp" ? "中央 MCP 仓库暂无服务" : "中央 Skills 仓库暂无技能" }}</h4>
      <p>
        {{
          mode === "mcp"
            ? "先前往「总览」扫描导入本机 MCP，或在「MCP 服务仓库」添加服务。"
            : "先前往「Skills 软连接」一键纳管本地 Skill 或新建共享 Skill。"
        }}
      </p>
      <button
        class="btn btn-sm btn-primary"
        @click="hub.activeTab = mode === 'mcp' ? 'mcps' : 'skills'"
      >
        前往{{ mode === "mcp" ? "MCP 仓库" : "Skills 仓库" }}
      </button>
    </div>

    <div v-else class="matrix-scroll card" style="padding: 0">
      <table class="mx-table">
        <thead>
          <tr>
            <th class="sticky-col">
              {{ mode === "mcp" ? "MCP 服务" : "中央 Skill" }}（{{ rows.length }}）
            </th>
            <th
              v-for="a in columns"
              :key="a.profile.id"
              class="mx-col-head"
              :title="`${a.profile.name} — 点击表头同步该工具`"
              @click="syncCol(a.profile.id, a.profile.name)"
            >
              <span class="mx-badge" :style="{ background: a.profile.color }">
                {{ a.profile.badge }}
              </span>
              <span class="mx-col-name truncate">{{ a.profile.name }}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="r in rows" :key="r.id">
            <td class="sticky-col">
              <div class="row-head-inner">
                <div class="rh-main">
                  <strong class="mono truncate" :title="r.desc">{{ r.id }}</strong>
                  <span class="faint" style="font-size: 11px">{{ r.count }} 个工具</span>
                </div>
                <button
                  class="btn btn-xs"
                  title="一键为全部已安装工具勾选/取消该行"
                  @click="toggleRowAll(r.id)"
                >
                  全选
                </button>
              </div>
            </td>
            <td
              v-for="a in columns"
              :key="`${r.id}-${a.profile.id}`"
              class="mx-cell"
              @click="toggleCell(r.id, a.profile.id)"
            >
              <span
                class="cell-dot"
                :class="cellClass(r.id, a.profile.id)"
                :title="cellTitle(r.id, a.profile.id, a.profile.name)"
              >
                <Icon
                  v-if="cellClass(r.id, a.profile.id) === 'is-live'"
                  name="check"
                  :size="11"
                />
              </span>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import Icon from "../components/Icon.vue";
import { api } from "../ipc/api";
import { useHubStore } from "../stores/hub";

const hub = useHubStore();
const mode = ref<"mcp" | "skill">("mcp");
const onlyInstalled = ref(true);
const search = ref("");

const hubSkills = computed(() => hub.skills.filter((s) => s.in_hub));

const columns = computed(() => {
  const base = onlyInstalled.value
    ? hub.agentsRuntime.filter((a) => a.installed)
    : hub.agentsRuntime;
  if (mode.value === "skill") {
    return base.filter((a) => !!a.profile.skills_dir);
  }
  return base.filter((a) => !!a.profile.mcp_config_path);
});

const rows = computed(() => {
  const q = search.value.trim().toLowerCase();
  if (mode.value === "mcp") {
    return hub.state.mcps
      .filter((m) => !q || m.id.toLowerCase().includes(q) || m.description.toLowerCase().includes(q))
      .map((m) => ({
        id: m.id,
        desc: m.description || m.command || m.url || "",
        count: hub.state.agents.filter((a) => a.assigned_mcps.includes(m.id)).length,
      }));
  }
  return hubSkills.value
    .filter((s) => !q || s.id.toLowerCase().includes(q) || s.description.toLowerCase().includes(q))
    .map((s) => ({
      id: s.id,
      desc: s.description || "",
      count: hub.state.agents.filter((a) => a.assigned_skills.includes(s.id)).length,
    }));
});

function cellClass(rowId: string, agentId: string): string {
  const rt = hub.agentsRuntime.find((a) => a.profile.id === agentId);
  if (!rt) return "is-off";
  if (mode.value === "mcp") {
    const assigned = rt.profile.assigned_mcps.includes(rowId);
    const live = rt.current_mcp_names.includes(rowId);
    if (assigned && live) return "is-live";
    if (assigned) return "is-pending";
    if (live) return "is-local";
    return "is-off";
  } else {
    const assigned =
      rt.profile.skill_granularity === "whole_dir" ||
      rt.profile.assigned_skills.includes(rowId);
    const sk = hubSkills.value.find((s) => s.id === rowId);
    const dep = sk?.deployments.find((d) => d.agent_id === agentId);
    const linked = dep && (dep.state === "junction" || dep.state === "symlink");
    if (assigned && linked) return "is-live";
    if (assigned) return "is-pending";
    if (dep?.state === "local_copy") return "is-local";
    return "is-off";
  }
}

function cellTitle(rowId: string, agentId: string, agentName: string): string {
  const cls = cellClass(rowId, agentId);
  if (cls === "is-live") return `${agentName} 已接入并生效（点击取消分配）`;
  if (cls === "is-pending") return `${agentName} 已勾选，点击顶部「一键同步」写入磁盘`;
  if (cls === "is-local") return `${agentName} 存在未纳管本地项（点击纳入托管分配）`;
  return `点击为 ${agentName} 分配 ${rowId}`;
}

async function toggleCell(rowId: string, agentId: string) {
  const rt = hub.agentsRuntime.find((a) => a.profile.id === agentId);
  if (!rt) return;
  const p = {
    ...rt.profile,
    assigned_mcps: [...rt.profile.assigned_mcps],
    assigned_skills: [...rt.profile.assigned_skills],
  };
  if (mode.value === "mcp") {
    const i = p.assigned_mcps.indexOf(rowId);
    if (i >= 0) p.assigned_mcps.splice(i, 1);
    else p.assigned_mcps.push(rowId);
  } else {
    const i = p.assigned_skills.indexOf(rowId);
    if (i >= 0) p.assigned_skills.splice(i, 1);
    else p.assigned_skills.push(rowId);
  }
  await api.agentUpsert(p);
  if (hub.settings.instant_sync) {
    try {
      const res = await api.agentSyncOne(agentId);
      hub.lastSyncSummary = res;
      hub.notify(`${p.name} 已即时生效`, res.total_errors ? "warn" : "success");
    } catch (e) {
      hub.notify(`即时同步失败：${String(e)}`, "error");
    }
  } else {
    hub.markPendingSync();
  }
  await hub.refresh();
}

async function toggleRowAll(rowId: string) {
  const colIds = columns.value.map((c) => c.profile.id);
  const allChecked = columns.value.every((c) =>
    mode.value === "mcp"
      ? c.profile.assigned_mcps.includes(rowId)
      : c.profile.assigned_skills.includes(rowId),
  );
  const nextIds = allChecked ? [] : colIds;
  const syncNow = hub.settings.instant_sync;
  if (mode.value === "mcp") {
    await api.mcpAssignMatrix(rowId, nextIds, syncNow);
  } else {
    await api.skillAssignMatrix(rowId, nextIds, syncNow);
  }
  if (syncNow) {
    hub.notify(`已即时更新「${rowId}」到全部工具`, "success");
  } else {
    hub.markPendingSync();
  }
  await hub.refresh();
}

async function syncCol(agentId: string, name: string) {
  try {
    const res = await api.agentSyncOne(agentId);
    hub.lastSyncSummary = res;
    hub.notify(`${name} 同步完成（成功 ${res.total_ok}，跳过 ${res.total_skipped}）`, res.total_errors ? "warn" : "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`同步失败：${String(e)}`, "error");
  }
}
</script>

<style scoped>
.matrix-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 14px;
}
.legend {
  display: flex;
  align-items: center;
  gap: 14px;
  font-size: 12px;
  color: var(--text-2);
  flex-wrap: wrap;
}
.legend span {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}
.dot {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  display: inline-block;
}
.d-live { background: var(--emerald); }
.d-pending { background: var(--accent); }
.d-local { background: var(--amber); }
.d-off { border: 1.5px solid var(--border-strong); }

.matrix-scroll {
  overflow: auto;
  max-width: 100%;
  max-height: calc(100vh - 220px);
}
.mx-table {
  width: 100%;
  border-collapse: separate;
  border-spacing: 0;
  font-size: 12.5px;
}
.mx-table th,
.mx-table td {
  border-bottom: 1px solid var(--border);
  border-right: 1px solid var(--border);
  padding: 8px 10px;
  vertical-align: middle;
}
.mx-table thead th {
  position: sticky;
  top: 0;
  z-index: 2;
  background: var(--bg-elevated);
}
.sticky-col {
  position: sticky;
  left: 0;
  z-index: 3;
  background: var(--bg-surface);
  min-width: 240px;
  max-width: 280px;
}
thead .sticky-col {
  z-index: 4;
  background: var(--bg-elevated);
  text-align: left;
}
.mx-col-head {
  min-width: 92px;
  max-width: 112px;
  cursor: pointer;
  text-align: center;
  transition: background var(--dur-fast);
}
.mx-col-head:hover {
  background: var(--bg-hover);
}
.mx-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 26px;
  height: 22px;
  border-radius: 5px;
  color: #fff;
  font-size: 10px;
  font-weight: 700;
  margin-bottom: 3px;
}
.mx-col-name {
  display: block;
  font-size: 11px;
  font-weight: 500;
  color: var(--text-2);
}
.row-head-inner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  min-width: 0;
}
.rh-main {
  display: flex;
  flex-direction: column;
  min-width: 0;
}
.mx-cell {
  text-align: center;
  cursor: pointer;
  transition: background var(--dur-fast);
}
.mx-cell:hover {
  background: var(--bg-hover);
}
.cell-dot {
  width: 22px;
  height: 22px;
  border-radius: 6px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  margin: 0 auto;
  transition: transform var(--dur-fast), background var(--dur-fast);
}
.mx-cell:active .cell-dot {
  transform: scale(0.9);
}
.cell-dot.is-live {
  background: var(--emerald);
  color: #0b1612;
}
.cell-dot.is-pending {
  background: var(--accent-soft);
  border: 1.5px solid var(--accent);
}
.cell-dot.is-local {
  background: var(--amber-soft);
  border: 1.5px dashed var(--amber);
}
.cell-dot.is-off {
  border: 1.5px solid var(--border);
  background: transparent;
}
.instant-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 28px;
  padding: 0 9px;
  border-radius: var(--radius-s);
  border: 1px solid var(--border);
  background: var(--bg-elevated);
  font-size: 12px;
  color: var(--text-2);
  cursor: pointer;
  white-space: nowrap;
}
</style>
