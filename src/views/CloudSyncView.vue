<template>
  <div class="page">
    <div class="page-header">
      <div>
        <h1 class="page-title">云端多机同步中心</h1>
        <p class="page-sub">
          输入自建云端服务器 IP 地址即可跨电脑双向同步 Skills、全局规则与脱敏配置，支持逐项挑选「下载到本地」或「推送到云端」。
        </p>
      </div>
      <div class="actions-row">
        <button class="btn btn-sm" @click="guideOpen = true">
          <Icon name="server" :size="13" /> 自建服务端指南
        </button>
        <button
          v-if="connected"
          class="btn btn-sm"
          :disabled="loadingOverview || busy"
          @click="refreshOverview"
        >
          <Icon name="sync" :size="13" :class="{ spin: loadingOverview }" />
          <span>{{ loadingOverview ? "比对中…" : "刷新比对" }}</span>
        </button>
      </div>
    </div>

    <!-- 连接状态摘要条（已连接且收起配置面板时展示） -->
    <div v-if="connected && !configExpanded" class="card conn-bar">
      <div class="cb-left">
        <span class="status-dot is-ok" />
        <div style="min-width: 0">
          <div class="cb-title">
            <strong>已连接云端</strong>
            <code class="mono">{{ overview?.resolved_url || connInfo?.resolved_url }}</code>
            <span class="pill pill-accent">空间: {{ form.namespace }}</span>
            <span v-if="connInfo" class="pill pill-emerald">{{ connInfo.latency_ms }} ms</span>
            <span v-if="overview" class="pill">
              云端已用 {{ formatBytes(overview.storage_bytes) }} / {{ formatBytes(overview.quota_bytes) }}
            </span>
          </div>
          <div class="faint" style="font-size: 11.5px; margin-top: 2px">
            本机标识：{{ form.device_name }}
            <template v-if="hub.settings.cloud_sync.last_cloud_sync_at">
              · 上次同步：{{ hub.settings.cloud_sync.last_cloud_sync_at }}
            </template>
          </div>
        </div>
      </div>
      <div class="actions-row">
        <button class="btn btn-xs" @click="configExpanded = true">修改服务器配置</button>
      </div>
    </div>

    <!-- 服务器连接配置面板 -->
    <div v-if="!connected || configExpanded" class="card conn-card">
      <div class="cc-head">
        <div style="display: flex; align-items: center; gap: 8px">
          <Icon name="cloud" :size="16" />
          <strong>云端同步服务器配置</strong>
          <span v-if="connected" class="pill pill-emerald">已连接</span>
          <span v-else class="pill">未连接</span>
        </div>
        <button v-if="connected" class="btn btn-xs" @click="configExpanded = false">收起配置</button>
      </div>

      <div class="form-row">
        <div class="form-group">
          <label class="form-label">云端服务器 IP 地址或完整 URL</label>
          <input
            v-model="form.server_url"
            class="input mono"
            placeholder="例如 192.168.1.100 或 http://your-server/agenthub-sync"
            @keydown.enter="saveAndConnect"
          />
          <span class="faint" style="font-size: 11px">
            直接填服务器 IP 即可，客户端将自动探测 <code>/agenthub-sync</code> 与 <code>:9446</code> 同步端口。
          </span>
        </div>
        <div class="form-group">
          <label class="form-label">访问令牌（Sync Token，仅保存在本机 settings.json）</label>
          <div style="display: flex; gap: 6px">
            <input
              v-model="form.token"
              :type="showToken ? 'text' : 'password'"
              class="input mono"
              placeholder="粘贴服务端 /etc/agenthub-sync/server.env 中的令牌"
              @keydown.enter="saveAndConnect"
            />
            <button
              class="btn btn-sm"
              type="button"
              :title="showToken ? '隐藏令牌' : '显示令牌'"
              @click="showToken = !showToken"
            >
              <Icon :name="showToken ? 'eyeOff' : 'eye'" :size="13" />
            </button>
            <button
              v-if="form.token"
              class="btn btn-sm"
              type="button"
              title="复制令牌以便在其他电脑粘贴"
              @click="copyToken"
            >
              <Icon name="copy" :size="13" />
            </button>
          </div>
        </div>
      </div>

      <div class="form-row">
        <div class="form-group">
          <label class="form-label">同步空间（Namespace，用于多套环境隔离，默认 default）</label>
          <div style="display: flex; gap: 6px">
            <input
              v-model="form.namespace"
              class="input mono"
              placeholder="default"
              list="cloud-ns-list"
            />
            <datalist id="cloud-ns-list">
              <option v-for="ns in availableNamespaces" :key="ns" :value="ns" />
            </datalist>
          </div>
        </div>
        <div class="form-group">
          <label class="form-label">本机设备名称（推送到云端时标记来源电脑）</label>
          <input
            v-model="form.device_name"
            class="input"
            placeholder="例如 公司电脑 / 家里台式机 / MacBook"
          />
        </div>
      </div>

      <div class="toggle-row" style="margin-bottom: 14px">
        <div>
          <div style="font-weight: 500">从云端下载 Skill 后默认自动软连到本机 AI 工具</div>
          <div class="faint" style="font-size: 11.5px">
            下载时仍可在确认弹窗中自由增减目标工具，覆盖本机同名 Skill 前会自动生成备份快照
          </div>
        </div>
        <label class="switch">
          <input v-model="form.auto_link_after_pull" type="checkbox" />
          <span class="switch-track" />
        </label>
      </div>

      <div v-if="connError" class="err-banner">
        <Icon name="alert" :size="14" />
        <span>{{ connError }}</span>
      </div>

      <div class="actions-row" style="justify-content: space-between">
        <span class="faint" style="font-size: 11.5px">
          多台电脑填写相同的服务器 IP + 访问令牌 + 同步空间，即可实时互传 Skills 与脱敏配置。
        </span>
        <div class="actions-row">
          <button class="btn btn-sm" :disabled="connecting" @click="saveConfigOnly">
            仅保存配置
          </button>
          <button class="btn btn-sm btn-primary" :disabled="connecting" @click="saveAndConnect">
            <Icon name="zap" :size="13" />
            <span>{{ connecting ? "连接探测中…" : "保存并连接云端" }}</span>
          </button>
        </div>
      </div>
    </div>

    <!-- 已连接主工作区 -->
    <template v-if="connected && overview">
      <!-- 顶部双向同步汇总 KPI & 一键快捷区 -->
      <div class="sync-summary-grid">
        <div class="card sum-card" @click="statusFilter = 'local_only'">
          <span class="faint" style="font-size: 11.5px">仅本机存在（待推送）</span>
          <strong class="sum-val c-amber">{{ overview.local_only_count }}</strong>
        </div>
        <div class="card sum-card" @click="statusFilter = 'cloud_only'">
          <span class="faint" style="font-size: 11.5px">仅云端存在（可下载）</span>
          <strong class="sum-val c-cyan">{{ overview.cloud_only_count }}</strong>
        </div>
        <div class="card sum-card" @click="statusFilter = 'diff'">
          <span class="faint" style="font-size: 11.5px">两端有差异</span>
          <strong class="sum-val c-violet">{{ overview.diff_count }}</strong>
        </div>
        <div class="card sum-card" @click="statusFilter = 'synced'">
          <span class="faint" style="font-size: 11.5px">两端已完全一致</span>
          <strong class="sum-val c-emerald">{{ overview.synced_count }}</strong>
        </div>
      </div>

      <!-- 脱敏配置（MCP / 套件 / CLI / 全局规则）同步条 -->
      <div class="card cfg-sync-bar">
        <div class="cfg-info">
          <div style="display: flex; align-items: center; gap: 8px; flex-wrap: wrap">
            <Icon name="sliders" :size="15" />
            <strong>中央配置与全局规则同步</strong>
            <span class="pill pill-emerald">自动脱敏，绝不传 API Key</span>
          </div>
          <div class="cfg-meta-row">
            <span>
              本机：<strong>{{ overview.local_mcp_count }}</strong> MCP ·
              <strong>{{ overview.local_preset_count }}</strong> 套件 ·
              <strong>{{ overview.local_cli_count }}</strong> CLI ·
              <strong>{{ overview.local_rule_count }}</strong> 规则
            </span>
            <span class="faint">|</span>
            <span v-if="overview.cloud_config.exists">
              云端：<strong>{{ overview.cloud_config.mcp_count }}</strong> MCP ·
              <strong>{{ overview.cloud_config.preset_count }}</strong> 套件 ·
              <strong>{{ overview.cloud_config.cli_count }}</strong> CLI ·
              <strong>{{ overview.cloud_config.rule_count }}</strong> 规则
              <span class="faint">
                （{{ formatIsoShort(overview.cloud_config.updated_at) }}
                <template v-if="overview.cloud_config.device_name">
                  · {{ overview.cloud_config.device_name }}
                </template>
                ）
              </span>
            </span>
            <span v-else class="faint">云端暂无配置快照</span>
          </div>
        </div>
        <div class="actions-row">
          <button class="btn btn-sm" :disabled="busy" @click="pushConfig">
            <Icon name="upload" :size="13" /> 推送配置与规则到云端
          </button>
          <button
            class="btn btn-sm btn-success"
            :disabled="busy || !overview.cloud_config.exists"
            @click="openPullConfigModal"
          >
            <Icon name="download" :size="13" /> 从云端下载合并配置
          </button>
        </div>
      </div>

      <!-- Skills 多电脑比对与选择性推送/下载列表 -->
      <div class="card skills-panel">
        <div class="sp-head">
          <div style="display: flex; align-items: center; gap: 8px; flex-wrap: wrap">
            <Icon name="sparkles" :size="15" />
            <strong>Skills 云端双向同步（共 {{ overview.skills.length }} 项）</strong>
          </div>
          <div class="actions-row">
            <button
              class="btn btn-sm btn-primary"
              :disabled="busy || pushableChangedIds.length === 0"
              @click="confirmQuickPushAll"
            >
              <Icon name="upload" :size="13" />
              <span>一键推送本地变更 ({{ pushableChangedIds.length }})</span>
            </button>
            <button
              class="btn btn-sm btn-success"
              :disabled="busy || pullableChangedIds.length === 0"
              @click="openPullModal(pullableChangedIds)"
            >
              <Icon name="download" :size="13" />
              <span>一键下载云端变更 ({{ pullableChangedIds.length }})</span>
            </button>
          </div>
        </div>

        <div class="sp-filters">
          <input
            v-model="search"
            class="input input-sm"
            style="width: 240px"
            placeholder="搜索 Skill 名称、描述或来源设备…"
          />
          <div class="seg-tabs seg-tabs-sm">
            <button class="seg-tab" :class="{ active: statusFilter === 'all' }" @click="statusFilter = 'all'">
              全部 ({{ overview.skills.length }})
            </button>
            <button class="seg-tab" :class="{ active: statusFilter === 'local_only' }" @click="statusFilter = 'local_only'">
              仅本地 ({{ overview.local_only_count }})
            </button>
            <button class="seg-tab" :class="{ active: statusFilter === 'cloud_only' }" @click="statusFilter = 'cloud_only'">
              仅云端 ({{ overview.cloud_only_count }})
            </button>
            <button class="seg-tab" :class="{ active: statusFilter === 'diff' }" @click="statusFilter = 'diff'">
              有差异 ({{ overview.diff_count }})
            </button>
            <button class="seg-tab" :class="{ active: statusFilter === 'synced' }" @click="statusFilter = 'synced'">
              已一致 ({{ overview.synced_count }})
            </button>
          </div>
        </div>

        <!-- 批量选择操作栏 -->
        <div class="sp-batch">
          <div class="actions-row">
            <button class="btn btn-xs" @click="selectAllFiltered">
              全选当前 ({{ filteredSkills.length }})
            </button>
            <button
              v-if="pushableChangedIds.length > 0"
              class="btn btn-xs"
              @click="selectedIds = [...pushableChangedIds]"
            >
              选待推送 ({{ pushableChangedIds.length }})
            </button>
            <button
              v-if="pullableChangedIds.length > 0"
              class="btn btn-xs"
              @click="selectedIds = [...pullableChangedIds]"
            >
              选待下载 ({{ pullableChangedIds.length }})
            </button>
            <button v-if="selectedIds.length > 0" class="btn btn-xs" @click="selectedIds = []">
              清空 ({{ selectedIds.length }})
            </button>
          </div>
          <div v-if="selectedIds.length > 0" class="actions-row">
            <button
              class="btn btn-xs btn-primary"
              :disabled="busy || selectedPushable.length === 0"
              @click="pushSkills(selectedPushable)"
            >
              <Icon name="upload" :size="12" />
              推送所选到云端 ({{ selectedPushable.length }})
            </button>
            <button
              class="btn btn-xs btn-success"
              :disabled="busy || selectedPullable.length === 0"
              @click="openPullModal(selectedPullable)"
            >
              <Icon name="download" :size="12" />
              下载所选到本地 ({{ selectedPullable.length }})
            </button>
            <button
              class="btn btn-xs btn-danger"
              :disabled="busy || selectedDeletable.length === 0"
              @click="confirmDeleteCloud(selectedDeletable)"
            >
              <Icon name="trash" :size="12" />
              删云端 ({{ selectedDeletable.length }})
            </button>
          </div>
        </div>

        <div v-if="filteredSkills.length === 0" class="empty-state" style="margin-top: 8px">
          <h4>当前筛选下暂无 Skill</h4>
          <p>切换到「全部」查看全部本机与云端 Skill，或在「Skills 软连接」中先导入/创建 Skill。</p>
        </div>

        <div v-else class="diff-list">
          <div
            v-for="s in filteredSkills"
            :key="s.id"
            class="diff-row"
            :class="{ 'is-selected': selectedIds.includes(s.id) }"
          >
            <input
              type="checkbox"
              :checked="selectedIds.includes(s.id)"
              @change="toggleSelect(s.id)"
            />
            <div class="dr-main">
              <div class="dr-top">
                <strong class="mono">{{ s.id }}</strong>
                <span class="pill" :class="statusClass(s.status)">
                  {{ statusLabel(s.status) }}
                </span>
                <span
                  v-if="s.has_local && !s.in_hub"
                  class="pill pill-amber"
                  title="当前仅在某个 AI 工具目录中，推送到云端时将自动无损复制入中央仓库"
                >
                  未纳管·推送时自动入库
                </span>
              </div>
              <div class="faint truncate" style="font-size: 11.5px; margin-top: 2px">
                {{ s.description || "无 SKILL.md 描述" }}
              </div>
              <div class="dr-sides">
                <span class="side-tag">
                  <strong>本地：</strong>
                  <template v-if="s.has_local">
                    {{ s.local_file_count }} 文件 · {{ formatBytes(s.local_size_bytes) }}
                    <template v-if="s.local_modified_at"> · {{ s.local_modified_at }}</template>
                  </template>
                  <span v-else class="faint">暂无</span>
                </span>
                <span class="side-tag">
                  <strong>云端：</strong>
                  <template v-if="s.has_cloud">
                    {{ s.cloud_file_count }} 文件 · {{ formatBytes(s.cloud_size_bytes) }}
                    <template v-if="s.cloud_updated_at"> · {{ s.cloud_updated_at }}</template>
                    <span v-if="s.cloud_device_name" class="pill" style="margin-left: 4px; padding: 0 6px">
                      {{ s.cloud_device_name }}
                    </span>
                  </template>
                  <span v-else class="faint">暂无</span>
                </span>
              </div>
            </div>

            <div class="actions-row" style="flex-shrink: 0">
              <button
                v-if="s.has_local"
                class="btn btn-xs"
                :class="s.status === 'local_only' || s.status === 'local_newer' || s.status === 'modified' ? 'btn-primary' : ''"
                :disabled="busy"
                title="将本机版本推送保存到云端"
                @click="pushSkills([s.id])"
              >
                <Icon name="upload" :size="12" />
                {{ s.status === "synced" ? "重推" : "推送" }}
              </button>
              <button
                v-if="s.has_cloud"
                class="btn btn-xs"
                :class="s.status === 'cloud_only' || s.status === 'cloud_newer' || s.status === 'modified' ? 'btn-success' : ''"
                :disabled="busy"
                title="从云端下载覆盖到本地中央仓库（覆盖前自动备份）"
                @click="openPullModal([s.id])"
              >
                <Icon name="download" :size="12" />
                {{ s.status === "synced" ? "重下" : "下载" }}
              </button>
              <button
                v-if="s.has_cloud"
                class="btn btn-xs btn-danger"
                :disabled="busy"
                title="仅从云端移除该 Skill（不影响本机文件）"
                @click="confirmDeleteCloud([s.id])"
              >
                <Icon name="trash" :size="12" />
              </button>
            </div>
          </div>
        </div>
      </div>

      <!-- 最近云同步执行结果日志 -->
      <div v-if="lastBatch && lastBatch.logs.length > 0" class="card log-card">
        <div class="cc-head" style="margin-bottom: 8px">
          <strong>最近云同步记录</strong>
          <div class="actions-row">
            <span class="pill pill-emerald">成功 {{ lastBatch.total_ok }}</span>
            <span v-if="lastBatch.total_errors > 0" class="pill pill-rose">
              失败 {{ lastBatch.total_errors }}
            </span>
            <button class="btn btn-xs" @click="lastBatch = null">清除</button>
          </div>
        </div>
        <div class="log-list">
          <div v-for="(l, idx) in lastBatch.logs" :key="idx" class="log-row">
            <span
              class="pill"
              :class="l.status === 'ok' ? 'pill-emerald' : l.status === 'error' ? 'pill-rose' : ''"
            >
              {{ l.action }}
            </span>
            <strong class="mono">{{ l.id }}</strong>
            <span class="muted">{{ l.detail }}</span>
          </div>
        </div>
      </div>
    </template>

    <!-- 下载 Skill 选项弹窗（选择下载后是否自动软连到本机 AI 工具） -->
    <Modal
      :open="pullModalOpen"
      :title="`从云端下载 ${pullTargetIds.length} 个 Skill 到本地`"
      width="580px"
      @close="pullModalOpen = false"
    >
      <p class="muted" style="margin: 0 0 10px; font-size: 12.5px">
        下载文件会经逐文件与整包 SHA-256 双重校验后写入中央仓库 <code>~/.easy-agenthub/skills/</code>；若本机已存在同名 Skill，覆写前会自动备份到 <code>backups/</code>。
      </p>
      <div class="pull-preview-chips">
        <span v-for="id in pullTargetIds.slice(0, 18)" :key="id" class="pill pill-cyan mono">
          {{ id }}
        </span>
        <span v-if="pullTargetIds.length > 18" class="faint" style="font-size: 11.5px">
          等共 {{ pullTargetIds.length }} 项
        </span>
      </div>

      <div class="toggle-row" style="margin: 12px 0 10px">
        <div>
          <div style="font-weight: 500">下载完成后立即软连到所选本机 AI 工具</div>
          <div class="faint" style="font-size: 11.5px">
            Windows 采用免提权 NTFS Junction，下载完即可在 Claude Code / Codex / Antigravity 等工具中直接使用
          </div>
        </div>
        <label class="switch">
          <input v-model="pullAutoLink" type="checkbox" />
          <span class="switch-track" />
        </label>
      </div>

      <div v-if="pullAutoLink" class="agent-pick-wrap">
        <div class="actions-row" style="justify-content: space-between; margin-bottom: 6px">
          <span class="form-label">目标 AI 工具（默认已勾选本机已安装工具）</span>
          <div class="actions-row">
            <button class="btn btn-xs" @click="pickInstalledAgents">全选已安装</button>
            <button class="btn btn-xs" @click="pullLinkAgents = []">清空</button>
          </div>
        </div>
        <div class="chip-wrap">
          <label
            v-for="a in agentsWithSkillsDir"
            :key="a.profile.id"
            class="agent-chip"
            :class="{ checked: pullLinkAgents.includes(a.profile.id) }"
          >
            <input
              type="checkbox"
              :checked="pullLinkAgents.includes(a.profile.id)"
              @change="togglePullAgent(a.profile.id)"
            />
            <span>{{ a.profile.name }}</span>
            <span v-if="a.installed" class="pill pill-emerald" style="padding: 0 5px">已装</span>
          </label>
        </div>
      </div>

      <template #footer>
        <button class="btn" @click="pullModalOpen = false">取消</button>
        <button class="btn btn-primary" :disabled="busy" @click="executePullSkills">
          <Icon name="download" :size="13" />
          <span>{{ busy ? "下载校验中…" : `立即下载到本地 (${pullTargetIds.length})` }}</span>
        </button>
      </template>
    </Modal>

    <!-- 下载合并配置确认弹窗 -->
    <Modal
      :open="pullCfgModalOpen"
      title="从云端下载合并配置与全局规则"
      width="520px"
      @close="pullCfgModalOpen = false"
    >
      <p class="muted" style="margin: 0 0 12px; font-size: 12.5px">
        将把云端的脱敏 MCP 定义、场景能力套件、CLI 定义、工具分配关系及全局规则文件合并到本机中央仓库。本机已填写的真实 API Key 与 Token 将完整保留，不会被 <code>${ENV}</code> 占位符覆盖。
      </p>
      <div class="toggle-row">
        <div>
          <div style="font-weight: 500">合并后立即执行一次全机同步</div>
          <div class="faint" style="font-size: 11.5px">
            同步写入各 AI 工具配置文件并刷新软连接（写入前自动生成备份快照）
          </div>
        </div>
        <label class="switch">
          <input v-model="pullCfgSyncAfter" type="checkbox" />
          <span class="switch-track" />
        </label>
      </div>
      <template #footer>
        <button class="btn" @click="pullCfgModalOpen = false">取消</button>
        <button class="btn btn-primary" :disabled="busy" @click="executePullConfig">
          {{ busy ? "合并中…" : "确认下载并合并" }}
        </button>
      </template>
    </Modal>

    <!-- 自建服务端一键部署说明弹窗 -->
    <Modal :open="guideOpen" title="自建云端同步服务端 · 一键部署指南" width="720px" @close="guideOpen = false">
      <p class="muted" style="margin: 0 0 12px; font-size: 12.5px">
        本软件不绑定任何中心化云端，仓库 <code>server/agenthub-sync/</code> 内置零依赖 Python 3 服务端与 4 种一键部署程序，30 秒即可在任意服务器、NAS 或局域网电脑完成私有搭建。
      </p>
      <div class="guide-block">
        <div class="guide-head">
          <span class="form-label">方式一：Linux 服务器一行命令一键安装（自动装 systemd + 生成令牌）</span>
          <button class="btn btn-xs" @click="copyText(CMD_CURL_INSTALL)">
            <Icon name="copy" :size="11" /> 复制命令
          </button>
        </div>
        <pre class="code-box selectable"><code>{{ CMD_CURL_INSTALL }}</code></pre>
      </div>
      <div class="guide-block">
        <div class="guide-head">
          <span class="form-label">方式二：本机 SSH 远程一键部署向导（Windows / macOS / Linux 通用）</span>
          <button class="btn btn-xs" @click="copyText(CMD_SSH_DEPLOY)">
            <Icon name="copy" :size="11" /> 复制命令
          </button>
        </div>
        <pre class="code-box selectable"><code>{{ CMD_SSH_DEPLOY }}</code></pre>
      </div>
      <div class="guide-block">
        <div class="guide-head">
          <span class="form-label">方式三：Docker Compose 一键启动（适合 NAS / 容器服务器）</span>
          <button class="btn btn-xs" @click="copyText(CMD_DOCKER)">
            <Icon name="copy" :size="11" /> 复制命令
          </button>
        </div>
        <pre class="code-box selectable"><code>{{ CMD_DOCKER }}</code></pre>
      </div>
      <div class="guide-block">
        <div class="form-label">方式四：无服务器？局域网电脑直接双击启动</div>
        <pre class="code-box selectable"><code># Windows：直接双击 server/agenthub-sync/start-local.bat
