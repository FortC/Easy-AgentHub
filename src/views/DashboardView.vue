<template>
  <div class="page">
    <div class="page-header">
      <div>
        <h1 class="page-title">能力中枢总览</h1>
        <p class="page-sub">
          单一真相源统一托管 MCP、Skills、CLI 与全局配置，通过 NTFS 联接 / 软连接分发至全机 AI 工具，告别重复维护。
        </p>
      </div>
      <div class="actions-row">
        <button class="btn" :disabled="discovering" @click="openDiscovery">
          <Icon name="search" :size="14" />
          <span>{{ discovering ? "扫描中…" : "扫描并一键纳管本机配置" }}</span>
        </button>
        <button class="btn btn-primary" :disabled="hub.syncing" @click="hub.syncAll()">
          <Icon name="zap" :size="14" />
          <span>{{ hub.syncing ? "同步中…" : "一键全局同步" }}</span>
        </button>
      </div>
    </div>

    <!-- 关键指标卡 -->
    <div class="kpi-grid">
      <div class="kpi-card" @click="hub.activeTab = 'agents'">
        <div class="kpi-top">
          <span class="kpi-label">已检测 AI 工具</span>
          <span class="kpi-icon c-accent"><Icon name="bot" :size="15" /></span>
        </div>
        <div class="kpi-val">
          {{ hub.dashboard.installed_agents_count }}
          <small>/ {{ hub.dashboard.total_agents_count }}</small>
        </div>
        <div class="kpi-hint">支持 Claude / Codex / Antigravity / ZCode / WorkBuddy 等</div>
      </div>

      <div class="kpi-card" @click="hub.activeTab = 'mcps'">
        <div class="kpi-top">
          <span class="kpi-label">中央托管 MCP</span>
          <span class="kpi-icon c-cyan"><Icon name="plug" :size="15" /></span>
        </div>
        <div class="kpi-val">{{ hub.dashboard.mcp_count }}</div>
        <div class="kpi-hint">自动适配 JSON (mcpServers/servers) 与 TOML 协议</div>
      </div>

      <div class="kpi-card" @click="hub.activeTab = 'skills'">
        <div class="kpi-top">
          <span class="kpi-label">Skills 软连接</span>
          <span class="kpi-icon c-violet"><Icon name="link" :size="15" /></span>
        </div>
        <div class="kpi-val">
          {{ hub.dashboard.active_links_count }}
          <small>链接 · {{ hub.dashboard.skill_hub_count }} 中央</small>
        </div>
        <div class="kpi-hint" :class="{ 'txt-warn': hub.dashboard.duplicate_skill_count > 0 }">
          {{
            hub.dashboard.duplicate_skill_count > 0
              ? `发现 ${hub.dashboard.duplicate_skill_count} 个待纳管/重复副本 Skill`
              : "零重复副本，全工具实时共享"
          }}
        </div>
      </div>

      <div class="kpi-card" @click="hub.activeTab = 'clis'">
        <div class="kpi-top">
          <span class="kpi-label">统一 CLI &amp; 备份</span>
          <span class="kpi-icon c-emerald"><Icon name="terminal" :size="15" /></span>
        </div>
        <div class="kpi-val">
          {{ hub.dashboard.cli_count }}
          <small>CLI · {{ hub.dashboard.backup_count }} 快照</small>
        </div>
        <div class="kpi-hint">
          {{ hub.dashboard.bin_in_user_path ? "中央 bin 已接入用户 PATH" : "可一键注册中央 bin 到用户 PATH" }}
        </div>
      </div>
    </div>

    <!-- 首次 3 步极速上手向导（当中央库尚未初始化时展示） -->
    <div
      v-if="hub.dashboard.mcp_count === 0 || hub.dashboard.skill_hub_count === 0"
      class="card onboard-card"
    >
      <div class="ob-head">
        <div>
          <strong>3 步完成全机 AI 工具统一托管</strong>
          <span class="muted" style="margin-left: 8px; font-size: 12px">
            所有改动前均自动生成备份快照，可随时一键回滚
          </span>
        </div>
        <button class="btn btn-xs btn-primary" :disabled="quickSetupRunning" @click="runOneClickStarter">
          <Icon name="rocket" :size="12" />
          <span>{{ quickSetupRunning ? "处理中…" : "推荐：一键导入 MCP 并去重跨工具 Skill" }}</span>
        </button>
      </div>
      <div class="ob-steps">
        <div class="ob-step" :class="{ done: hub.dashboard.mcp_count > 0 }">
          <span class="ob-num">{{ hub.dashboard.mcp_count > 0 ? "✓" : "1" }}</span>
          <div class="ob-body">
            <strong>导入已有 MCP 服务</strong>
            <p>自动扫描本机 19 款工具，将现有 MCP 统一收归中央仓库</p>
            <button class="btn btn-xs" @click="openDiscovery">扫描并导入</button>
          </div>
        </div>
        <div class="ob-step" :class="{ done: hub.dashboard.skill_hub_count > 0 }">
          <span class="ob-num">{{ hub.dashboard.skill_hub_count > 0 ? "✓" : "2" }}</span>
          <div class="ob-body">
            <strong>合并重复 Skill 为软连接</strong>
            <p>
              当前检出 <strong>{{ hub.dashboard.true_duplicate_skill_count }}</strong> 个跨工具重复项（共 {{ hub.dashboard.duplicate_skill_count }} 个本地副本）
            </p>
            <button
              class="btn btn-xs btn-success"
              :disabled="adoptingAll || hub.dashboard.true_duplicate_skill_count === 0"
              @click="adoptCrossToolDuplicates"
            >
              仅合并跨工具重复项 ({{ hub.dashboard.true_duplicate_skill_count }})
            </button>
          </div>
        </div>
        <div class="ob-step" :class="{ done: hub.dashboard.active_links_count > 1 }">
          <span class="ob-num">3</span>
          <div class="ob-body">
            <strong>一屏矩阵自由分发</strong>
            <p>进入双向矩阵勾选任意工具，支持开启「即时生效」点选即落盘</p>
            <button class="btn btn-xs" @click="hub.activeTab = 'matrix'">打开双向矩阵</button>
          </div>
        </div>
      </div>
    </div>

    <!-- 重复 Skill 精准去重提醒条 -->
    <div v-if="hub.dashboard.true_duplicate_skill_count > 0 || hub.dashboard.duplicate_skill_count > 0" class="alert-banner">
      <div class="ab-left">
        <Icon name="alert" :size="16" />
        <div>
          <strong v-if="hub.dashboard.true_duplicate_skill_count > 0">
            检测到 {{ hub.dashboard.true_duplicate_skill_count }} 个跨工具重复副本 Skill（另有 {{ Math.max(0, hub.dashboard.duplicate_skill_count - hub.dashboard.true_duplicate_skill_count) }} 个单工具本地 Skill）
          </strong>
          <strong v-else>
            检测到 {{ hub.dashboard.duplicate_skill_count }} 个尚未纳管的单工具本地 Skill
          </strong>
          <p>
            推荐先点击「仅合并跨工具重复项」，仅将多处重复的 Skill 自动备份迁入 <code>~/.easy-agenthub/skills</code> 并转为免提权 NTFS Junction 软连接，无心理负担。
          </p>
        </div>
      </div>
      <div class="actions-row">
        <button class="btn btn-sm" @click="hub.activeTab = 'skills'">逐项查看</button>
        <button
          v-if="hub.dashboard.true_duplicate_skill_count > 0"
          class="btn btn-sm btn-primary"
          :disabled="adoptingAll"
          @click="adoptCrossToolDuplicates"
        >
          {{ adoptingAll ? "处理中…" : `仅合并重复项 (${hub.dashboard.true_duplicate_skill_count})` }}
        </button>
        <button
          class="btn btn-sm"
          :disabled="adoptingAll"
          @click="adoptAllDuplicates"
        >
          全量纳管 ({{ hub.dashboard.duplicate_skill_count }})
        </button>
      </div>
    </div>

    <!-- v0.2 高级工作流快捷入口 -->
    <div class="quick-strip">
      <button class="qs-item" @click="hub.activeTab = 'matrix'">
        <Icon name="grid" :size="15" />
        <div>
          <strong>双向分发矩阵</strong>
          <span>一屏网格勾选全部工具</span>
        </div>
      </button>
      <button class="qs-item" @click="hub.activeTab = 'presets'">
        <Icon name="layers" :size="15" />
        <div>
          <strong>场景能力套件 ({{ hub.dashboard.presets_count }})</strong>
          <span>按场景切换，防止 Token 膨胀</span>
        </div>
      </button>
      <button class="qs-item" @click="hub.activeTab = 'projects'">
        <Icon name="folder" :size="15" />
        <div>
          <strong>项目级挂载 ({{ hub.dashboard.project_mounts_count }})</strong>
          <span>仓库专属 .mcp.json 与软连</span>
        </div>
      </button>
      <button class="qs-item" @click="hub.activeTab = 'cloud'">
        <Icon name="cloud" :size="15" />
        <div>
          <strong>云端多机同步</strong>
          <span>填服务器 IP 跨电脑同步 Skills</span>
        </div>
      </button>
    </div>

    <!-- 本机已检测 AI 工具矩阵 -->
    <div class="section-head">
      <div>
        <h3>本机已检测到的 AI 工具（{{ installedAgents.length }}）</h3>
        <span class="muted">点击任意卡片立即配置该工具接入的 MCP、Skills 软连接与全局规则</span>
      </div>
      <button class="btn btn-sm" @click="hub.activeTab = 'agents'">查看全部 {{ hub.agentsRuntime.length }} 款工具</button>
    </div>

    <div class="agent-grid">
      <div
        v-for="item in installedAgents"
        :key="item.profile.id"
        class="agent-card"
        @click="hub.jumpToAgent(item.profile.id)"
      >
        <div class="ac-top">
          <span class="ac-badge" :style="{ background: item.profile.color }">
            {{ item.profile.badge }}
          </span>
          <div class="ac-title-wrap">
            <div class="ac-name">{{ item.profile.name }}</div>
            <div class="ac-cat">{{ categoryLabel(item.profile.category) }} · {{ formatLabel(item.profile.mcp_format) }}</div>
          </div>
          <span class="pill pill-emerald">已检测</span>
        </div>

        <div class="ac-stats">
          <div class="ac-stat">
            <span>MCP</span>
            <strong>{{ item.current_mcp_count }} 现存 / {{ item.profile.assigned_mcps.length }} 托管</strong>
          </div>
          <div class="ac-stat">
            <span>Skills</span>
            <strong>{{ item.linked_skills_count }} 软连 / {{ item.local_only_skills_count }} 本地</strong>
          </div>
        </div>

        <div class="ac-foot">
          <span class="mono truncate faint">{{ item.mcp_config_resolved || item.skills_dir_resolved || "—" }}</span>
          <button
            class="btn btn-xs"
            @click.stop="syncOne(item.profile.id, item.profile.name)"
          >
            同步
          </button>
        </div>
      </div>
    </div>

    <!-- 最近一次同步日志 -->
    <div v-if="hub.lastSyncSummary && hub.lastSyncSummary.logs.length > 0" class="card sync-log-card">
      <div class="section-head" style="margin-bottom: 10px">
        <h3>最近同步日志</h3>
        <span class="pill pill-accent">
          成功 {{ hub.lastSyncSummary.total_ok }} · 跳过 {{ hub.lastSyncSummary.total_skipped }} · 异常 {{ hub.lastSyncSummary.total_errors }}
        </span>
      </div>
      <div class="log-list">
        <div v-for="(l, idx) in hub.lastSyncSummary.logs.slice(0, 20)" :key="idx" class="log-item">
          <span class="pill" :class="l.status === 'ok' ? 'pill-emerald' : l.status === 'error' ? 'pill-rose' : ''">
            {{ l.kind }}
          </span>
          <strong class="log-target">{{ l.target }}</strong>
          <span class="muted">{{ l.detail }}</span>
        </div>
      </div>
    </div>

    <!-- 一键扫描发现弹窗 -->
    <Modal :open="discOpen" title="本机 AI 生态扫描与一键纳管" width="760px" @close="discOpen = false">
      <div v-if="discReport" class="disc-body">
        <div class="disc-summary">
          已检测到 <strong>{{ discReport.installed_agents }}</strong> 款工具，发现
          <strong>{{ discReport.discovered_mcps.length }}</strong> 条 MCP 配置、
          <strong>{{ discReport.discovered_skills.length }}</strong> 个本地 Skill（其中
          <strong>{{ discReport.duplicate_skill_count }}</strong> 个存在多份重复副本）、
          <strong>{{ discReport.discovered_rules.length }}</strong> 个全局规则文件。
        </div>

        <div class="disc-block">
          <div class="disc-head">
            <h4>发现的 MCP 服务（{{ discReport.discovered_mcps.length }}）</h4>
            <button
              v-if="importableMcps.length > 0"
              class="btn btn-xs btn-primary"
              @click="importAllDiscoveredMcps"
            >
              一键全部导入中央 MCP 库（{{ importableMcps.length }}）
            </button>
          </div>
          <div v-if="discReport.discovered_mcps.length === 0" class="muted">暂未扫描到已配置的 MCP 服务。</div>
          <div v-else class="disc-list">
            <div v-for="m in discReport.discovered_mcps" :key="`${m.from_agent_id}-${m.id}`" class="disc-row">
              <div>
                <strong class="mono">{{ m.id }}</strong>
                <span class="pill" style="margin-left: 6px">{{ m.from_agent_name }}</span>
                <div class="faint mono" style="font-size: 11px">
                  {{ m.entry.command || m.entry.url }} {{ m.entry.args.join(" ") }}
                </div>
              </div>
              <span v-if="m.already_in_hub" class="pill pill-emerald">已在中央库</span>
              <button v-else class="btn btn-xs" @click="importOneMcp(m.entry)">导入</button>
            </div>
          </div>
        </div>

        <div class="disc-block">
          <div class="disc-head">
            <h4>发现的本地副本 Skill（{{ discReport.discovered_skills.length }}）</h4>
            <button
              v-if="discReport.discovered_skills.length > 0"
              class="btn btn-xs btn-primary"
              :disabled="adoptingAll"
              @click="adoptAllDuplicates"
            >
              一键全部纳管为软连接
            </button>
          </div>
          <div v-if="discReport.discovered_skills.length === 0" class="muted">所有 Skill 已归入中央软连接管理。</div>
          <div v-else class="disc-list">
            <div v-for="s in discReport.discovered_skills.slice(0, 30)" :key="s.id" class="disc-row">
              <div>
                <strong class="mono">{{ s.id }}</strong>
                <span v-if="s.is_duplicate" class="pill pill-amber" style="margin-left: 6px">重复 {{ s.from_agents.length }} 份</span>
                <span class="faint" style="margin-left: 6px; font-size: 11.5px">{{ s.from_agents.join(", ") }}</span>
              </div>
              <button class="btn btn-xs" @click="adoptOne(s.id)">纳管软连</button>
            </div>
            <div v-if="discReport.discovered_skills.length > 30" class="faint" style="padding: 4px 0; font-size: 11.5px">
              仅预览前 30 项，共 {{ discReport.discovered_skills.length }} 项（可点右上角「一键全部纳管」或在 Skills 页查看全部）。
            </div>
          </div>
        </div>
      </div>
      <template #footer>
        <button class="btn" @click="discOpen = false">完成</button>
      </template>
    </Modal>
  </div>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import Icon from "../components/Icon.vue";
