<template>
  <div class="page">
    <div class="page-header">
      <div>
        <h1 class="page-title">CLI 工具与统一 Shim 中心</h1>
        <p class="page-sub">
          统一登记散落在电脑各处的 CLI / 脚本工具并发布为 <code>~/.easy-agenthub/bin</code> 全局命令，还可一键生成共享 Skill 让所有 AI Agent 自动学会调用。
        </p>
      </div>
      <div class="actions-row">
        <button
          class="btn btn-sm"
          :class="hub.dashboard.bin_in_user_path ? 'btn-success' : ''"
          @click="registerPath"
        >
          <Icon :name="hub.dashboard.bin_in_user_path ? 'check' : 'terminal'" :size="13" />
          <span>{{ hub.dashboard.bin_in_user_path ? "中央 bin 已在 PATH 中" : "一键注册到用户 PATH" }}</span>
        </button>
        <button class="btn btn-sm" @click="exportAsSkill">
          <Icon name="sparkles" :size="13" /> 导出 CLI 工具箱为共享 Skill
        </button>
        <button class="btn btn-sm btn-primary" @click="openEditor()">
          <Icon name="plus" :size="13" /> 登记自定义 CLI
        </button>
      </div>
    </div>

    <!-- 中央登记的 CLI Shims -->
    <div class="section-head">
      <h3>中央托管 CLI &amp; 全局 Shim（{{ hub.state.cli_tools.length }}）</h3>
      <button class="btn btn-xs" @click="api.openPath(hub.dashboard.bin_dir)">
        <Icon name="folder" :size="12" /> 打开 ~/.easy-agenthub/bin
      </button>
    </div>

    <div v-if="hub.state.cli_tools.length === 0" class="empty-state" style="margin-bottom: 20px">
      <h4>暂未登记自定义 CLI 工具</h4>
      <p>将你常用的脚本、可执行程序或 AI CLI 登记在此，即可通过统一 bin 目录暴露给全部 Agent 终端。</p>
      <button class="btn btn-sm btn-primary" @click="openEditor()">登记第一个 CLI</button>
    </div>

    <div v-else class="cli-grid" style="margin-bottom: 22px">
      <div v-for="c in hub.state.cli_tools" :key="c.id" class="card cli-card">
        <div class="cc-head">
          <div style="display: flex; align-items: center; gap: 7px">
            <strong class="mono">{{ c.command }}</strong>
            <span class="pill" :class="c.expose_shim ? 'pill-emerald' : ''">
              {{ c.expose_shim ? "已发布 Shim" : "仅登记" }}
            </span>
          </div>
          <div class="actions-row">
            <button class="btn btn-xs" @click="openEditor(c)">
              <Icon name="edit" :size="12" /> 编辑
            </button>
            <button class="btn btn-xs btn-danger" @click="removeCli(c.id)">
              <Icon name="trash" :size="12" />
            </button>
          </div>
        </div>
        <div style="font-size: 12.5px">{{ c.name }} — <span class="muted">{{ c.description }}</span></div>
        <div class="mono faint truncate" style="font-size: 11.5px" :title="c.target_path">
          {{ c.interpreter ? `${c.interpreter} ` : "" }}{{ c.target_path }}
        </div>
        <div v-if="c.usage_hint" class="usage-code mono selectable">{{ c.usage_hint }}</div>
      </div>
    </div>

    <!-- 自动发现的本机 AI & 开发 CLI -->
    <div class="section-head">
      <div>
        <h3>本机环境 CLI 自动探测（{{ installedClis.length }}/{{ discovered.length }} 可用）</h3>
        <span class="muted" style="font-size: 12px">自动检查主流 AI Agent CLI、MCP 运行时（npx / uvx）与常用开发工具</span>
      </div>
      <button class="btn btn-xs" :disabled="scanning" @click="scanClis(true)">
        <Icon name="sync" :size="12" /> {{ scanning ? "探测版本中…" : "探测详细版本号" }}
      </button>
    </div>

    <div class="disc-grid">
      <div
        v-for="d in discovered"
        :key="d.name"
        class="disc-card"
        :class="{ missing: !d.installed }"
      >
        <div class="dc-top">
          <strong class="mono">{{ d.name }}</strong>
          <span class="pill" :class="d.installed ? 'pill-emerald' : ''">
            {{ d.installed ? "可用" : "未安装" }}
          </span>
        </div>
        <div class="dc-desc">{{ d.description }}</div>
        <div v-if="d.version" class="mono pill pill-cyan" style="align-self: flex-start">
          {{ d.version }}
        </div>
        <div class="dc-foot">
          <span class="mono faint truncate" :title="d.resolved_path || ''">
            {{ d.resolved_path || "不在 PATH 中" }}
          </span>
          <button
            v-if="d.installed"
            class="btn btn-xs"
            @click="quickRegister(d)"
          >
            收归工具箱
          </button>
        </div>
      </div>
    </div>

    <!-- 新建/编辑 CLI 弹窗 -->
    <Modal :open="editorOpen" :title="editingNew ? '登记 CLI 工具 / 脚本' : `编辑 CLI：${form.command}`" width="620px" @close="editorOpen = false">
      <div class="form-row">
        <div class="form-group">
          <label class="form-label">命令名（在终端敲的命令，如 easybow）</label>
          <input v-model="form.command" class="input mono" :disabled="!editingNew" placeholder="mytool" />
        </div>
        <div class="form-group">
          <label class="form-label">展示名称</label>
          <input v-model="form.name" class="input" placeholder="如 EasyBow CLI" />
        </div>
      </div>

      <div class="form-group">
        <label class="form-label">真实程序或脚本路径</label>
        <div style="display: flex; align-items: center; gap: 6px">
          <input v-model="form.target_path" class="input mono" placeholder="C:\path\to\tool.exe 或 script.mjs / script.py" />
          <button class="btn" @click="pickBinary">选择文件</button>
        </div>
      </div>

      <div class="form-row">
        <div class="form-group">
          <label class="form-label">解释器（可选，可执行 .exe/.cmd 留空）</label>
          <select v-model="form.interpreter" class="select">
            <option value="">直接执行（.exe / .cmd / .bat）</option>
            <option value="node">node（JS / MJS 脚本）</option>
            <option value="python">python（Python 脚本）</option>
            <option value="powershell">powershell（PS1 脚本）</option>
          </select>
        </div>
        <div class="form-group">
          <label class="form-label">发布全局 Shim</label>
          <select v-model="form.expose_shim" class="select">
            <option :value="true">生成 ~/.easy-agenthub/bin 命令</option>
            <option :value="false">仅在清单记录，不生成 Shim</option>
          </select>
        </div>
      </div>

      <div class="form-group">
        <label class="form-label">工具简介（导出给 AI Agent 阅读）</label>
        <input v-model="form.description" class="input" placeholder="简述该 CLI 能做什么" />
      </div>

      <div class="form-group">
        <label class="form-label">常用命令示例（可选）</label>
        <textarea v-model="form.usage_hint" class="textarea" rows="3" placeholder="mytool --help&#10;mytool run --input data.json" />
      </div>

      <template #footer>
        <button class="btn" @click="editorOpen = false">取消</button>
        <button class="btn btn-primary" @click="saveCli">保存并更新 Shim</button>
      </template>
    </Modal>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import Icon from "../components/Icon.vue";
