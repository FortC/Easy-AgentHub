<p align="center">
  <img src="assets/logo-master.png" alt="Easy-AgentHub Logo" width="112" />
</p>

# Easy-AgentHub

> **AI Agent 能力统一控制中心** — 集中管理 MCP、Skills、CLI 工具、全局提示词规则与模型供应商档案，通过免提权 NTFS 联接 / 软连接与无损协议同步，一键分发至本机所有 AI 编程与对话工具，告别多份冗余副本与反复重复配置。

## 核心特性

- **单一真相源（SSOT）中央仓库**：所有 MCP 定义、Skills、全局规则与 CLI Shim 统一托管在 `~/.easy-agenthub/`，修改一处全工具实时生效。
- **19+ 主流 AI 工具开箱适配 + 自定义工具扩展**：
  - 自动探测本机已安装工具：`Claude Code`、`OpenAI Codex / GPT`、`Antigravity (Gemini)`、`Gemini CLI`、`ZCode`、`WorkBuddy`、`Qoder`、`T3 Code`、`Cherry Studio / CherryNeo`、`MiniMax Agent/CLI`、`MiMo Agent/CLI`、`Grok CLI/Desktop`、`VS Code (MCP)`、`GitHub Copilot CLI`、`Cursor`、`Windsurf`、`LM Studio`、`CodeBuddy`、`Pi / OpenCode`。
  - 支持自由新增任意自定义 AI 工具及覆写路径。
- **免提权软连接与重复 Skill 一键去重**：
  - Windows 上优先采用免管理员权限的 **NTFS Directory Junction**（文件规则优先 Symlink / HardLink），支持「逐 Skill 独立软连（保留 `.system` 等内置技能）」与「整目录共享」双模式。
  - 一键扫描散落在各工具中的重复 Skill 副本，自动备份后迁入中央仓库并原地替换为软连接。
- **无损 MCP 协议同步与实时探活**：
  - 自动适配 JSON（`mcpServers` / `servers` / `mcp`）与 TOML（`[mcp_servers.*]`，保留注释与无关字段），写入前提供完整 Diff 预览并自动生成时间戳快照。
  - 内置 MCP 实时连通性探测（Stdio JSON-RPC `initialize` + `tools/list` / HTTP 端点探测），秒级查看工具清单与响应延迟。
  - 支持预置常用 MCP 模板库与粘贴 JSON/TOML 片段一键解析导入。
- **CLI 工具箱与全局 Shim**：
  - 自动扫描本机 AI CLI 与 MCP 运行时（`npx`/`uvx`/`node`/`python`），支持登记自定义脚本并发布为 `~/.easy-agenthub/bin` 全局命令，一键注册到当前用户 PATH。
  - 支持将已登记 CLI 清单一键导出为共享 Skill（`local-cli-toolkit`），让各类大模型自动了解并调用你的本机工具箱。
- **全局双向分发矩阵 & `Ctrl+K` 快捷命令面板**：
  - 在一张网格内可视化管理所有 MCP 与 Skills 到全部已装 AI 工具的分配状态，一键全选或单列同步；按 `Ctrl+K` 秒速跳转或触发操作。
- **场景能力套件（Presets）防 Token 膨胀**：
  - 按工作场景打包轻量化 MCP + Skills + 规则组合，支持从任意工具一键快照克隆，并提供「独占切换」与「追加挂载」双模式。
- **项目级能力挂载（Project Mounts）**：
  - 为单个代码仓库独立挂载项目级 `.mcp.json` 与 `.claude/skills` / `.codex/skills` / `.gemini/skills` 软连接，不污染全局环境，支持一键安全卸载。
- **自建云端多机同步中心（`server/agenthub-sync` + 多端一键部署程序）**：
  - 客户端默认不绑定任何中心化或私人云端，输入自己搭建的服务器 IP 与访问令牌（自动探测 `/agenthub-sync` / `:9446`）即可实时比对多台电脑上的全部 Skills（确定性 SHA-256 指纹：已一致 / 仅本地 / 仅云端 / 有差异）。
  - 支持自由勾选单个或批量 Skills **推送到云端** 或 **从云端下载到本地**（覆写前自动备份，下载后可一键软连到本机已装 AI 工具），并同步全局规则与脱敏中央配置。
  - 内置 4 种开箱一键部署方式：Linux `curl | sudo bash` 一行安装脚本（`deploy/quick-install.sh`）、跨平台 SSH 远程一键部署向导（`deploy/oneclick_deploy.py`）、Docker Compose（`docker-compose.yml`）以及 Windows/macOS 局域网双击启动器（`start-local.bat` / `start-local.sh`），详见 [服务端部署手册](server/agenthub-sync/README.md)。