# macOS / Linux：运行 bash server/agenthub-sync/start-local.sh
# 首次运行自动生成持久化令牌并显示本机局域网 IP，客户端填该 IP 即可同步。</code></pre>
      </div>
      <template #footer>
        <button class="btn" @click="api.openUrl('https://github.com/FortC/Easy-AgentHub/tree/main/server/agenthub-sync')">
          <Icon name="external" :size="12" /> 查看服务端源码与 Nginx 配置
        </button>
        <button class="btn btn-primary" @click="guideOpen = false">我知道了</button>
      </template>
    </Modal>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from "vue";
import Icon from "../components/Icon.vue";
import Modal from "../components/Modal.vue";
import { api, formatBytes } from "../ipc/api";
import { useHubStore } from "../stores/hub";
import type {
  CloudBatchResult,
  CloudConnectionInfo,
  CloudOverview,
  CloudSyncConfig,
} from "../types";

const hub = useHubStore();

const form = reactive<CloudSyncConfig>({
  server_url: hub.settings.cloud_sync?.server_url ?? "",
  resolved_url: hub.settings.cloud_sync?.resolved_url ?? null,
  token: hub.settings.cloud_sync?.token ?? "",
  namespace: hub.settings.cloud_sync?.namespace || "default",
  device_name: hub.settings.cloud_sync?.device_name || "My-PC",
  auto_link_after_pull: hub.settings.cloud_sync?.auto_link_after_pull ?? true,
  last_cloud_sync_at: hub.settings.cloud_sync?.last_cloud_sync_at ?? null,
});

