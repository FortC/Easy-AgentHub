<template>
  <div class="page">
    <div class="page-header">
      <div>
        <h1 class="page-title">MCP 服务中央仓库</h1>
        <p class="page-sub">
          在此维护一次 MCP 服务定义，即可实时探活测试工具列表，并按各工具协议（JSON / TOML）无损分发到任意 Agent。
        </p>
      </div>
      <div class="actions-row">
        <button class="btn btn-sm" @click="tplOpen = true">
          <Icon name="sparkles" :size="13" /> 预置模板库
        </button>
        <button class="btn btn-sm" @click="pasteOpen = true">
          <Icon name="copy" :size="13" /> 粘贴 JSON / TOML 导入
        </button>
        <button class="btn btn-sm btn-primary" @click="openEditor()">
          <Icon name="plus" :size="13" /> 新建 MCP 服务
        </button>
      </div>
    </div>

    <div v-if="hub.state.mcps.length === 0" class="empty-state">
      <h4>中央 MCP 仓库还是空的</h4>
      <p>你可以从本机已装工具扫描导入，或一键选用常用官方 MCP 模板 / 粘贴任意配置片段。</p>
      <div class="actions-row" style="justify-content: center">
        <button class="btn btn-sm" @click="tplOpen = true">打开模板库</button>
        <button class="btn btn-sm btn-primary" @click="openEditor()">新建 MCP</button>
      </div>
    </div>

    <div v-else class="mcp-list">
      <div v-for="m in hub.state.mcps" :key="m.id" class="card mcp-card">
        <div class="mc-top">
          <div class="mc-title-group">
            <label class="switch" title="快捷启用 / 停用该 MCP 服务">
              <input type="checkbox" :checked="m.enabled" @change="toggleMcpEnabled(m)" />
              <span class="switch-track" />
            </label>
            <strong class="mono mc-id">{{ m.id }}</strong>
            <span class="pill pill-cyan">{{ m.transport }}</span>
            <span v-if="!m.enabled" class="pill pill-rose">已停用</span>
            <span class="muted" style="font-size: 12.5px">{{ m.name !== m.id ? m.name : "" }}</span>
          </div>
          <div class="actions-row">
            <button
              class="btn btn-xs"
              :disabled="probingId === m.id"
              @click="probe(m)"
            >
              <Icon name="zap" :size="12" />
              <span>{{ probingId === m.id ? "探测中…" : "连通性测试" }}</span>
            </button>
            <button class="btn btn-xs btn-primary" @click="openMatrix(m)">
              <Icon name="link" :size="12" /> 分发矩阵 ({{ assignedAgentsOf(m.id).length }})
            </button>
            <button class="btn btn-xs" @click="openEditor(m)">
              <Icon name="edit" :size="12" /> 编辑
            </button>
            <button class="btn btn-xs btn-danger" @click="removeMcp(m.id)">
              <Icon name="trash" :size="12" />
            </button>
          </div>
        </div>

        <p v-if="m.description" class="mc-desc">{{ m.description }}</p>

        <div class="mc-cmd mono selectable">
          <template v-if="m.transport === 'stdio'">
            {{ m.command }} {{ m.args.join(" ") }}
          </template>
          <template v-else>
            {{ m.url }}
          </template>
        </div>

        <div class="mc-targets">
          <span class="faint" style="font-size: 11.5px">已分配工具：</span>
          <span v-if="assignedAgentsOf(m.id).length === 0" class="faint" style="font-size: 11.5px">尚未分配</span>
          <span
            v-for="a in assignedAgentsOf(m.id)"
            :key="a.id"
            class="pill pill-accent"
          >
            {{ a.name }}
          </span>
        </div>

        <!-- 实时探活结果 -->
        <div
          v-if="probeMap[m.id]"
          class="probe-box"
          :class="probeMap[m.id].ok ? 'is-ok' : 'is-fail'"
        >
          <div class="pb-head">
            <Icon :name="probeMap[m.id].ok ? 'check' : 'alert'" :size="13" />
            <span>{{ probeMap[m.id].message }}</span>
            <span v-if="probeMap[m.id].server_name" class="mono faint">
              ({{ probeMap[m.id].server_name }} {{ probeMap[m.id].server_version || "" }})
            </span>
          </div>
          <div v-if="probeMap[m.id].tools.length > 0" class="pb-tools">
            <span
              v-for="t in probeMap[m.id].tools.slice(0, 14)"
              :key="t.name"
              class="pill mono"
              :title="t.description"
            >
              {{ t.name }}
            </span>
            <span v-if="probeMap[m.id].tools.length > 14" class="faint" style="font-size: 11px">
              +{{ probeMap[m.id].tools.length - 14 }} 个工具
            </span>
          </div>
        </div>
      </div>
    </div>

    <!-- 新建/编辑 MCP 弹窗 -->
    <Modal :open="editorOpen" :title="editingNew ? '新建 MCP 服务' : `编辑 MCP：${form.id}`" width="660px" @close="editorOpen = false">
      <div class="form-row">
        <div class="form-group">
          <label class="form-label">服务键名 ID（写入配置文件的 key）</label>
          <input v-model="form.id" class="input mono" :disabled="!editingNew" placeholder="如 easybow / context7" />
        </div>
        <div class="form-group">
          <label class="form-label">传输协议</label>
          <select v-model="form.transport" class="select">
            <option value="stdio">Stdio（本地子进程，最常见）</option>
            <option value="sse">SSE（远程事件流）</option>
            <option value="http">Streamable HTTP</option>
          </select>
        </div>
      </div>

      <div class="form-row">
        <div class="form-group">
          <label class="form-label">展示名称</label>
          <input v-model="form.name" class="input" placeholder="便于记忆的中文/英文名称" />
        </div>
        <div class="form-group">
          <label class="form-label">启用状态</label>
          <select v-model="form.enabled" class="select">
            <option :value="true">启用（同步给已分配工具）</option>
            <option :value="false">停用（同步时从目标配置移除）</option>
          </select>
        </div>
      </div>

      <div class="form-group">
        <label class="form-label">用途说明</label>
        <input v-model="form.description" class="input" placeholder="一句话描述该 MCP 提供的能力" />
      </div>

      <template v-if="form.transport === 'stdio'">
        <div class="form-group">
          <label class="form-label">启动命令 (command)</label>
          <input v-model="form.command" class="input mono" placeholder="如 npx / uvx / node / 绝对路径" />
        </div>
        <div class="form-group">
          <label class="form-label">启动参数 (args，每行一个参数)</label>
          <textarea v-model="form.argsText" class="textarea" rows="3" placeholder="-y&#10;@upstash/context7-mcp" />
        </div>
        <div class="form-group">
          <label class="form-label">环境变量 (env，每行 KEY=VALUE)</label>
          <textarea v-model="form.envText" class="textarea" rows="3" placeholder="API_KEY=xxx" />
        </div>
      </template>

      <template v-else>
        <div class="form-group">
          <label class="form-label">远程服务地址 (URL)</label>
          <input v-model="form.url" class="input mono" placeholder="https://example.com/mcp" />
        </div>
        <div class="form-group">
          <label class="form-label">自定义请求头 (Headers，每行 Key: Value)</label>
          <textarea v-model="form.headersText" class="textarea" rows="3" placeholder="Authorization: Bearer xxx" />
        </div>
      </template>

      <template #footer>
        <button class="btn" @click="editorOpen = false">取消</button>
        <button class="btn btn-primary" @click="saveMcp">保存至中央仓库</button>
      </template>
    </Modal>

    <!-- 粘贴 JSON / TOML 导入弹窗 -->
    <Modal :open="pasteOpen" title="粘贴 JSON / TOML 片段一键解析导入" width="660px" @close="pasteOpen = false">
      <div class="form-group">
        <label class="form-label">支持直接粘贴任意 Claude / Cursor / Antigravity JSON 或 Codex / Grok TOML 片段</label>
        <textarea
          v-model="pasteText"
          class="textarea"
          rows="11"
          placeholder='{&#10;  "mcpServers": {&#10;    "context7": {&#10;      "command": "npx",&#10;      "args": ["-y", "@upstash/context7-mcp"]&#10;    }&#10;  }&#10;}'
        />
      </div>
      <template #footer>
        <button class="btn" @click="pasteOpen = false">取消</button>
        <button class="btn btn-primary" @click="doPasteImport">解析并导入</button>
      </template>
    </Modal>

    <!-- 预置模板库 -->
    <Modal :open="tplOpen" title="常用 MCP 服务预置模板" width="680px" @close="tplOpen = false">
      <div class="tpl-grid">
        <div v-for="tpl in hub.mcpTemplates" :key="tpl.id" class="tpl-card">
          <div>
            <strong class="mono">{{ tpl.id }}</strong>
            <div style="font-size: 12.5px; margin-top: 2px">{{ tpl.name }}</div>
            <div class="faint" style="font-size: 11.5px; margin-top: 3px">{{ tpl.description }}</div>
          </div>
          <button
            class="btn btn-xs btn-primary"
            :disabled="hub.state.mcps.some((x) => x.id === tpl.id)"
            @click="addFromTemplate(tpl)"
          >
            {{ hub.state.mcps.some((x) => x.id === tpl.id) ? "已添加" : "一键加入" }}
          </button>
        </div>
      </div>
      <template #footer>
        <button class="btn" @click="tplOpen = false">关闭</button>
      </template>
    </Modal>

    <!-- 分发矩阵弹窗 -->
    <Modal :open="matrixOpen" :title="`分发 MCP「${matrixMcp?.id || ''}」至各 AI 工具`" width="620px" @close="matrixOpen = false">
      <p class="muted" style="margin: 0 0 12px; font-size: 12.5px">
        勾选目标工具并点击「保存并立即同步」，将按每个工具各自的协议格式无损写入配置（自动备份原文件）。
      </p>
      <div class="matrix-grid">
        <label
          v-for="a in hub.agentsRuntime"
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
        <button class="btn" @click="selectAllInstalledMatrix">全选已安装工具</button>
        <button class="btn" @click="saveMatrix(false)">仅保存勾选</button>
        <button class="btn btn-primary" @click="saveMatrix(true)">保存并立即同步</button>
      </template>
    </Modal>
  </div>