- **脱敏配置包与中央仓库安全 Git 云同步**：
  - 自动将所有 `KEY/TOKEN/SECRET/AUTH` 替换为 `${ENV_VAR}` 占位符并写入严格 `.gitignore`，安全同步 Skills、规则与脱敏清单到私有 Git 仓库，跨机一键恢复且保留本机真实密钥。
- **全局配置、快照回滚与健康体检（Doctor）**：
  - 统一维护 `CLAUDE.md` / `AGENTS.md` / `GEMINI.md` 全局协作规则与模型供应商档案；所有写入操作自动备份，支持一键回滚。
  - 内置健康体检，一键清理失效软连接与定位缺失依赖。
- **内置在线灰度增量更新 + 伴生 CLI**：
  - 集成 FastCDC 块级增量更新客户端，支持 `stable` / `beta` 通道在线热更新与原子回滚。
  - 随安装包附带 `easy-agenthub-cli.exe`，支持命令行无头巡检、同步与体检。

## 安装

### 方式一：直接下载 Windows 安装包（推荐）

- 官网 HTTPS 直链：[EasyAgentHub Windows 安装包](https://www.clblog.online/dl/v1/installer/easy-agenthub/windows-x64/latest)
- GitHub Releases：[Releases 页面](https://github.com/FortC/Easy-AgentHub/releases)

下载 `EasyAgentHub_x.x.x_x64-setup.exe` 双击安装即可（当前用户安装，无需管理员权限）。

### 方式二：从源码构建

前置环境：Node.js 20+、pnpm、Rust 1.80+（MSVC 工具链）。

```powershell
pnpm install
pnpm run icon
pnpm run dist
```

- Windows 安装包位于：`src-tauri/target/release/bundle/nsis/EasyAgentHub_<version>_x64-setup.exe`
- 目录版产物位于：`dist-release/EasyAgentHub/`

## 使用指南

1. **首次扫描与纳管**：打开应用后，在「总览与发现」点击 **扫描并一键纳管本机配置**，将各工具已有的 MCP 导入中央库，并将散落/重复的本地 Skill 一键纳管转为 NTFS Junction 软连接。
2. **按工具精细配置**：进入「AI 工具适配」，选中任意工具勾选要接入的 MCP、Skills 与全局规则，点击 **预览配置 Diff** 核对变更后 **立即同步**。
3. **跨工具矩阵分发**：在「MCP 服务仓库」或「Skills 软连接」点击任意条目的 **分发矩阵**，一次勾选多个工具同步生效。
4. **命令行伴生工具**：

```powershell
easy-agenthub-cli scan                                      # 扫描本机 AI 工具与软连接状态
easy-agenthub-cli sync                                      # 无头执行全量配置与软连接同步
easy-agenthub-cli doctor                                    # 执行失效链接与重复 Skill 健康体检
easy-agenthub-cli presets                                   # 查看全部场景能力套件
easy-agenthub-cli apply-preset dev-lite claude-code --replace # 独占切换指定工具的能力套件
easy-agenthub-cli mount E:\my-repo dev-lite                 # 将套件挂载到单个代码仓库
easy-agenthub-cli cloud status                              # 查看本机与云端服务器的 Skill 与配置比对状态
easy-agenthub-cli cloud push --all                          # 一键推送本机变更 Skills 与脱敏配置到云端
easy-agenthub-cli cloud pull --all --sync                   # 从云端拉取最新 Skills/配置并软连分发到本机工具
easy-agenthub-cli --about                                   # 查看软件与作者信息
```

## 联系作者 / Contact

- 作者：Caoyuhao
- 邮箱：1245507952@qq.com
- 主页：https://www.clblog.online
- 项目仓库：https://github.com/FortC/Easy-AgentHub
- 问题反馈：[GitHub Issues](https://github.com/FortC/Easy-AgentHub/issues)

## 许可证 / License

本项目基于 [MIT License](LICENSE) 开源。
