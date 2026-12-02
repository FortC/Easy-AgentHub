<template>
  <div class="page">
    <div class="page-header">
      <div>
        <h1 class="page-title">设置、在线更新与关于</h1>
        <p class="page-sub">管理中央仓库路径、软连接策略、灰度增量更新以及联系作者。</p>
      </div>
    </div>

    <div class="set-grid">
      <!-- 左侧：系统偏好设置 -->
      <div class="card">
        <h3 class="card-title">核心运行设置</h3>

        <div class="form-group">
          <label class="form-label">界面主题</label>
          <select v-model="draft.theme" class="select">
            <option value="dark">深海暗色（默认）</option>
            <option value="light">浅雾亮色</option>
          </select>
        </div>

        <div class="form-group">
          <label class="form-label">目录与文件链接策略</label>
          <select v-model="draft.link_mode" class="select">
            <option value="auto">自动推荐（Windows 目录优先免提权 NTFS Junction，文件优先 Symlink/硬链）</option>
            <option value="symlink">强制 Symlink（Windows 需开发者模式或管理员权限）</option>
            <option value="copy">镜像复制模式（仅用于不支持联接的特殊软件）</option>
          </select>
        </div>

        <div class="form-group">
          <label class="form-label">中央仓库根目录（留空默认 ~/.easy-agenthub）</label>
          <div style="display: flex; align-items: center; gap: 6px">
            <input
              v-model="hubOverride"
              class="input mono"
              :placeholder="hub.dashboard.hub_root"
            />
            <button class="btn" @click="api.openPath(hub.dashboard.hub_root)">打开</button>
          </div>
        </div>

        <div class="toggle-row" style="margin-bottom: 12px">
          <div>
            <div style="font-weight: 500">写入前自动备份原配置与副本</div>
            <div class="faint" style="font-size: 11.5px">每次修改目标工具配置前生成时间戳快照，支持一键回滚</div>
          </div>
          <label class="switch">
            <input v-model="draft.auto_backup" type="checkbox" />
            <span class="switch-track" />
          </label>
        </div>

        <div class="toggle-row" style="margin-bottom: 12px">
          <div>
            <div style="font-weight: 500">启动时静默检查在线灰度更新</div>
            <div class="faint" style="font-size: 11.5px">基于匿名确定性分组（不上传任何设备标识），仅下载差异块</div>
          </div>
          <label class="switch">
            <input v-model="draft.update_auto_check" type="checkbox" />
            <span class="switch-track" />
          </label>
        </div>

        <div class="toggle-row" style="margin-bottom: 12px">
          <div>
            <div style="font-weight: 500">勾选即生效（即时同步模式）</div>
            <div class="faint" style="font-size: 11.5px">在工具适配或双向矩阵中点击复选框后，立即自动备份并同步写入磁盘</div>
          </div>
          <label class="switch">
            <input v-model="draft.instant_sync" type="checkbox" />
            <span class="switch-track" />
          </label>
        </div>

        <div class="toggle-row" style="margin-bottom: 16px">
          <div>
            <div style="font-weight: 500">关闭主窗口时最小化到系统托盘</div>
            <div class="faint" style="font-size: 11.5px">保持常驻后台，点击右下角托盘图标秒开；右键托盘菜单可彻底退出</div>
          </div>
          <label class="switch">
            <input v-model="draft.minimize_to_tray" type="checkbox" />
            <span class="switch-track" />
          </label>
        </div>

        <button class="btn btn-primary btn-sm" @click="savePrefs">保存设置</button>
      </div>

      <!-- 右侧：关于与在线灰度增量更新 -->
      <div class="card">
        <div class="ab-head">
          <div style="display: flex; align-items: center; gap: 12px">
            <img :src="appLogo" alt="Easy-AgentHub Logo" class="ab-logo-img" />
            <div>
              <div class="ab-name">Easy-AgentHub</div>
              <p class="muted" style="margin: 3px 0 0; font-size: 12.5px">
                AI Agent 能力统一控制中心：集中管理 MCP、Skills、CLI 与全局配置，一处维护、软连分发至所有 AI 工具。
              </p>
            </div>
          </div>
          <div style="display: flex; align-items: center; gap: 6px; flex-wrap: wrap">
            <span class="pill pill-accent mono">v{{ version }}</span>
            <span
              v-if="updInfo"
              class="pill mono"
              :title="`匿名确定性灰度分组 #${updInfo.cohort}（0–99，仅本地计算）`"
            >
              灰度分组 #{{ updInfo.cohort }}
            </span>
          </div>
        </div>

        <!-- DownloadCenter v0.2 在线灰度增量更新 -->
        <div class="upd-panel">
          <div class="upd-head">
            <div class="upd-title">
              <Icon name="rocket" :size="14" />
              <span>在线灰度增量更新</span>
            </div>
            <div class="actions-row">
              <select
                class="select select-sm"
                :value="draft.update_channel"
                :disabled="checking || downloading"
                @change="onChannelChange"
              >
                <option value="stable">stable（稳定版）</option>
                <option value="beta">beta（测试版）</option>
              </select>
              <button
                class="btn btn-sm btn-primary"
                :disabled="checking || downloading"
                @click="runCheck"
              >
                <Icon name="sync" :size="13" />
                <span>{{ checking ? "检查中…" : "检查更新" }}</span>
              </button>
            </div>
          </div>

          <div v-if="updErr" class="upd-box is-err">
            <Icon name="alert" :size="14" />
            <span>{{ updErr }}</span>
          </div>

          <div v-else-if="staged" class="upd-box is-ready">
            <div class="upd-line">
              <strong>v{{ staged.version }} 已校验就绪</strong>
              <span class="faint">
                增量下载 {{ formatBytes(staged.downloaded_bytes) }} · 复用本地 {{ formatBytes(staged.reused_bytes) }}
              </span>
            </div>
            <button class="btn btn-xs btn-primary" @click="applyRestart">
              <Icon name="sync" :size="12" /> 立即重启并更新
            </button>
          </div>

          <div v-else-if="downloading && progress" class="upd-box">
            <div class="upd-line">
              <span>{{ progress.message }}</span>
              <span class="faint">
                下载 {{ formatBytes(progress.downloaded_bytes) }} / 复用 {{ formatBytes(progress.reused_bytes) }}
              </span>
            </div>
            <div class="pbar">
              <div class="pbar-fill" :style="{ transform: `scaleX(${progressRatio})` }" />
            </div>
          </div>

          <div v-else-if="checkRes" class="upd-box">
            <template v-if="checkRes.has_update">
              <div class="upd-line">
                <strong>发现新版本 v{{ checkRes.latest_version }}</strong>
                <span class="pill pill-accent">灰度 {{ checkRes.rollout_percent }}%</span>
                <span class="faint">{{ formatBytes(checkRes.total_size) }}</span>
              </div>
              <p v-if="checkRes.notes" class="muted" style="margin: 4px 0; font-size: 12px; white-space: pre-wrap">
                {{ checkRes.notes }}
              </p>
              <div class="actions-row">
                <button class="btn btn-xs btn-primary" @click="runDownload">
                  <Icon name="download" :size="12" /> 下载增量更新
                </button>
                <button
                  v-if="checkRes.installer_url"
                  class="btn btn-xs"
                  @click="api.openUrl(checkRes.installer_url!)"
                >
                  <Icon name="external" :size="12" /> 完整安装包
                </button>
              </div>
            </template>
            <template v-else-if="checkRes.channel_empty">
              <span class="muted">当前 {{ checkRes.channel }} 通道暂无已发布的增量版本。</span>
            </template>
            <template v-else-if="!checkRes.eligible && checkRes.latest_version !== checkRes.current_version">
              <span class="muted">
                线上最新为 v{{ checkRes.latest_version }}，当前灰度放量 {{ checkRes.rollout_percent }}%（分组 #{{ checkRes.bucket }} 暂未命中）。
              </span>
            </template>
            <template v-else>
              <span style="color: var(--emerald); display: inline-flex; align-items: center; gap: 5px">
                <Icon name="check" :size="13" /> 已是最新版本（v{{ checkRes.current_version }} · {{ checkRes.channel }}）
              </span>
            </template>
          </div>
        </div>

        <!-- 关于 / 联系作者模块 -->
        <div class="about-rows">
          <div class="ab-row">
            <span class="ab-k">作者</span>
            <span class="selectable">{{ AUTHOR }}</span>
          </div>
          <div class="ab-row">
            <span class="ab-k">联系邮箱</span>
            <span class="selectable mono">{{ EMAIL }}</span>
            <button class="btn btn-xs" @click="copyEmail">
              <Icon :name="copied ? 'check' : 'copy'" :size="12" />
              {{ copied ? "已复制" : "复制" }}
            </button>
          </div>
          <div class="ab-row">
            <span class="ab-k">作者主页</span>
            <a class="ab-link" :href="HOMEPAGE" @click.prevent="api.openUrl(HOMEPAGE)">
              <Icon name="external" :size="12" /> www.clblog.online
            </a>
          </div>
          <div class="ab-row">
            <span class="ab-k">项目仓库</span>
            <a class="ab-link" :href="REPO" @click.prevent="api.openUrl(REPO)">
              <Icon name="external" :size="12" /> github.com/FortC/Easy-AgentHub
            </a>
          </div>
          <div class="ab-row">
            <span class="ab-k">问题反馈</span>
            <a class="ab-link" :href="`${REPO}/issues`" @click.prevent="api.openUrl(`${REPO}/issues`)">
              <Icon name="external" :size="12" /> 提交 GitHub Issue
            </a>
          </div>
          <div class="ab-row">
            <span class="ab-k">直链安装包</span>
            <a class="ab-link" :href="INSTALLER_URL" @click.prevent="api.openUrl(INSTALLER_URL)">
              <Icon name="download" :size="12" /> 下载最新 Windows 安装包
            </a>
          </div>
          <div class="ab-row">
            <span class="ab-k">开源许可证</span>
            <span>{{ pkg.license || "MIT" }}</span>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from "vue";