import Modal from "../components/Modal.vue";
import { api } from "../ipc/api";
import { useHubStore } from "../stores/hub";
import type { DiscoveryReport, McpEntry } from "../types";

const hub = useHubStore();
const discovering = ref(false);
const adoptingAll = ref(false);
const quickSetupRunning = ref(false);
const discOpen = ref(false);
const discReport = ref<DiscoveryReport | null>(null);

const installedAgents = computed(() =>
  hub.agentsRuntime.filter((a) => a.installed),
);

const importableMcps = computed(() => {
  if (!discReport.value) return [];
  const seen = new Set<string>();
  const out: McpEntry[] = [];
  for (const item of discReport.value.discovered_mcps) {
    if (!item.already_in_hub && !seen.has(item.id)) {
      seen.add(item.id);
      out.push(item.entry);
    }
  }
  return out;
});

function categoryLabel(cat: string) {
  const map: Record<string, string> = {
    cli: "CLI Agent",
    ide: "AI IDE",
    desktop: "桌面客户端",
    llm: "大模型客户端",
    custom: "自定义工具",
  };
  return map[cat] ?? cat;
}

function formatLabel(fmt: string) {
  const map: Record<string, string> = {
    json_mcp_servers: "JSON mcpServers",
    json_servers: "JSON servers",
    json_mcp: "JSON mcp",
    toml_mcp_servers: "TOML mcp_servers",
  };
  return map[fmt] ?? fmt;
}