import Modal from "../components/Modal.vue";
import { api } from "../ipc/api";
import { useHubStore } from "../stores/hub";
import type { CliToolEntry, DiscoveredCli } from "../types";

const hub = useHubStore();
const discovered = ref<DiscoveredCli[]>([]);
const scanning = ref(false);

const installedClis = computed(() => discovered.value.filter((d) => d.installed));

async function scanClis(probeVersions: boolean) {
  scanning.value = true;
  try {
    discovered.value = await api.cliDiscover(probeVersions);
  } catch (e) {
    hub.notify(`扫描 CLI 失败：${String(e)}`, "error");
  } finally {
    scanning.value = false;
  }
}

onMounted(() => {
  void scanClis(false);
});

async function registerPath() {
  try {
    const msg = await api.cliRegisterPath();
    hub.notify(msg, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`注册 PATH 失败：${String(e)}`, "error");
  }
}

async function exportAsSkill() {
  try {
    const id = await api.cliExportSkill();
    hub.notify(`已生成共享 Skill「${id}」，可前往 Skills 页软连给全部 Agent`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`导出失败：${String(e)}`, "error");
  }
}

const editorOpen = ref(false);
const editingNew = ref(true);
const form = reactive({
  id: "",
  command: "",
  name: "",
  target_path: "",
  interpreter: "",
  description: "",
  usage_hint: "",
  expose_shim: true,
});