import { getVersion } from "@tauri-apps/api/app";
import type { UnlistenFn } from "@tauri-apps/api/event";
import Icon from "../components/Icon.vue";
import { api, formatBytes } from "../ipc/api";
import { useHubStore } from "../stores/hub";
import type {
  AppSettings,
  UpdateCheckResult,
  UpdaterInfo,
  UpdaterProgress,
  UpdateStageSummary,
} from "../types";
import pkg from "../../package.json";
import appLogo from "../assets/app-icon.png";

const AUTHOR = "Caoyuhao";
const EMAIL = "1245507952@qq.com";
const HOMEPAGE = "https://www.clblog.online";
const REPO = "https://github.com/FortC/Easy-AgentHub";
const INSTALLER_URL =
  "https://www.clblog.online/dl/v1/installer/easy-agenthub/windows-x64/latest";

const hub = useHubStore();
const version = ref(pkg.version);
const copied = ref(false);

const draft = reactive<AppSettings>({ ...hub.settings });
const hubOverride = ref(hub.settings.hub_root_override ?? "");

watch(
  () => hub.settings,
  (s) => {
    Object.assign(draft, s);
    hubOverride.value = s.hub_root_override ?? "";
  },
  { deep: true },
);

async function savePrefs() {
  draft.hub_root_override = hubOverride.value.trim() || null;
  await hub.saveSettings({ ...draft });
}