async function openDiscovery() {
  discovering.value = true;
  try {
    discReport.value = await api.discoveryScan();
    discOpen.value = true;
  } catch (e) {
    hub.notify(`扫描失败：${String(e)}`, "error");
  } finally {
    discovering.value = false;
  }
}

async function importOneMcp(entry: McpEntry) {
  try {
    await api.discoveryImportMcps([entry], true);
    hub.notify(`已导入 MCP「${entry.id}」并绑定原工具`, "success");
    await hub.refresh();
    discReport.value = await api.discoveryScan();
  } catch (e) {
    hub.notify(`导入失败：${String(e)}`, "error");
  }
}

async function importAllDiscoveredMcps() {
  try {
    const count = await api.discoveryImportMcps(importableMcps.value, true);
    hub.notify(`已一键导入 ${count} 个 MCP 到中央库`, "success");
    await hub.refresh();
    discReport.value = await api.discoveryScan();
  } catch (e) {
    hub.notify(`批量导入失败：${String(e)}`, "error");
  }
}

async function adoptOne(skillId: string) {
  try {
    await api.skillAdopt(skillId);
    hub.notify(`Skill「${skillId}」已纳管并转为软连接`, "success");
    await hub.refresh();
    if (discOpen.value) discReport.value = await api.discoveryScan();
  } catch (e) {
    hub.notify(`纳管失败：${String(e)}`, "error");
  }
}

