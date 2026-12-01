# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-01

### Added
- 推出 **Easy-AgentHub** Windows 桌面端（Tauri 2 + Rust + Vue 3）与伴生命令行工具 `easy-agenthub-cli`。
- 内置 19 款主流 AI Agent / IDE / 大模型工具适配器（Claude Code、OpenAI Codex / GPT、Antigravity、Gemini CLI、ZCode、WorkBuddy、Qoder、T3 Code、CherryNeo、MiniMax、MiMo、Grok、VS Code、Copilot CLI、Cursor、Windsurf、LM Studio、CodeBuddy、Pi / OpenCode）及自定义工具扩展。
- 实现 Skills 中央仓库（`~/.easy-agenthub/skills`）与免提权 Windows NTFS Junction / Symlink 软连接引擎，支持逐 Skill 独立联接、整目录联接及跨工具重复 Skill 一键备份去重纳管。
- 实现 MCP 中央仓库：支持 JSON（`mcpServers` / `servers` / `mcp`）与格式保留 TOML（`[mcp_servers.*]`）无损合并写入、写入前 Diff 预览、预置常用模板库、粘贴 JSON/TOML 导入与实时连通性探活（Stdio JSON-RPC + HTTP）。
- 实现 CLI 工具箱：自动扫描本机 AI / 开发 CLI、自定义脚本 Shim 发布至 `~/.easy-agenthub/bin`、一键注册用户 PATH、以及一键导出 CLI 清单为共享 Skill（`local-cli-toolkit`）。
- 实现全局配置中心：全局提示词规则（CLAUDE.md / AGENTS.md / GEMINI.md 软连/硬链）、大模型供应商档案分发、自动时间戳快照备份与一键回滚。
- 实现健康体检（Doctor）与 DownloadCenter v0.2 FastCDC 在线灰度增量更新及「关于 / 联系作者」模块。