async function copyEmail() {
  try {
    await navigator.clipboard.writeText(EMAIL);
    copied.value = true;
    setTimeout(() => (copied.value = false), 2000);
  } catch {
    /* 忽略 */
  }
}

// ---- 灰度增量更新 ----
const updInfo = ref<UpdaterInfo | null>(null);
const checkRes = ref<UpdateCheckResult | null>(hub.latestUpdate);
const progress = ref<UpdaterProgress | null>(null);
const staged = ref<UpdateStageSummary | null>(null);
const checking = ref(false);
const downloading = ref(false);
const updErr = ref("");
let unlisten: UnlistenFn | null = null;

const progressRatio = computed(() => {
  const p = progress.value;
  if (!p || p.total <= 0) return 0.1;
  return Math.max(0.05, Math.min(1, p.done / p.total));
});

async function onChannelChange(e: Event) {
  draft.update_channel = (e.target as HTMLSelectElement).value || "stable";
  await hub.saveSettings({ ...draft });
  checkRes.value = null;
  staged.value = null;
  updErr.value = "";
  void runCheck();
}

async function runCheck() {
  if (checking.value || downloading.value) return;
  checking.value = true;
  updErr.value = "";
  try {
    checkRes.value = await api.updaterCheck(draft.update_channel);
    hub.latestUpdate = checkRes.value;
  } catch (e) {
    updErr.value = String(e);
  } finally {
    checking.value = false;
  }
}