</template>

<script setup lang="ts">
import { reactive, ref } from "vue";
import Icon from "../components/Icon.vue";
import Modal from "../components/Modal.vue";
import { api } from "../ipc/api";
import { useHubStore } from "../stores/hub";
import type { McpEntry, McpProbeResult, McpTransport } from "../types";

const hub = useHubStore();

const probingId = ref<string | null>(null);
const probeMap = reactive<Record<string, McpProbeResult>>({});

const editorOpen = ref(false);
const editingNew = ref(true);
const form = reactive({
  id: "",
  name: "",
  description: "",
  transport: "stdio" as McpTransport,
  command: "",
  argsText: "",
  envText: "",
  url: "",
  headersText: "",
  enabled: true,
});

const pasteOpen = ref(false);
const pasteText = ref("");
const tplOpen = ref(false);

const matrixOpen = ref(false);
const matrixMcp = ref<McpEntry | null>(null);
const matrixSelection = ref<string[]>([]);

function assignedAgentsOf(mcpId: string) {
  return hub.state.agents.filter((a) => a.assigned_mcps.includes(mcpId));
}

function openEditor(entry?: McpEntry) {
  if (entry) {
    editingNew.value = false;
    form.id = entry.id;
    form.name = entry.name;
    form.description = entry.description;
    form.transport = entry.transport;
    form.command = entry.command ?? "";
    form.argsText = entry.args.join("\n");
    form.envText = Object.entries(entry.env)
      .map(([k, v]) => `${k}=${v}`)
      .join("\n");
    form.url = entry.url ?? "";
    form.headersText = Object.entries(entry.headers)
      .map(([k, v]) => `${k}: ${v}`)
      .join("\n");
    form.enabled = entry.enabled;
  } else {
    editingNew.value = true;
    form.id = "";
    form.name = "";
    form.description = "";
    form.transport = "stdio";
    form.command = "npx";
    form.argsText = "";
    form.envText = "";
    form.url = "";
    form.headersText = "";
    form.enabled = true;
  }
  editorOpen.value = true;
}

