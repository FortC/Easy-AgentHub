<template>
  <div class="agents-layout">
    <!-- 左栏：全部 AI 工具列表 -->
    <aside class="agents-list-pane">
      <div class="al-head">
        <input
          v-model="query"
          class="input input-sm"
          placeholder="搜索工具名（Claude/Codex/ZCode…）"
        />
        <div class="al-filters">
          <button
            class="btn btn-xs"
            :class="{ 'btn-primary': filterMode === 'installed' }"
            @click="filterMode = 'installed'"
          >
            已检测 ({{ installedCount }})
          </button>
          <button
            class="btn btn-xs"
            :class="{ 'btn-primary': filterMode === 'all' }"
            @click="filterMode = 'all'"
          >
            全部 ({{ hub.agentsRuntime.length }})
          </button>
          <button class="btn btn-xs" title="新增自定义 AI 工具" @click="openNewAgent">
            <Icon name="plus" :size="12" /> 新增
          </button>
        </div>
      </div>

      <div class="al-items">
        <button
          v-for="item in filteredAgents"
          :key="item.profile.id"
          class="al-item"
          :class="{ active: hub.selectedAgentId === item.profile.id }"
          @click="hub.selectedAgentId = item.profile.id"
        >
          <span class="al-badge" :style="{ background: item.profile.color }">
            {{ item.profile.badge }}
          </span>
          <div class="al-info">
            <div class="al-name">
              <span class="truncate">{{ item.profile.name }}</span>
              <span v-if="item.installed" class="dot-on" title="本机已检测" />
            </div>
            <div class="al-meta">
              MCP {{ item.profile.assigned_mcps.length }} · Skill {{ item.profile.assigned_skills.length }}
              <span v-if="item.local_only_skills_count > 0" class="amber-txt">
                (+{{ item.local_only_skills_count }}本地)
              </span>
            </div>
          </div>
        </button>
      </div>
    </aside>

    <!-- 右栏：当前选中工具精细工作台 -->
    <section v-if="selected" class="agent-detail">
      <div class="ad-header">
        <div class="ad-title-block">
          <span class="ad-badge-lg" :style="{ background: selected.profile.color }">
            {{ selected.profile.badge }}
          </span>
          <div>
            <div class="ad-title-row">
              <h2>{{ selected.profile.name }}</h2>
              <span class="pill" :class="selected.installed ? 'pill-emerald' : ''">
                {{ selected.installed ? "本机已检测" : "未检测到目录" }}
              </span>
              <span class="pill">{{ selected.profile.mcp_format }}</span>
            </div>
            <p class="muted" style="margin: 2px 0 0; font-size: 12.5px">
              {{ selected.profile.description }}
            </p>
          </div>
        </div>
        <div class="actions-row">
          <label class="instant-pill" title="开启后每次勾选 MCP 或 Skill 将立即自动写入磁盘并建立软连接">
            <input
              type="checkbox"
              :checked="hub.settings.instant_sync"
              @change="hub.toggleInstantSync()"
            />
            <span>即时生效</span>
          </label>
          <button
            class="btn btn-sm"
            title="一键克隆另一个 AI 工具的 MCP、Skills 与全局规则到当前工具"
            @click="openCloneModal"
          >
            <Icon name="copy" :size="13" /> 从其他工具克隆
          </button>
          <button
            v-if="selected.mcp_config_resolved && selected.mcp_config_exists"
            class="btn btn-sm"
            title="只读查看磁盘上的原始 JSON / TOML 配置文件"
            @click="openRawConfig"
          >
            <Icon name="code" :size="13" /> 原始配置
          </button>
          <button
            v-if="selected.profile.mcp_config_path"
            class="btn btn-sm"
            @click="openDiffPreview"
          >
            <Icon name="eye" :size="13" /> 预览 Diff
          </button>
          <button class="btn btn-sm btn-primary" :disabled="syncingOne" @click="syncCurrent">
            <Icon name="zap" :size="13" /> {{ syncingOne ? "同步中…" : "立即同步" }}
          </button>
        </div>
      </div>

      <!-- 子标签 -->
      <div class="seg-tabs" style="margin-bottom: 14px">
        <button class="seg-tab" :class="{ active: subTab === 'mcp' }" @click="subTab = 'mcp'">
          MCP 接入 ({{ selected.profile.assigned_mcps.length }})
        </button>
        <button class="seg-tab" :class="{ active: subTab === 'skills' }" @click="subTab = 'skills'">
          Skills 软连接 ({{ selected.profile.assigned_skills.length }})
        </button>
        <button class="seg-tab" :class="{ active: subTab === 'rules' }" @click="subTab = 'rules'">
          全局规则与供应商
        </button>
        <button class="seg-tab" :class="{ active: subTab === 'paths' }" @click="subTab = 'paths'">
          路径与适配器设置
        </button>
      </div>

      <!-- Tab 1: MCP 接入 -->
      <div v-if="subTab === 'mcp'" class="ad-panel">
        <div class="panel-bar">
          <div class="panel-bar-path">
            <span class="pb-label">目标配置：</span>
            <code class="selectable">{{ selected.mcp_config_resolved || "未配置路径" }}</code>
          </div>
          <div class="panel-bar-controls">
            <div class="actions-row">
              <button
                v-if="selected.mcp_config_resolved"
                class="btn btn-sm"
                @click="api.openPath(selected.mcp_config_resolved)"
              >
                <Icon name="folder" :size="13" /> 打开目录
              </button>
              <button class="btn btn-sm" @click="assignAllMcps(true)">全选中央 MCP</button>
              <button class="btn btn-sm" @click="assignAllMcps(false)">清空勾选</button>
            </div>
          </div>
        </div>

        <div v-if="hub.state.mcps.length === 0" class="empty-state">
          <h4>中央 MCP 仓库暂无服务</h4>
          <p>请先前往「总览」扫描导入本机已有 MCP，或在「MCP 服务仓库」添加常用模板。</p>
          <button class="btn btn-primary btn-sm" @click="hub.activeTab = 'mcps'">前往 MCP 仓库</button>
        </div>

        <div v-else class="check-grid">
          <label
            v-for="m in hub.state.mcps"
            :key="m.id"
            class="check-card"
            :class="{ checked: selected.profile.assigned_mcps.includes(m.id) }"
          >
            <input
              type="checkbox"
              :checked="selected.profile.assigned_mcps.includes(m.id)"
              @change="toggleAgentMcp(m.id)"
            />
            <div class="cc-body">
              <div class="cc-top">
                <strong class="mono">{{ m.id }}</strong>
                <span class="pill pill-cyan">{{ m.transport }}</span>
                <span
                  v-if="selected.current_mcp_names.includes(m.id)"
                  class="pill pill-emerald"
                >已生效</span>
              </div>
              <div class="cc-desc truncate">{{ m.description || m.command || m.url }}</div>
            </div>
          </label>
        </div>

        <div v-if="unmanagedOnDisk.length > 0" class="card" style="margin-top: 14px">
          <div class="actions-row" style="justify-content: space-between; margin-bottom: 8px">
            <span style="font-size: 12.5px; font-weight: 600">
              该工具磁盘中现有的未纳管 MCP（同步时自动保留，也可一键收归中央库）：
            </span>
            <button class="btn btn-xs btn-primary" @click="importCurrentUnmanagedMcps">
              <Icon name="download" :size="12" /> 一键导入至中央 MCP 库
            </button>
          </div>
          <div class="actions-row">
            <span v-for="n in unmanagedOnDisk" :key="n" class="pill mono">{{ n }}</span>
          </div>
        </div>
      </div>

      <!-- Tab 2: Skills 软连接 -->
      <div v-if="subTab === 'skills'" class="ad-panel">
        <div class="panel-bar">
          <div class="panel-bar-path">
            <span class="pb-label">目标目录：</span>
            <code class="selectable">{{ selected.skills_dir_resolved || "未配置路径" }}</code>
          </div>
          <div class="panel-bar-controls">
            <select
              class="select select-sm gran-select"
              :value="selected.profile.skill_granularity"
              @change="onGranularityChange"
            >
              <option value="per_skill">逐 Skill 独立软连接（推荐，保留内置技能）</option>
              <option value="whole_dir">整目录共享联接（全部中央 Skill 自动可见）</option>
            </select>
            <div class="actions-row">
              <button
                v-if="selected.skills_dir_resolved"
                class="btn btn-sm"
                @click="api.openPath(selected.skills_dir_resolved)"
              >
                <Icon name="folder" :size="13" /> 打开目录
              </button>
              <button class="btn btn-sm" @click="assignAllSkills(true)">全选中央 Skills</button>
              <button class="btn btn-sm" @click="assignAllSkills(false)">取消全选</button>
            </div>
          </div>
        </div>

        <div v-if="hubSkills.length === 0" class="empty-state">
          <h4>中央 Skills 仓库暂无技能</h4>
          <p>前往「Skills 软连接」一键纳管本机散落的 Skill 或新建空白技能。</p>
          <button class="btn btn-primary btn-sm" @click="hub.activeTab = 'skills'">前往 Skills 仓库</button>
        </div>

        <div v-else class="check-grid">
          <label
            v-for="s in hubSkills"
            :key="s.id"
            class="check-card"
            :class="{ checked: selected.profile.assigned_skills.includes(s.id) }"
          >
            <input
              type="checkbox"
              :disabled="selected.profile.skill_granularity === 'whole_dir'"
              :checked="
                selected.profile.skill_granularity === 'whole_dir' ||
                selected.profile.assigned_skills.includes(s.id)
              "
              @change="toggleAgentSkill(s.id)"
            />
            <div class="cc-body">
              <div class="cc-top">
                <strong class="mono">{{ s.id }}</strong>
                <span class="pill" :class="linkBadgeClass(skillStateOnSelected(s))">
                  {{ linkBadgeText(skillStateOnSelected(s)) }}
                </span>
              </div>
              <div class="cc-desc truncate">{{ s.description || "无描述" }}</div>
            </div>
          </label>
        </div>
      </div>

      <!-- Tab 3: 全局规则与供应商 -->
      <div v-if="subTab === 'rules'" class="ad-panel">
        <div class="card" style="margin-bottom: 14px">
          <h4 style="margin: 0 0 8px">全局提示词 / 规则文件共享（软连 / 硬链）</h4>
          <p class="muted" style="margin: 0 0 10px; font-size: 12px">
            目标规则文件：<code>{{ selected.rules_file_resolved || "该工具未配置规则文件路径" }}</code>
            （当前状态：{{ selected.rules_link_state }}）
          </p>
          <div class="actions-row">
            <select
              class="select"
              style="max-width: 320px"
              :value="selected.profile.assigned_rule_id || ''"
              @change="onRuleChange"
            >
              <option value="">不托管（保持该工具本地规则独立）</option>
              <option v-for="r in hub.state.rules" :key="r.id" :value="r.id">
                {{ r.name }} ({{ r.filename }})
              </option>
            </select>
            <button class="btn btn-primary" @click="syncCurrent">同步规则链接</button>
          </div>
        </div>

        <div class="card">
          <h4 style="margin: 0 0 8px">大模型供应商配置档案</h4>
          <p class="muted" style="margin: 0 0 10px; font-size: 12px">
            快速将中央登记的 API Base URL / Key / 默认模型应用到当前工具配置。
          </p>
          <div class="actions-row">
            <select v-model="chosenProviderId" class="select" style="max-width: 320px">
              <option value="">请选择供应商档案…</option>
              <option v-for="p in hub.state.providers" :key="p.id" :value="p.id">
                {{ p.name }} ({{ p.default_model || p.kind }})
              </option>
            </select>
            <button
              class="btn btn-primary"
              :disabled="!chosenProviderId"
              @click="applyProvider"
            >
              立即应用到此工具
            </button>
            <button class="btn" @click="hub.activeTab = 'global'">管理供应商档案</button>
          </div>
        </div>
      </div>

      <!-- Tab 4: 路径与适配器设置 -->
      <div v-if="subTab === 'paths'" class="ad-panel">
        <div class="card">
          <div class="form-row">
            <div class="form-group">
              <label class="form-label">显示名称</label>
              <input v-model="editProfile.name" class="input" />
            </div>
            <div class="form-group">
              <label class="form-label">MCP 配置协议格式</label>
              <select v-model="editProfile.mcp_format" class="select">
                <option value="json_mcp_servers">JSON — mcpServers（Claude / Antigravity / Cursor / ZCode 等）</option>
                <option value="json_servers">JSON — servers（VS Code）</option>
                <option value="json_mcp">JSON — mcp（OpenCode）</option>
                <option value="toml_mcp_servers">TOML — [mcp_servers.*]（Codex / Grok）</option>
              </select>
            </div>
          </div>

          <div class="form-group">
            <label class="form-label">MCP 配置文件路径（支持 ~、%APPDATA%、%LOCALAPPDATA%）</label>
            <input v-model="editProfile.mcp_config_path" class="input mono" placeholder="例如 ~/.claude.json" />
          </div>

          <div class="form-group">
            <label class="form-label">Skills 目录路径</label>
            <input v-model="editProfile.skills_dir" class="input mono" placeholder="例如 ~/.claude/skills" />
          </div>

          <div class="form-row">
            <div class="form-group">
              <label class="form-label">全局规则文件路径（可选）</label>
              <input v-model="editProfile.rules_file" class="input mono" placeholder="例如 ~/.claude/CLAUDE.md" />
            </div>
            <div class="form-group">
              <label class="form-label">CLI 可执行名（可选）</label>
              <input v-model="editProfile.cli_binary" class="input mono" placeholder="例如 claude" />
            </div>
          </div>

          <div class="actions-row" style="justify-content: space-between; margin-top: 8px">
            <button
              v-if="!editProfile.builtin"
              class="btn btn-sm btn-danger"
              @click="deleteCurrentAgent"
            >
              <Icon name="trash" :size="13" /> 删除自定义工具
            </button>
            <span v-else class="faint" style="font-size: 12px">内置适配器支持任意覆写本机路径</span>
            <button class="btn btn-sm btn-primary" @click="saveProfilePaths">保存适配器配置</button>
          </div>
        </div>
      </div>
    </section>

    <DiffModal
      :open="diffOpen"
      :preview="diffPreview"
      @close="diffOpen = false"
      @confirm="confirmSyncAfterDiff"
    />

    <!-- 从其他工具一键克隆配置弹窗 -->
    <Modal
      :open="cloneOpen"
      :title="`一键克隆配置至「${selected?.profile.name || ''}」`"
      width="500px"
      @close="cloneOpen = false"
    >
      <div class="form-group">
        <label class="form-label">选择源 AI 工具（将复制它的托管分配）</label>
        <select v-model="cloneForm.sourceId" class="select">
          <option
            v-for="a in hub.agentsRuntime.filter((x) => x.profile.id !== selected?.profile.id)"
            :key="a.profile.id"
            :value="a.profile.id"
          >
            {{ a.profile.name }}（MCP {{ a.profile.assigned_mcps.length }} / Skill {{ a.profile.assigned_skills.length }}）
          </option>
        </select>
      </div>
      <div class="actions-row" style="margin-bottom: 8px">
        <label class="instant-pill">
          <input v-model="cloneForm.mcps" type="checkbox" /> 克隆 MCP
        </label>
        <label class="instant-pill">
          <input v-model="cloneForm.skills" type="checkbox" /> 克隆 Skills 软连
        </label>
        <label class="instant-pill">
          <input v-model="cloneForm.rule" type="checkbox" /> 克隆全局规则
        </label>
      </div>
      <p class="faint" style="margin: 6px 0 0; font-size: 12px">
        点击「克隆并立即同步」将自动备份目标工具原配置后写入并建立软连接。
      </p>
      <template #footer>
        <button class="btn" @click="cloneOpen = false">取消</button>
        <button class="btn" @click="runClone(false)">仅复制分配</button>
        <button class="btn btn-primary" @click="runClone(true)">克隆并立即同步</button>
      </template>
    </Modal>

    <!-- 原始配置文件查看器 -->
    <Modal
      :open="rawOpen"
      :title="`原始配置文件：${selected?.profile.name || ''}`"
      width="780px"
      @close="rawOpen = false"
    >
      <div class="faint mono" style="font-size: 11.5px; margin-bottom: 8px">
        {{ selected?.mcp_config_resolved }}
      </div>
      <pre class="raw-code selectable">{{ rawContent || "（文件为空）" }}</pre>
      <template #footer>
        <button class="btn" @click="copyRaw">
          <Icon name="copy" :size="13" /> 复制全文
        </button>
        <button
          v-if="selected?.mcp_config_resolved"
          class="btn"
          @click="api.openPath(selected.mcp_config_resolved)"
        >
          <Icon name="folder" :size="13" /> 在资源管理器中打开
        </button>
        <button class="btn btn-primary" @click="rawOpen = false">关闭</button>
      </template>
    </Modal>

    <!-- 新增自定义 AI 工具弹窗 -->
    <Modal :open="newAgentOpen" title="新增自定义 AI 工具适配器" @close="newAgentOpen = false">
      <div class="form-row">
        <div class="form-group">
          <label class="form-label">工具标识 ID（英文字母/数字/连字符）</label>
          <input v-model="newForm.id" class="input mono" placeholder="如 my-agent" />
        </div>
        <div class="form-group">
          <label class="form-label">工具名称</label>
          <input v-model="newForm.name" class="input" placeholder="如 My Custom Agent" />
        </div>
      </div>
      <div class="form-row">
        <div class="form-group">
          <label class="form-label">协议格式</label>
          <select v-model="newForm.mcp_format" class="select">
            <option value="json_mcp_servers">JSON (mcpServers)</option>
            <option value="json_servers">JSON (servers)</option>
            <option value="json_mcp">JSON (mcp)</option>
            <option value="toml_mcp_servers">TOML (mcp_servers)</option>
          </select>
        </div>
        <div class="form-group">
          <label class="form-label">CLI 命令名（可选）</label>
          <input v-model="newForm.cli_binary" class="input mono" placeholder="如 my-agent" />
        </div>
      </div>
      <div class="form-group">
        <label class="form-label">MCP 配置文件路径</label>
        <input v-model="newForm.mcp_config_path" class="input mono" placeholder="如 ~/.my-agent/mcp.json" />
      </div>
      <div class="form-group">
        <label class="form-label">Skills 目录路径</label>
        <input v-model="newForm.skills_dir" class="input mono" placeholder="如 ~/.my-agent/skills" />
      </div>
      <div class="form-group">
        <label class="form-label">全局规则文件路径（可选）</label>
        <input v-model="newForm.rules_file" class="input mono" placeholder="如 ~/.my-agent/AGENTS.md" />
      </div>
      <template #footer>
        <button class="btn" @click="newAgentOpen = false">取消</button>
        <button class="btn btn-primary" @click="createCustomAgent">创建适配器</button>
      </template>
    </Modal>
  </div>