watch(
  () => hub.settings.cloud_sync,
  (cs) => {
    if (!cs) return;
    form.server_url = cs.server_url ?? "";
    form.resolved_url = cs.resolved_url ?? null;
    form.token = cs.token ?? "";
    form.namespace = cs.namespace || "default";
    form.device_name = cs.device_name || "My-PC";
    form.auto_link_after_pull = cs.auto_link_after_pull ?? true;
    form.last_cloud_sync_at = cs.last_cloud_sync_at ?? null;
  },
  { deep: true },
);

const showToken = ref(false);
const configExpanded = ref(true);
const connecting = ref(false);
const loadingOverview = ref(false);
const busy = ref(false);
const connError = ref("");
const connInfo = ref<CloudConnectionInfo | null>(null);
const overview = ref<CloudOverview | null>(null);
const lastBatch = ref<CloudBatchResult | null>(null);
const guideOpen = ref(false);

const CMD_CURL_INSTALL =
  "curl -fsSL https://raw.githubusercontent.com/FortC/Easy-AgentHub/main/server/agenthub-sync/deploy/quick-install.sh | sudo bash";
const CMD_SSH_DEPLOY =
  "python server/agenthub-sync/deploy/oneclick_deploy.py --host <服务器IP> --user root";
const CMD_DOCKER =
  'cd server/agenthub-sync && AGENTHUB_SYNC_TOKEN="替换为至少12位自定义密钥" docker compose up -d';

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text);
    hub.notify("已复制部署命令到剪贴板", "success");
  } catch {
    /* 忽略 */
  }
}