function parseKv(raw: string, sep: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const line of raw.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    const idx = trimmed.indexOf(sep);
    if (idx > 0) {
      out[trimmed.slice(0, idx).trim()] = trimmed.slice(idx + 1).trim();
    }
  }
  return out;
}

async function saveMcp() {
  if (!form.id.trim()) {
    hub.notify("请填写 MCP 服务 ID", "warn");
    return;
  }
  const entry: McpEntry = {
    id: form.id.trim(),
    name: form.name.trim() || form.id.trim(),
    description: form.description.trim(),
    transport: form.transport,
    command: form.transport === "stdio" ? form.command.trim() || null : null,
    args:
      form.transport === "stdio"
        ? form.argsText
            .split(/\r?\n/)
            .map((s) => s.trim())
            .filter(Boolean)
        : [],
    env: form.transport === "stdio" ? parseKv(form.envText, "=") : {},
    cwd: null,
    url: form.transport !== "stdio" ? form.url.trim() || null : null,
    headers: form.transport !== "stdio" ? parseKv(form.headersText, ":") : {},
    timeout_sec: 60,
    tags: [],
    enabled: form.enabled,
    source: "manual",
  };
  try {
    await api.mcpUpsert(entry);
    editorOpen.value = false;
    hub.notify(`已保存 MCP「${entry.id}」`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`保存失败：${String(e)}`, "error");
  }
}