function openEditor(entry?: CliToolEntry) {
  if (entry) {
    editingNew.value = false;
    form.id = entry.id;
    form.command = entry.command;
    form.name = entry.name;
    form.target_path = entry.target_path;
    form.interpreter = entry.interpreter ?? "";
    form.description = entry.description;
    form.usage_hint = entry.usage_hint;
    form.expose_shim = entry.expose_shim;
  } else {
    editingNew.value = true;
    form.id = "";
    form.command = "";
    form.name = "";
    form.target_path = "";
    form.interpreter = "";
    form.description = "";
    form.usage_hint = "";
    form.expose_shim = true;
  }
  editorOpen.value = true;
}

function quickRegister(d: DiscoveredCli) {
  editingNew.value = true;
  form.id = d.name;
  form.command = d.name;
  form.name = d.name;
  form.target_path = d.resolved_path ?? "";
  form.interpreter = "";
  form.description = d.description;
  form.usage_hint = `${d.name} --help`;
  form.expose_shim = true;
  editorOpen.value = true;
}

async function pickBinary() {
  try {
    const picked = await openDialog({ multiple: false, title: "选择可执行程序或脚本" });
    if (typeof picked === "string") {
      form.target_path = picked;
      if (picked.endsWith(".mjs") || picked.endsWith(".js")) form.interpreter = "node";
      else if (picked.endsWith(".py")) form.interpreter = "python";
    }
  } catch {
    /* 忽略 */
  }
}

async function saveCli() {
  if (!form.command.trim() || !form.target_path.trim()) {
    hub.notify("请填写命令名与目标路径", "warn");
    return;
  }
  const entry: CliToolEntry = {
    id: form.id.trim() || form.command.trim(),
    command: form.command.trim(),
    name: form.name.trim() || form.command.trim(),
    target_path: form.target_path.trim(),
    interpreter: form.interpreter || null,
    default_args: [],
    env: {},
    description: form.description.trim(),
    usage_hint: form.usage_hint.trim(),
    tags: [],
    expose_shim: form.expose_shim,
    builtin_detected: false,
  };
  try {
    await api.cliUpsert(entry);
    editorOpen.value = false;
    hub.notify(`CLI「${entry.command}」已保存并同步 Shim`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`保存失败：${String(e)}`, "error");
  }
}

async function removeCli(id: string) {
  const ok = await hub.confirm(
    `确定移除 CLI「${id}」的中央登记及对应的 ~/.easy-agenthub/bin Shim 脚本？（不会删除原程序文件）`,
    { title: "移除 CLI 登记", confirmText: "确认移除", danger: true },
  );
  if (!ok) return;
  try {
    await api.cliDelete(id);
    hub.notify("已移除该 CLI 登记与 Shim", "info");
    await hub.refresh();
  } catch (e) {
    hub.notify(`删除失败：${String(e)}`, "error");
  }
}
</script>

<style scoped>
.section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px 12px;
  margin-bottom: 12px;
}
.section-head h3 {
  margin: 0;
  font-size: 15px;
}
.cli-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
  gap: 12px;
}
.cli-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.cc-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px;
}
.usage-code {
  padding: 7px 9px;
  border-radius: var(--radius-xs);
  background: var(--bg-code);
  border: 1px solid var(--border);
  font-size: 11.5px;
  white-space: pre-wrap;
}
.disc-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(265px, 1fr));
  gap: 10px;
}
.disc-card {
  background: var(--bg-surface);
  border: 1px solid var(--border);
  border-radius: var(--radius-s);
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.disc-card.missing {
  opacity: 0.58;
}
.dc-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.dc-desc {
  font-size: 12px;
  color: var(--text-2);
}
.dc-foot {
  margin-top: auto;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 11px;
  min-width: 0;
}
.dc-foot > span {
  flex: 1;
  min-width: 0;
}
</style>