async function adoptCrossToolDuplicates() {
  adoptingAll.value = true;
  try {
    const logs = await api.skillAdoptAllDuplicates(true);
    const ok = logs.filter((l) => l.status === "ok").length;
    hub.notify(`已精准合并跨工具重复项，完成 ${ok} 处软连接替换（原副本已自动备份）`, "success");
    await hub.refresh();
    if (discOpen.value) discReport.value = await api.discoveryScan();
  } catch (e) {
    hub.notify(`合并失败：${String(e)}`, "error");
  } finally {
    adoptingAll.value = false;
  }
}

async function adoptAllDuplicates() {
  const ok = await hub.confirm(
    `确定将本机全部 ${hub.dashboard.duplicate_skill_count} 个本地 Skill 副本统一迁入中央仓库并原地替换为软连接？\n所有原目录将先自动备份至 ~/.easy-agenthub/backups/。`,
    { title: "全量纳管本地 Skills", confirmText: "确认全量纳管" },
  );
  if (!ok) return;
  adoptingAll.value = true;
  try {
    const logs = await api.skillAdoptAllDuplicates(false);
    const cnt = logs.filter((l) => l.status === "ok").length;
    hub.notify(`已完成批量纳管去重，执行 ${cnt} 项软连接替换（原副本已自动备份）`, "success");
    await hub.refresh();
    if (discOpen.value) discReport.value = await api.discoveryScan();
  } catch (e) {
    hub.notify(`批量纳管失败：${String(e)}`, "error");
  } finally {
    adoptingAll.value = false;
  }
}