</template>

<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import Icon from "../components/Icon.vue";
import Modal from "../components/Modal.vue";
import DiffModal from "../components/DiffModal.vue";
import { api } from "../ipc/api";
import { useHubStore } from "../stores/hub";
import type { AgentProfile, ConfigDiffPreview, SkillInfo, SkillLinkGranularity } from "../types";

const hub = useHubStore();
const query = ref("");
const filterMode = ref<"installed" | "all">("all");
const subTab = ref<"mcp" | "skills" | "rules" | "paths">("mcp");
const syncingOne = ref(false);
const diffOpen = ref(false);
const diffPreview = ref<ConfigDiffPreview | null>(null);
const rawOpen = ref(false);
const rawContent = ref("");
const chosenProviderId = ref("");

const installedCount = computed(() => hub.agentsRuntime.filter((a) => a.installed).length);

const filteredAgents = computed(() => {
  const q = query.value.trim().toLowerCase();
  return hub.agentsRuntime
    .filter((a) => (filterMode.value === "installed" ? a.installed : true))
    .filter((a) =>
      !q
        ? true
        : a.profile.name.toLowerCase().includes(q) ||
          a.profile.id.toLowerCase().includes(q) ||
          a.profile.description.toLowerCase().includes(q),
    )
    .sort((a, b) => Number(b.installed) - Number(a.installed));
});