const search = ref("");
const statusFilter = ref<"all" | "local_only" | "cloud_only" | "diff" | "synced">("all");
const selectedIds = ref<string[]>([]);

const connected = computed(() => Boolean(overview.value));
const availableNamespaces = computed(() => {
  const list = connInfo.value?.namespaces ?? ["default"];
  return list.includes(form.namespace) ? list : [form.namespace, ...list];
});

const agentsWithSkillsDir = computed(() =>
  hub.agentsRuntime.filter((a) => Boolean(a.profile.skills_dir)),
);

const filteredSkills = computed(() => {
  if (!overview.value) return [];
  const q = search.value.trim().toLowerCase();
  return overview.value.skills
    .filter((s) => {
      if (statusFilter.value === "local_only") return s.status === "local_only";
      if (statusFilter.value === "cloud_only") return s.status === "cloud_only";
      if (statusFilter.value === "diff") {
        return s.status === "local_newer" || s.status === "cloud_newer" || s.status === "modified";
      }
      if (statusFilter.value === "synced") return s.status === "synced";
      return true;
    })
    .filter((s) =>
      !q
        ? true
        : s.id.toLowerCase().includes(q) ||
          s.name.toLowerCase().includes(q) ||
          s.description.toLowerCase().includes(q) ||
          (s.cloud_device_name?.toLowerCase().includes(q) ?? false),
    );
});