async function runOneClickStarter() {
  quickSetupRunning.value = true;
  try {
    const rep = await api.discoveryScan();
    const seen = new Set<string>();
    const newMcps: McpEntry[] = [];
    for (const item of rep.discovered_mcps) {
      if (!item.already_in_hub && !seen.has(item.id)) {
        seen.add(item.id);
        newMcps.push(item.entry);
      }
    }
    let mcpImported = 0;
    if (newMcps.length > 0) {
      mcpImported = await api.discoveryImportMcps(newMcps, true);
    }
    let skillActions = 0;
    if (rep.duplicate_skill_count > 0) {
      const logs = await api.skillAdoptAllDuplicates(true);
      skillActions = logs.filter((l) => l.status === "ok").length;
    }
    hub.notify(
      `快速初始化完成：导入 ${mcpImported} 个 MCP，完成 ${skillActions} 处重复 Skill 软连接去重`,
      "success",
    );
    await hub.refresh();
  } catch (e) {
    hub.notify(`初始化失败：${String(e)}`, "error");
  } finally {
    quickSetupRunning.value = false;
  }
}

async function syncOne(id: string, name: string) {
  try {
    const res = await api.agentSyncOne(id);
    hub.lastSyncSummary = res;
    hub.notify(`${name} 同步完成（成功 ${res.total_ok}，跳过 ${res.total_skipped}）`, res.total_errors ? "warn" : "success");
    await hub.refresh();
  } catch (e) {
    hub.notify(`${name} 同步失败：${String(e)}`, "error");
  }
}
</script>