async function runDownload() {
  if (downloading.value) return;
  downloading.value = true;
  updErr.value = "";
  progress.value = {
    phase: "manifest",
    done: 0,
    total: 1,
    downloaded_bytes: 0,
    reused_bytes: 0,
    total_bytes: checkRes.value?.total_size ?? 0,
    message: "正在准备增量更新…",
  };
  try {
    staged.value = await api.updaterDownload(draft.update_channel);
    hub.notify(`v${staged.value.version} 增量更新包已校验就绪`, "success");
  } catch (e) {
    updErr.value = String(e);
  } finally {
    downloading.value = false;
  }
}

async function applyRestart() {
  try {
    await api.updaterApplyAndRestart();
  } catch (e) {
    updErr.value = String(e);
  }
}

onMounted(async () => {
  getVersion()
    .then((v) => (version.value = v))
    .catch(() => {});
  try {
    updInfo.value = await api.updaterInfo();
  } catch {
    /* 忽略 */
  }
  try {
    unlisten = await api.onUpdaterProgress((p) => {
      progress.value = p;
    });
  } catch {
    /* 忽略 */
  }
});

onUnmounted(() => {
  unlisten?.();
});
</script>

<style scoped>
.set-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
  align-items: start;
}
@media (max-width: 1040px) {
  .set-grid {
    grid-template-columns: minmax(0, 1fr);
  }
}
.card-title {
  margin: 0 0 14px;
  font-size: 15px;
}
.ab-head {
  display: flex;
  flex-direction: column;
  gap: 10px;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--border);
}
.ab-name {
  font-size: 19px;
  font-weight: 700;
}
.ab-logo-img {
  width: 48px;
  height: 48px;
  object-fit: contain;
  flex-shrink: 0;
}
.upd-panel {
  margin: 14px 0;
  padding: 12px;
  border-radius: var(--radius-s);
  border: 1px solid var(--border);
  background: var(--bg-elevated);
  display: flex;
  flex-direction: column;
  gap: 9px;
}
.upd-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  flex-wrap: wrap;
}
.upd-title {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  font-weight: 600;
  font-size: 13px;
}
.upd-box {
  padding: 9px 11px;
  border-radius: var(--radius-s);
  background: var(--bg-surface);
  border: 1px solid var(--border);
  display: flex;
  flex-direction: column;
  gap: 6px;
  font-size: 12px;
}
.upd-box.is-err {
  flex-direction: row;
  align-items: center;
  color: var(--rose);
  border-color: rgba(244, 63, 94, 0.45);
}
.upd-box.is-ready {
  border-color: var(--accent);
}
.upd-line {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.pbar {
  height: 5px;
  border-radius: 99px;
  background: var(--border);
  overflow: hidden;
}
.pbar-fill {
  width: 100%;
  height: 100%;
  background: var(--accent);
  transform-origin: left center;
  transition: transform 140ms var(--ease-out);
}
.about-rows {
  display: flex;
  flex-direction: column;
}
.ab-row {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 6px 10px;
  padding: 8px 0;
  border-bottom: 1px solid var(--border);
  font-size: 12.5px;
  min-width: 0;
}
.ab-row:last-child {
  border-bottom: none;
}
.ab-k {
  width: 96px;
  color: var(--text-3);
  flex-shrink: 0;
}
.ab-link {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--accent);
  text-decoration: none;
}
.ab-link:hover {
  text-decoration: underline;
}
</style>