const pushableChangedIds = computed(() => {
  if (!overview.value) return [];
  return overview.value.skills
    .filter(
      (s) =>
        s.has_local &&
        (s.status === "local_only" || s.status === "local_newer" || s.status === "modified"),
    )
    .map((s) => s.id);
});

const pullableChangedIds = computed(() => {
  if (!overview.value) return [];
  return overview.value.skills
    .filter(
      (s) =>
        s.has_cloud &&
        (s.status === "cloud_only" || s.status === "cloud_newer" || s.status === "modified"),
    )
    .map((s) => s.id);
});

const selectedPushable = computed(() => {
  if (!overview.value) return [];
  const localSet = new Set(overview.value.skills.filter((s) => s.has_local).map((s) => s.id));
  return selectedIds.value.filter((id) => localSet.has(id));
});

const selectedPullable = computed(() => {
  if (!overview.value) return [];
  const cloudSet = new Set(overview.value.skills.filter((s) => s.has_cloud).map((s) => s.id));
  return selectedIds.value.filter((id) => cloudSet.has(id));
});

const selectedDeletable = computed(() => selectedPullable.value);

function statusLabel(st: string) {
  const map: Record<string, string> = {
    synced: "已一致",
    local_only: "仅本地",
    cloud_only: "仅云端",
    local_newer: "本地较新",
    cloud_newer: "云端较新",
    modified: "存在差异",
  };
  return map[st] ?? st;
}