<style scoped>
.kpi-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 12px;
  margin-bottom: 18px;
}
.kpi-card {
  background: var(--bg-surface);
  border: 1px solid var(--border);
  border-radius: var(--radius-m);
  padding: 15px 16px;
  cursor: pointer;
  transition: border-color var(--dur-fast), transform var(--dur-fast);
}
.kpi-card:hover {
  border-color: var(--border-strong);
  transform: translateY(-1px);
}
.kpi-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
}
.kpi-label {
  font-size: 12px;
  color: var(--text-2);
  font-weight: 500;
}
.kpi-icon {
  width: 28px;
  height: 28px;
  border-radius: 7px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.c-accent { background: var(--accent-soft); color: var(--accent); }
.c-cyan { background: var(--cyan-soft); color: var(--cyan); }
.c-violet { background: var(--violet-soft); color: var(--violet); }
.c-emerald { background: var(--emerald-soft); color: var(--emerald); }
.kpi-val {
  font-size: 24px;
  font-weight: 700;
  line-height: 1.2;
}
.kpi-val small {
  font-size: 12px;
  font-weight: 500;
  color: var(--text-3);
  margin-left: 4px;
}
.kpi-hint {
  margin-top: 6px;
  font-size: 11.5px;
  color: var(--text-3);
}
.txt-warn {
  color: var(--amber);
}
.onboard-card {
  margin-bottom: 16px;
  border-color: rgba(91, 124, 255, 0.35);
}
.ob-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  flex-wrap: wrap;
  margin-bottom: 12px;
}
.ob-steps {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 10px;
}
.ob-step {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 11px 12px;
  border-radius: var(--radius-s);
  background: var(--bg-elevated);
  border: 1px solid var(--border);
}
.ob-step.done {
  border-color: rgba(52, 211, 153, 0.45);
}
.ob-num {
  width: 22px;
  height: 22px;
  border-radius: 50%;
  background: var(--accent-soft);
  color: var(--accent);
  font-size: 12px;
  font-weight: 700;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}