const selected = computed(() =>
  hub.agentsRuntime.find((a) => a.profile.id === hub.selectedAgentId) ??
  hub.agentsRuntime[0] ??
  null,
);

const hubSkills = computed(() => hub.skills.filter((s) => s.in_hub));

const unmanagedOnDisk = computed(() => {
  if (!selected.value) return [];
  const managed = new Set(hub.state.mcps.map((m) => m.id));
  return selected.value.current_mcp_names.filter((n) => !managed.has(n));
});

const editProfile = reactive({
  name: "",
  builtin: true,
  mcp_format: "json_mcp_servers" as AgentProfile["mcp_format"],
  mcp_config_path: "",
  skills_dir: "",
  rules_file: "",
  cli_binary: "",
});

watch(
  selected,
  (val) => {
    if (!val) return;
    editProfile.name = val.profile.name;
    editProfile.builtin = val.profile.builtin;
    editProfile.mcp_format = val.profile.mcp_format;
    editProfile.mcp_config_path = val.profile.mcp_config_path ?? "";
    editProfile.skills_dir = val.profile.skills_dir ?? "";
    editProfile.rules_file = val.profile.rules_file ?? "";
    editProfile.cli_binary = val.profile.cli_binary ?? "";
    chosenProviderId.value = val.profile.assigned_provider_id ?? "";
  },
  { immediate: true },
);