function statusClass(st: string) {
  if (st === "synced") return "pill-emerald";
  if (st === "local_only") return "pill-amber";
  if (st === "cloud_only") return "pill-cyan";
  if (st === "local_newer" || st === "cloud_newer" || st === "modified") return "pill-violet";
  return "";
}

function formatIsoShort(iso: string) {
  if (!iso) return "";
  try {
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return iso;
    const pad = (n: number) => String(n).padStart(2, "0");
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
  } catch {
    return iso;
  }
}

function toggleSelect(id: string) {
  const i = selectedIds.value.indexOf(id);
  if (i >= 0) selectedIds.value.splice(i, 1);
  else selectedIds.value.push(id);
}

function selectAllFiltered() {
  selectedIds.value = filteredSkills.value.map((s) => s.id);
}

async function copyToken() {
  try {
    await navigator.clipboard.writeText(form.token);
    hub.notify("已复制访问令牌，可粘贴到另一台电脑", "success");
  } catch {
    /* 忽略 */
  }
}

async function saveConfigOnly() {
  connError.value = "";
  try {
    const saved = await api.cloudServerSaveConfig({ ...form });
    Object.assign(form, saved);
    hub.settings.cloud_sync = saved;
    hub.notify("云端服务器配置已保存", "success");
  } catch (e) {
    connError.value = String(e);
    hub.notify(`保存失败：${String(e)}`, "error");
  }
}