async function toggleMcpEnabled(entry: McpEntry) {
  try {
    await api.mcpUpsert({ ...entry, enabled: !entry.enabled });
    hub.markPendingSync();
    hub.notify(
      entry.enabled ? `已停用 MCP「${entry.id}」（同步后生效）` : `已启用 MCP「${entry.id}」（同步后生效）`,
      "info",
    );
    await hub.refresh();
  } catch (e) {
    hub.notify(`切换失败：${String(e)}`, "error");
  }
}

async function removeMcp(id: string) {
  const ok = await hub.confirm(
    `确定从中央仓库删除 MCP「${id}」？\n下次同步时将从对应工具配置中移除该托管条目。`,
    { title: "删除 MCP 服务", confirmText: "确认删除", danger: true },
  );
  if (!ok) return;
  try {
    await api.mcpDelete(id);
    hub.markPendingSync();
    hub.notify(`已从中央仓库删除 MCP「${id}」`, "info");
    await hub.refresh();
  } catch (e) {
    hub.notify(`删除失败：${String(e)}`, "error");
  }
}

async function probe(entry: McpEntry) {
  probingId.value = entry.id;
  try {
    probeMap[entry.id] = await api.mcpProbe(entry);
  } catch (e) {
    hub.notify(`探测异常：${String(e)}`, "error");
  } finally {
    probingId.value = null;
  }
}

async function doPasteImport() {
  try {
    const entries = await api.mcpParseSnippet(pasteText.value);
    if (entries.length === 0) {
      hub.notify("未在片段中识别到有效的 MCP 定义", "warn");
      return;
    }
    await api.discoveryImportMcps(entries, false);
    pasteOpen.value = false;
    pasteText.value = "";
    hub.notify(`成功解析并导入 ${entries.length} 条 MCP`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`解析失败：${String(e)}`, "error");
  }
}

async function addFromTemplate(tpl: McpEntry) {
  try {
    await api.mcpUpsert(tpl);
    hub.notify(`已加入模板 MCP「${tpl.id}」`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`添加失败：${String(e)}`, "error");
  }
}

function openMatrix(entry: McpEntry) {
  matrixMcp.value = entry;
  matrixSelection.value = assignedAgentsOf(entry.id).map((a) => a.id);
  matrixOpen.value = true;
}

function toggleMatrixAgent(aid: string) {
  const idx = matrixSelection.value.indexOf(aid);
  if (idx >= 0) matrixSelection.value.splice(idx, 1);
  else matrixSelection.value.push(aid);
}

function selectAllInstalledMatrix() {
  matrixSelection.value = hub.agentsRuntime
    .filter((a) => a.installed)
    .map((a) => a.profile.id);
}

async function saveMatrix(syncNow: boolean) {
  if (!matrixMcp.value) return;
  try {
    const res = await api.mcpAssignMatrix(
      matrixMcp.value.id,
      matrixSelection.value,
      syncNow,
    );
    matrixOpen.value = false;
    if (syncNow) {
      hub.lastSyncSummary = res;
      hub.notify(
        `分发完成：成功写入 ${res.total_ok} 个工具，跳过 ${res.total_skipped}，失败 ${res.total_errors}`,
        res.total_errors ? "warn" : "success",
      );
    } else {
      hub.notify("分配矩阵已保存", "success");
    }
    await hub.refresh();
  } catch (e) {
    hub.notify(`操作失败：${String(e)}`, "error");
  }
}
</script>

<style scoped>
.mcp-list {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.mcp-card {
  display: flex;
  flex-direction: column;
  gap: 9px;
}
.mc-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
}
.mc-title-group {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 8px;
  min-width: 0;
}
.mc-id {
  font-size: 14.5px;
}
.mc-desc {
  margin: 0;
  font-size: 12.5px;
  color: var(--text-2);
}
.mc-cmd {
  padding: 7px 10px;
  border-radius: var(--radius-s);
  background: var(--bg-code);
  border: 1px solid var(--border);
  font-size: 12px;
  color: var(--text-2);
  overflow-x: auto;
}
.mc-targets {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.probe-box {
  padding: 9px 11px;
  border-radius: var(--radius-s);
  border: 1px solid var(--border);
  background: var(--bg-elevated);
  display: flex;
  flex-direction: column;
  gap: 7px;
  font-size: 12px;
}
.probe-box.is-ok {
  border-color: rgba(52, 211, 153, 0.45);
}
.probe-box.is-fail {
  border-color: rgba(244, 63, 94, 0.45);
  color: var(--rose);
}
.pb-head {
  display: flex;
  align-items: center;
  gap: 6px;
}
.pb-tools {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}
.tpl-grid {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.tpl-card {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 12px;
  border-radius: var(--radius-s);
  border: 1px solid var(--border);
  background: var(--bg-elevated);
}
.tpl-card > div {
  min-width: 0;
  flex: 1;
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