function skillStateOnSelected(skill: SkillInfo): string {
  if (!selected.value) return "missing";
  const dep = skill.deployments.find((d) => d.agent_id === selected.value!.profile.id);
  return dep ? dep.state : "missing";
}

function linkBadgeText(state: string) {
  const m: Record<string, string> = {
    junction: "已联接 Junction",
    symlink: "已软连 Symlink",
    local_copy: "本地独立副本",
    broken: "链接失效",
    conflict: "路径冲突",
    missing: "未接入",
  };
  return m[state] ?? state;
}

function linkBadgeClass(state: string) {
  if (state === "junction" || state === "symlink") return "pill-emerald";
  if (state === "local_copy") return "pill-amber";
  if (state === "broken" || state === "conflict") return "pill-rose";
  return "";
}

async function persistAgent(next: AgentProfile, allowInstant = false) {
  await api.agentUpsert(next);
  if (allowInstant && hub.settings.instant_sync) {
    try {
      const res = await api.agentSyncOne(next.id);
      hub.lastSyncSummary = res;
      if (res.total_errors > 0) {
        hub.notify(`即时同步存在 ${res.total_errors} 项异常`, "warn");
      } else {
        hub.notify(`已即时同步至 ${next.name}`, "success");
      }
    } catch (e) {
      hub.notify(`即时同步失败：${String(e)}`, "error");
    }
  } else {
    hub.markPendingSync();
  }
  await hub.refresh();
}