async function saveAndConnect() {
  if (!form.server_url.trim()) {
    connError.value = "请先填写云端服务器 IP 地址或 URL";
    return;
  }
  connecting.value = true;
  connError.value = "";
  try {
    const saved = await api.cloudServerSaveConfig({ ...form });
    Object.assign(form, saved);
    const info = await api.cloudServerTest({ ...form });
    connInfo.value = info;
    if (!info.ok || !info.auth_ok) {
      connError.value = info.message;
      hub.notify(info.message, "warn");
      return;
    }
    form.resolved_url = info.resolved_url;
    await refreshOverview();
    configExpanded.value = false;
    hub.notify(`已连接到云端服务器（${info.latency_ms} ms）`, "success");
  } catch (e) {
    connError.value = String(e);
    overview.value = null;
    hub.notify(`连接云端失败：${String(e)}`, "error");
  } finally {
    connecting.value = false;
  }
}

async function refreshOverview() {
  loadingOverview.value = true;
  connError.value = "";
  try {
    overview.value = await api.cloudServerOverview();
    const validIds = new Set(overview.value.skills.map((s) => s.id));
    selectedIds.value = selectedIds.value.filter((id) => validIds.has(id));
  } catch (e) {
    connError.value = String(e);
    hub.notify(`拉取云端比对目录失败：${String(e)}`, "error");
  } finally {
    loadingOverview.value = false;
  }
}

async function pushSkills(ids: string[]) {
  if (ids.length === 0) return;
  busy.value = true;
  try {
    const res = await api.cloudServerPushSkills(ids);
    lastBatch.value = res;
    if (res.total_errors > 0) {
      hub.notify(`推送完成：成功 ${res.total_ok} 项，失败 ${res.total_errors} 项`, "warn");
    } else {
      hub.notify(`已成功推送 ${res.total_ok} 个 Skill 到云端`, "success");
    }
    selectedIds.value = [];
    await hub.refresh();
    await refreshOverview();
  } catch (e) {
    hub.notify(`推送失败：${String(e)}`, "error");
  } finally {
    busy.value = false;
  }
}

async function confirmQuickPushAll() {
  const ids = pushableChangedIds.value;
  if (ids.length === 0) return;
  const ok = await hub.confirm(
    `确定将本机 ${ids.length} 个新增/有差异的 Skill 推送保存到云端空间「${form.namespace}」？`,
    { title: "一键推送本地变更到云端", confirmText: "立即推送" },
  );
  if (!ok) return;
  await pushSkills(ids);
}

// ---- 下载 Skills 弹窗 ----
const pullModalOpen = ref(false);
const pullTargetIds = ref<string[]>([]);
const pullAutoLink = ref(true);
const pullLinkAgents = ref<string[]>([]);

function pickInstalledAgents() {
  pullLinkAgents.value = hub.agentsRuntime
    .filter((a) => a.installed && Boolean(a.profile.skills_dir))
    .map((a) => a.profile.id);
}

function togglePullAgent(aid: string) {
  const i = pullLinkAgents.value.indexOf(aid);
  if (i >= 0) pullLinkAgents.value.splice(i, 1);
  else pullLinkAgents.value.push(aid);
}

function openPullModal(ids: string[]) {
  if (ids.length === 0) return;
  pullTargetIds.value = [...ids];
  pullAutoLink.value = form.auto_link_after_pull;
  pickInstalledAgents();
  pullModalOpen.value = true;
}

async function executePullSkills() {
  if (pullTargetIds.value.length === 0) return;
  busy.value = true;
  try {
    const linkTargets =
      pullAutoLink.value && pullLinkAgents.value.length > 0
        ? [...pullLinkAgents.value]
        : undefined;
    const res = await api.cloudServerPullSkills(pullTargetIds.value, linkTargets);
    lastBatch.value = res;
    pullModalOpen.value = false;
    selectedIds.value = [];
    if (res.total_errors > 0) {
      hub.notify(`下载完成：成功 ${res.total_ok} 项，失败 ${res.total_errors} 项`, "warn");
    } else {
      hub.notify(
        linkTargets
          ? `已从云端下载 ${res.total_ok} 个 Skill 并软连至 ${linkTargets.length} 个 AI 工具`
          : `已从云端下载 ${res.total_ok} 个 Skill 到中央仓库`,
        "success",
      );
    }
    await hub.refresh();
    await refreshOverview();
  } catch (e) {
    hub.notify(`下载失败：${String(e)}`, "error");
  } finally {
    busy.value = false;
  }
}

async function confirmDeleteCloud(ids: string[]) {
  if (ids.length === 0) return;
  const ok = await hub.confirm(
    `确定从云端空间「${form.namespace}」删除 ${ids.length} 个 Skill？\n仅移除云端副本，本机中央仓库与软连接文件完全保留不受影响。`,
    { title: "删除云端 Skill", confirmText: "确认删除云端", danger: true },
  );
  if (!ok) return;
  busy.value = true;
  try {
    const res = await api.cloudServerDeleteSkills(ids);
    lastBatch.value = res;
    selectedIds.value = [];
    hub.notify(
      `已从云端移除 ${res.total_ok} 个 Skill${res.total_errors ? `（失败 ${res.total_errors}）` : ""}`,
      res.total_errors ? "warn" : "info",
    );
    await refreshOverview();
  } catch (e) {
    hub.notify(`删除失败：${String(e)}`, "error");
  } finally {
    busy.value = false;
  }
}

// ---- 配置与规则云同步 ----
const pullCfgModalOpen = ref(false);
const pullCfgSyncAfter = ref(true);