.ob-step.done .ob-num {
  background: var(--emerald-soft);
  color: var(--emerald);
}
.ob-body strong {
  font-size: 13px;
}
.ob-body p {
  margin: 3px 0 8px;
  font-size: 11.5px;
  color: var(--text-2);
}
.alert-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 12px 16px;
  padding: 14px 16px;
  margin-bottom: 18px;
  border-radius: var(--radius-m);
  border: 1px solid rgba(251, 191, 36, 0.35);
  background: var(--amber-soft);
}
.ab-left {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  color: var(--amber);
  min-width: 0;
  flex: 1 1 360px;
}
.ab-left > svg {
  flex-shrink: 0;
  margin-top: 2px;
}
.ab-left > div {
  min-width: 0;
}
.ab-left strong {
  color: var(--text-1);
  font-size: 13.5px;
}
.ab-left p {
  margin: 3px 0 0;
  font-size: 12px;
  color: var(--text-2);
}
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
  font-weight: 600;
}
.quick-strip {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 10px;
  margin-bottom: 18px;
}
.qs-item {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 11px 13px;
  border-radius: var(--radius-s);
  border: 1px solid var(--border);
  background: var(--bg-surface);
  color: var(--text-1);
  text-align: left;
  cursor: pointer;
  transition: border-color var(--dur-fast), background var(--dur-fast);
}
.qs-item:hover {
  border-color: var(--accent);
  background: var(--bg-active);
}
.qs-item strong {
  display: block;
  font-size: 12.5px;
}
.qs-item span {
  display: block;
  font-size: 11px;
  color: var(--text-3);
}
.agent-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
  gap: 12px;
}
.agent-card {
  background: var(--bg-surface);
  border: 1px solid var(--border);
  border-radius: var(--radius-m);
  padding: 14px;
  display: flex;
  flex-direction: column;
  gap: 11px;
  cursor: pointer;
  transition: border-color var(--dur-fast), transform var(--dur-fast);
}
.agent-card:hover {
  border-color: var(--accent);
  transform: translateY(-1px);
}
.ac-top {
  display: flex;
  align-items: center;
  gap: 10px;
}
.ac-badge {
  width: 34px;
  height: 34px;
  border-radius: 8px;
  color: #fff;
  font-weight: 700;
  font-size: 11.5px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
}
.ac-title-wrap {
  flex: 1;
  min-width: 0;
}
.ac-name {
  font-weight: 600;
  font-size: 13.5px;
}
.ac-cat {
  font-size: 11.5px;
  color: var(--text-3);
}
.ac-stats {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 8px;
}
.ac-stat {
  background: var(--bg-elevated);
  border: 1px solid var(--border);
  border-radius: var(--radius-s);
  padding: 7px 9px;
  display: flex;
  flex-direction: column;
  font-size: 11.5px;
  color: var(--text-3);
  min-width: 0;
}
.ac-stat strong {
  color: var(--text-1);
  font-size: 12px;
  margin-top: 2px;
}
.ac-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 11px;
  min-width: 0;
}
.ac-foot > span {
  flex: 1;
  min-width: 0;
}
.sync-log-card {
  margin-top: 18px;
}
.log-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}
.log-item {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px 8px;
  font-size: 12px;
  min-width: 0;
}
.log-target {
  min-width: 140px;
}
.disc-summary {
  padding: 10px 12px;
  border-radius: var(--radius-s);
  background: var(--bg-elevated);
  border: 1px solid var(--border);
  margin-bottom: 14px;
  font-size: 12.5px;
}
.disc-block {
  margin-bottom: 16px;
}
.disc-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 8px;
}
.disc-head h4 {
  margin: 0;
  font-size: 13.5px;
}
.disc-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: 220px;
  overflow-y: auto;
}
.disc-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 8px 10px;
  border-radius: var(--radius-s);
  background: var(--bg-elevated);
  border: 1px solid var(--border);
}
.disc-row > div {
  min-width: 0;
  flex: 1;
}
@media (max-width: 1140px) {
  .kpi-grid,
  .quick-strip {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .ob-steps {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