async function toggleAgentMcp(mcpId: string) {
  if (!selected.value) return;
  const p = { ...selected.value.profile, assigned_mcps: [...selected.value.profile.assigned_mcps] };
  const idx = p.assigned_mcps.indexOf(mcpId);
  if (idx >= 0) p.assigned_mcps.splice(idx, 1);
  else p.assigned_mcps.push(mcpId);
  await persistAgent(p, true);
}

async function assignAllMcps(selectAll: boolean) {
  if (!selected.value) return;
  const p = {
    ...selected.value.profile,
    assigned_mcps: selectAll ? hub.state.mcps.map((m) => m.id) : [],
  };
  await persistAgent(p, true);
}

async function toggleAgentSkill(skillId: string) {
  if (!selected.value) return;
  const p = { ...selected.value.profile, assigned_skills: [...selected.value.profile.assigned_skills] };
  const idx = p.assigned_skills.indexOf(skillId);
  if (idx >= 0) p.assigned_skills.splice(idx, 1);
  else p.assigned_skills.push(skillId);
  await persistAgent(p, true);
}

async function assignAllSkills(selectAll: boolean) {
  if (!selected.value) return;
  const p = {
    ...selected.value.profile,
    assigned_skills: selectAll ? hubSkills.value.map((s) => s.id) : [],
  };
  await persistAgent(p, true);
}