async function pushConfig() {
  busy.value = true;
  try {
    const msg = await api.cloudServerPushConfig();
    hub.notify(msg, "success");
    await hub.refresh();
    await refreshOverview();
  } catch (e) {
    hub.notify(`推送配置失败：${String(e)}`, "error");
  } finally {
    busy.value = false;
  }
}

function openPullConfigModal() {
  pullCfgSyncAfter.value = true;
  pullCfgModalOpen.value = true;
}

async function executePullConfig() {
  busy.value = true;
  try {
    const msg = await api.cloudServerPullConfig(pullCfgSyncAfter.value);
    pullCfgModalOpen.value = false;
    hub.notify(msg, "success");
    await hub.refresh();
    await refreshOverview();
  } catch (e) {
    hub.notify(`下载合并配置失败：${String(e)}`, "error");
  } finally {
    busy.value = false;
  }
}

onMounted(async () => {
  if (form.server_url.trim() && form.token.trim()) {
    connecting.value = true;
    try {
      const info = await api.cloudServerTest();
      connInfo.value = info;
      if (info.ok && info.auth_ok) {
        await refreshOverview();
        configExpanded.value = false;
      } else {
        connError.value = info.message;
      }
    } catch (e) {
      connError.value = String(e);
    } finally {
      connecting.value = false;
    }
  }
});
</script>

<style scoped>
.conn-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px 14px;
  margin-bottom: 14px;
  padding: 12px 16px;
}
.cb-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
  flex: 1 1 360px;
}
.cb-title {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.status-dot {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  background: var(--text-3);
  flex-shrink: 0;
}
.status-dot.is-ok {
  background: var(--emerald);
  box-shadow: 0 0 0 3px var(--emerald-soft);
}
.conn-card {
  margin-bottom: 14px;
}
.cc-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  flex-wrap: wrap;
  margin-bottom: 12px;
}
.err-banner {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 9px 12px;
  margin-bottom: 12px;
  border-radius: var(--radius-s);
  background: var(--rose-soft);
  border: 1px solid rgba(244, 63, 94, 0.35);
  color: var(--rose);
  font-size: 12.5px;
}
.sync-summary-grid {
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: 10px;
  margin-bottom: 14px;
}
.sum-card {
  padding: 12px 14px;
  display: flex;
  flex-direction: column;
  gap: 4px;
  cursor: pointer;
  transition: border-color var(--dur-fast), transform var(--dur-fast);
}
.sum-card:hover {
  border-color: var(--border-strong);
  transform: translateY(-1px);
}
.sum-val {
  font-size: 22px;
  line-height: 1.2;
}
.c-amber { color: var(--amber); }
.c-cyan { color: var(--cyan); }
.c-violet { color: var(--violet); }
.c-emerald { color: var(--emerald); }

.cfg-sync-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 12px 16px;
  margin-bottom: 14px;
  padding: 13px 16px;
}
.cfg-info {
  display: flex;
  flex-direction: column;
  gap: 5px;
  min-width: 0;
  flex: 1 1 380px;
}
.cfg-meta-row {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
  font-size: 12px;
  color: var(--text-2);
}

.skills-panel {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.sp-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px;
}
.sp-filters {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 10px;
}
.sp-batch {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  gap: 8px 12px;
  padding: 8px 12px;
  border-radius: var(--radius-s);
  background: var(--bg-elevated);
  border: 1px solid var(--border);
}

.diff-list {
  border: 1px solid var(--border);
  border-radius: var(--radius-s);
  overflow: hidden;
}
.diff-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 14px;
  border-bottom: 1px solid var(--border);
  transition: background var(--dur-fast);
}
.diff-row:last-child {
  border-bottom: none;
}
.diff-row:hover {
  background: var(--bg-hover);
}
.diff-row.is-selected {
  background: var(--bg-active);
}
.dr-main {
  flex: 1;
  min-width: 0;
}
.dr-top {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.dr-sides {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px 18px;
  margin-top: 4px;
  font-size: 11.5px;
  color: var(--text-2);
}
.side-tag {
  display: inline-flex;
  align-items: center;
  gap: 3px;
}

.log-card {
  margin-top: 14px;
}
.log-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
  max-height: 220px;
  overflow-y: auto;
}
.log-row {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 12px;
  padding: 4px 0;
  border-bottom: 1px solid var(--border);
}
.log-row:last-child {
  border-bottom: none;
}

.pull-preview-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.agent-pick-wrap {
  margin-top: 6px;
}
.chip-wrap {
  display: flex;
  flex-wrap: wrap;
  gap: 7px;
}
.agent-chip {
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
.agent-chip.checked {
  border-color: var(--accent);
  background: var(--bg-active);
}

.guide-block {
  margin-bottom: 12px;
}
.guide-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}
.code-box {
  margin: 5px 0 0;
  padding: 10px 12px;
  border-radius: var(--radius-s);
  background: var(--bg-code);
  border: 1px solid var(--border);
  font-family: var(--font-mono);
  font-size: 11.5px;
  line-height: 1.5;
  overflow-x: auto;
  white-space: pre;
}

.spin {
  animation: rot 0.8s linear infinite;
}
@keyframes rot {
  to {
    transform: rotate(360deg);
  }
}

@media (max-width: 960px) {
  .sync-summary-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
}
</style>
