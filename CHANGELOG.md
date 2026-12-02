# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-12-02

### Added
- **Easy 系列统一视觉图标（`EH` 翠绿折纸风）**：通过 `easy-logo-generator` 生成高清透明主图标（`assets/logo-master.png`）、Windows 全尺寸 `icon.ico`（16–256px）及系统托盘图标，统一覆盖安装包、可执行文件、快捷方式、任务栏、窗口标题栏与关于页。
- **3 步极速上手向导与一键初始化**：首次打开即在总览页提供 3 步交互指引与「一键导入 MCP 并去重跨工具 Skill」按钮；精准区分「跨工具重复副本（≥2 份）」与「单工具本地副本」，支持零负担仅合并真正重复项。
- **「即时生效」开关与底部浮动待同步条**：在工具适配与双向矩阵中支持开启「即时生效」（勾选即自动备份并落盘/建立软连接）；批量模式下底部自动浮出待同步条并支持 `Ctrl+Shift+S` 一键同步。
- **从其他工具一键克隆配置 & 本工具未纳管 MCP 一键入库**：新装 AI 工具 1 秒复制主力工具的 MCP、Skills 与规则分配；工具适配页支持一键将磁盘中未纳管的 MCP 收归中央仓库。
- **Skills 批量多选工作流与紧凑列表视图**：新增「卡片 / 紧凑列表」双视图切换、「跨工具重复」专属筛选、批量勾选纳管及「选中 Skill 一键打包为场景套件」。

### Changed
- MCP 卡片新增内联启停开关，无需打开编辑弹窗即可切换状态。
- 所有弹窗统一支持 `Esc` 快捷关闭，SKILL.md 与全局规则编辑器支持 `Ctrl+S` 快捷保存。

## [0.2.0] - 2026-12-02

### Added
- **全局双向分发矩阵**：新增网格化视图（MCP × Agent / Skills × Agent），实时区分「已生效 / 待同步 / 本地未纳管副本 / 未接入」，支持单元格一键切换、整行全选与表头单列同步。
- **场景能力套件（Presets）**：支持将 MCP + Skills + 全局规则打包为轻量化场景套件，支持从任意已配置 Agent 一键快照生成，并提供「独占切换（严格控制上下文 Token）」与「追加挂载」双模式。
- **项目级能力挂载（Project Mounts）**：支持为单个代码仓库按需合并生成 `.mcp.json` 并软连项目专属 Skills（`.claude/skills` / `.codex/skills` / `.gemini/skills` / `.cursor/skills` / `.agents/skills`），支持一键安全卸载软连接且不污染全局配置。
- **脱敏配置包与中央仓库安全 Git 云同步**：导出与 Git 同步时自动屏蔽所有 `KEY/TOKEN/SECRET/AUTH` 字段为 `${ENV_VAR}` 占位符并生成严格 `.gitignore`，跨机导入时自动保留本机真实密钥；支持一键初始化安全仓库、推送与拉取合并。
- **`Ctrl+K` 全局快捷命令面板**：秒速跳转任意 AI 工具、MCP、Skill、套件或直接触发同步与体检命令。
- **伴生 CLI 升级**：新增 `presets`、`apply-preset <preset> <agent> [--replace]`、`mount <project-dir> <preset>` 子命令。

### Changed
- 标题栏新增「有待同步变更」状态提醒红点与快捷命令入口。
- 工具适配页新增「查看原始配置」只读审查弹窗，Skills 列表新增按 AI 工具来源筛选，全面补齐高风险删除与快照还原的应用内二次确认弹窗。
- 系统设置接入「关闭窗口时最小化到系统托盘」事件拦截，体检（Doctor）扩展对项目级挂载目录与失效软连接的自动巡检。

## [0.1.0] - 2026-12-01

### Added
- 推出 **Easy-AgentHub** Windows 桌面端（Tauri 2 + Rust + Vue 3）与伴生命令行工具 `easy-agenthub-cli`。
- 内置 19 款主流 AI Agent / IDE / 大模型工具适配器（Claude Code、OpenAI Codex / GPT、Antigravity、Gemini CLI、ZCode、WorkBuddy、Qoder、T3 Code、CherryNeo、MiniMax、MiMo、Grok、VS Code、Copilot CLI、Cursor、Windsurf、LM Studio、CodeBuddy、Pi / OpenCode）及自定义工具扩展。
- 实现 Skills 中央仓库（`~/.easy-agenthub/skills`）与免提权 Windows NTFS Junction / Symlink 软连接引擎，支持逐 Skill 独立联接、整目录联接及跨工具重复 Skill 一键备份去重纳管。
- 实现 MCP 中央仓库：支持 JSON（`mcpServers` / `servers` / `mcp`）与格式保留 TOML（`[mcp_servers.*]`）无损合并写入、写入前 Diff 预览、预置常用模板库、粘贴 JSON/TOML 导入与实时连通性探活（Stdio JSON-RPC + HTTP）。
- 实现 CLI 工具箱：自动扫描本机 AI / 开发 CLI、自定义脚本 Shim 发布至 `~/.easy-agenthub/bin`、一键注册用户 PATH、以及一键导出 CLI 清单为共享 Skill（`local-cli-toolkit`）。
- 实现全局配置中心：全局提示词规则（CLAUDE.md / AGENTS.md / GEMINI.md 软连/硬链）、大模型供应商档案分发、自动时间戳快照备份与一键回滚。
- 实现健康体检（Doctor）与 DownloadCenter v0.2 FastCDC 在线灰度增量更新及「关于 / 联系作者」模块。