async function importCurrentUnmanagedMcps() {
  if (!selected.value) return;
  try {
    const cnt = await api.agentImportUnmanagedMcps(selected.value.profile.id);
    hub.notify(`已将 ${selected.value.profile.name} 中的 ${cnt} 个新 MCP 纳入中央仓库`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`导入失败：${String(e)}`, "error");
  }
}

const cloneOpen = ref(false);
const cloneForm = reactive({
  sourceId: "",
  mcps: true,
  skills: true,
  rule: true,
});

function openCloneModal() {
  if (!selected.value) return;
  const candidates = hub.agentsRuntime.filter(
    (x) => x.profile.id !== selected.value!.profile.id,
  );
  const richest = [...candidates].sort(
    (a, b) =>
      b.profile.assigned_mcps.length +
      b.profile.assigned_skills.length -
      (a.profile.assigned_mcps.length + a.profile.assigned_skills.length),
  )[0];
  cloneForm.sourceId = richest?.profile.id ?? candidates[0]?.profile.id ?? "";
  cloneForm.mcps = true;
  cloneForm.skills = true;
  cloneForm.rule = true;
  cloneOpen.value = true;
}

async function runClone(syncNow: boolean) {
  if (!selected.value || !cloneForm.sourceId) return;
  try {
    const res = await api.agentCloneFrom(
      cloneForm.sourceId,
      selected.value.profile.id,
      cloneForm.mcps,
      cloneForm.skills,
      cloneForm.rule,
      syncNow,
    );
    cloneOpen.value = false;
    hub.lastSyncSummary = res;
    if (!syncNow) hub.markPendingSync();
    hub.notify(
      syncNow
        ? `克隆并同步完成（成功 ${res.total_ok}，失败 ${res.total_errors}）`
        : "已克隆配置分配，点击同步即可生效",
      res.total_errors ? "warn" : "success",
    );
    await hub.refresh();
  } catch (e) {
    hub.notify(`克隆失败：${String(e)}`, "error");
  }
}

async function onGranularityChange(e: Event) {
  if (!selected.value) return;
  const val = (e.target as HTMLSelectElement).value as SkillLinkGranularity;
  await persistAgent({ ...selected.value.profile, skill_granularity: val });
}

async function onRuleChange(e: Event) {
  if (!selected.value) return;
  const val = (e.target as HTMLSelectElement).value || null;
  await persistAgent({ ...selected.value.profile, assigned_rule_id: val });
}

async function applyProvider() {
  if (!selected.value || !chosenProviderId.value) return;
  try {
    const res = await api.providerApply(chosenProviderId.value, [selected.value.profile.id]);
    hub.notify(res.logs[0]?.detail || "供应商配置已应用", res.total_errors ? "error" : "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`应用失败：${String(e)}`, "error");
  }
}

async function saveProfilePaths() {
  if (!selected.value) return;
  try {
    await persistAgent({
      ...selected.value.profile,
      name: editProfile.name.trim() || selected.value.profile.name,
      mcp_format: editProfile.mcp_format,
      mcp_config_path: editProfile.mcp_config_path.trim() || null,
      skills_dir: editProfile.skills_dir.trim() || null,
      rules_file: editProfile.rules_file.trim() || null,
      cli_binary: editProfile.cli_binary.trim() || null,
    });
    hub.notify("适配器路径配置已保存", "success");
  } catch (e) {
    hub.notify(`保存失败：${String(e)}`, "error");
  }
}

async function deleteCurrentAgent() {
  if (!selected.value || selected.value.profile.builtin) return;
  const ok = await hub.confirm(
    `确定删除自定义工具适配器「${selected.value.profile.name}」？不会删除本机磁盘上的实际软件文件。`,
    { title: "删除自定义工具", confirmText: "确认删除", danger: true },
  );
  if (!ok) return;
  try {
    await api.agentDelete(selected.value.profile.id);
    hub.selectedAgentId = null;
    hub.notify("已删除自定义工具适配器", "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`删除失败：${String(e)}`, "error");
  }
}

async function openRawConfig() {
  if (!selected.value?.mcp_config_resolved) return;
  try {
    rawContent.value = await api.agentReadRawConfig(selected.value.mcp_config_resolved);
    rawOpen.value = true;
  } catch (e) {
    hub.notify(`读取原配置失败：${String(e)}`, "error");
  }
}

async function copyRaw() {
  try {
    await navigator.clipboard.writeText(rawContent.value);
    hub.notify("已复制原始配置内容", "success");
  } catch {
    /* 忽略 */
  }
}

async function openDiffPreview() {
  if (!selected.value) return;
  try {
    diffPreview.value = await api.agentPreviewMcp(selected.value.profile.id);
    diffOpen.value = true;
  } catch (e) {
    hub.notify(`生成预览失败：${String(e)}`, "error");
  }
}

async function syncCurrent() {
  if (!selected.value) return;
  syncingOne.value = true;
  try {
    const res = await api.agentSyncOne(selected.value.profile.id);
    hub.lastSyncSummary = res;
    hub.notify(
      `${selected.value.profile.name} 同步完成（成功 ${res.total_ok}，跳过 ${res.total_skipped}，失败 ${res.total_errors}）`,
      res.total_errors ? "warn" : "success",
    );
    await hub.refresh();
  } catch (e) {
    hub.notify(`同步失败：${String(e)}`, "error");
  } finally {
    syncingOne.value = false;
  }
}

async function confirmSyncAfterDiff() {
  diffOpen.value = false;
  await syncCurrent();
}

// 新增自定义工具
const newAgentOpen = ref(false);
const newForm = reactive({
  id: "",
  name: "",
  mcp_format: "json_mcp_servers" as AgentProfile["mcp_format"],
  cli_binary: "",
  mcp_config_path: "",
  skills_dir: "",
  rules_file: "",
});

function openNewAgent() {
  newForm.id = "";
  newForm.name = "";
  newForm.mcp_format = "json_mcp_servers";
  newForm.cli_binary = "";
  newForm.mcp_config_path = "";
  newForm.skills_dir = "";
  newForm.rules_file = "";
  newAgentOpen.value = true;
}

async function createCustomAgent() {
  if (!newForm.id.trim() || !newForm.name.trim()) {
    hub.notify("请填写工具 ID 和显示名称", "warn");
    return;
  }
  const badge = newForm.name.trim().slice(0, 3).toUpperCase();
  const profile: AgentProfile = {
    id: newForm.id.trim(),
    name: newForm.name.trim(),
    category: "custom",
    badge,
    color: "#6366f1",
    description: "用户自定义 AI 工具适配器",
    builtin: false,
    enabled: true,
    detect_paths: [newForm.mcp_config_path.trim(), newForm.skills_dir.trim()].filter(Boolean),
    cli_binary: newForm.cli_binary.trim() || null,
    mcp_config_path: newForm.mcp_config_path.trim() || null,
    mcp_format: newForm.mcp_format,
    skills_dir: newForm.skills_dir.trim() || null,
    skill_granularity: "per_skill",
    rules_file: newForm.rules_file.trim() || null,
    env_config_path: null,
    assigned_mcps: [],
    assigned_skills: [],
    assigned_rule_id: null,
    assigned_provider_id: null,
    sync_mcp: true,
    sync_skills: true,
  };
  try {
    await api.agentUpsert(profile);
    newAgentOpen.value = false;
    hub.selectedAgentId = profile.id;
    hub.notify(`已添加自定义工具「${profile.name}」`, "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`创建失败：${String(e)}`, "error");
  }
}
</script>

<style scoped>
.agents-layout {
  height: 100%;
  display: grid;
  grid-template-columns: 264px minmax(0, 1fr);
  overflow: hidden;
}
.agents-list-pane {
  border-right: 1px solid var(--border);
  background: var(--bg-surface);
  display: flex;
  flex-direction: column;
  min-width: 0;
  overflow: hidden;
}
.al-head {
  padding: 12px;
  border-bottom: 1px solid var(--border);
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.al-filters {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.al-items {
  flex: 1;
  overflow-y: auto;
  padding: 8px;
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.al-item {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 9px;
  border: 1px solid transparent;
  border-radius: var(--radius-s);
  background: transparent;
  color: var(--text-1);
  text-align: left;
  cursor: pointer;
  transition: background var(--dur-fast), border-color var(--dur-fast);
}
.al-item:hover {
  background: var(--bg-hover);
}
.al-item.active {
  background: var(--bg-active);
  border-color: rgba(91, 124, 255, 0.3);
}
.al-badge {
  width: 30px;
  height: 30px;
  border-radius: 7px;
  color: #fff;
  font-size: 10.5px;
  font-weight: 700;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}
.al-info {
  flex: 1;
  min-width: 0;
}
.al-name {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 13px;
  font-weight: 600;
}
.dot-on {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: var(--emerald);
  flex-shrink: 0;
}
.al-meta {
  font-size: 11px;
  color: var(--text-3);
}
.amber-txt {
  color: var(--amber);
}
.agent-detail {
  height: 100%;
  min-width: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding: 20px 24px 28px;
}
.ad-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 12px 16px;
  margin-bottom: 16px;
}
.ad-title-block {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  flex: 1 1 280px;
}
.ad-title-block > div {
  min-width: 0;
}
.ad-badge-lg {
  width: 42px;
  height: 42px;
  border-radius: 10px;
  color: #fff;
  font-size: 14px;
  font-weight: 700;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}
.ad-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.ad-title-row h2 {
  margin: 0;
  font-size: 18px;
}
.ad-panel {
  min-width: 0;
}
.panel-bar {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 9px;
  padding: 10px 12px;
  margin-bottom: 12px;
  border-radius: var(--radius-s);
  background: var(--bg-surface);
  border: 1px solid var(--border);
}
.panel-bar-path {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  font-size: 12px;
  color: var(--text-2);
  min-width: 0;
}
.pb-label {
  flex-shrink: 0;
}
.panel-bar-controls {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  flex-wrap: wrap;
}
.gran-select {
  max-width: 100%;
  min-width: 0;
}
.check-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: 10px;
}
.check-card {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 11px 12px;
  border-radius: var(--radius-s);
  border: 1px solid var(--border);
  background: var(--bg-surface);
  cursor: pointer;
  min-width: 0;
  transition: border-color var(--dur-fast), background var(--dur-fast);
}
.check-card:hover {
  border-color: var(--border-strong);
}
.check-card.checked {
  border-color: rgba(91, 124, 255, 0.55);
  background: var(--bg-active);
}
.check-card input {
  margin-top: 2px;
}
.cc-body {
  flex: 1;
  min-width: 0;
}
.cc-top {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.cc-desc {
  margin-top: 4px;
  font-size: 11.5px;
  color: var(--text-2);
}
.raw-code {
  margin: 0;
  padding: 12px;
  border-radius: var(--radius-s);
  background: var(--bg-code);
  border: 1px solid var(--border);
  font-family: var(--font-mono);
  font-size: 12px;
  line-height: 1.55;
  max-height: 440px;
  overflow: auto;
  white-space: pre-wrap;
  word-break: break-all;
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
