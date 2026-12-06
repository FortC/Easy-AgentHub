# Easy-AgentHub 自建云端同步服务（`agenthub-sync`）

零第三方依赖的 Python 3 标准库服务端，用于多台电脑之间安全同步 Easy-AgentHub 的 **Skills 仓库**、**全局规则** 与 **脱敏配置（MCP / 场景套件 / CLI / 工具分配）**。

客户端默认不绑定任何第三方或私人服务器，所有用户均可在 **30 秒内** 选择以下任意一种方式自行搭建专属云端。

---

## 方式一：Linux 服务器一行命令一键部署（最简单，推荐）

登录你的 Linux 服务器（Ubuntu / Debian / CentOS / Rocky / OpenCloudOS），直接执行：

```bash
# 直连模式（监听 0.0.0.0:9446，自动生成强令牌并放行防火墙，客户端直接填服务器 IP 即可）
curl -fsSL https://raw.githubusercontent.com/FortC/Easy-AgentHub/main/server/agenthub-sync/deploy/quick-install.sh | sudo bash
```

如果服务器已有 Nginx，希望复用 80/443 端口并通过 `/agenthub-sync/` 反代：

```bash
curl -fsSL https://raw.githubusercontent.com/FortC/Easy-AgentHub/main/server/agenthub-sync/deploy/quick-install.sh | sudo MODE=nginx bash
```

> 若使用云服务器（腾讯云 / 阿里云等）直连模式，请在云控制台安全组放行 `TCP 9446` 端口；采用 Nginx `/agenthub-sync/` 反代模式则直接走现有 `80/443` 端口无需新开端口。

---

## 方式二：在自己电脑上通过 SSH 远程一键部署

无需手动登录服务器传文件，在自己电脑（Windows / macOS / Linux 均可）运行内置的零依赖部署向导：

```bash
# 交互式向导（依次输入服务器 IP、SSH 用户名与私钥即可）
python server/agenthub-sync/deploy/oneclick_deploy.py

# 或一行命令全自动部署：
python server/agenthub-sync/deploy/oneclick_deploy.py --host <服务器IP> --user root --key ~/.ssh/id_rsa --mode direct
```

脚本会自动打包上传、安装 `systemd` 守护服务、生成高强度访问令牌并完成外网健康检查，最后直接打印填进客户端所需的服务器地址与令牌。

---

## 方式三：Docker / Docker Compose 一键启动（适合 NAS / 容器服务器）

```bash
cd server/agenthub-sync
AGENTHUB_SYNC_TOKEN="替换为至少12位高强度自定义密钥" docker compose up -d
```

服务默认监听 `9446` 端口，数据持久化在 `./sync-data`。

---

## 方式四：局域网 / 本机双击一键启动（Windows / macOS / Linux）

不想买云服务器？把家里或公司的一台常开电脑当作同步中心即可：

- **Windows**：双击运行 `server/agenthub-sync/start-local.bat`
- **macOS / Linux**：运行 `bash server/agenthub-sync/start-local.sh`

首次运行会自动在 `sync-data/token.txt` 生成并保存高强度令牌，同时自动探测并展示本机局域网 IP，其他电脑在 Easy-AgentHub「云端多机同步」中填入该 IP 和令牌即可同步。

---

## 附：Nginx `/agenthub-sync/` 反向代理参考配置

```nginx
location = /agenthub-sync {
    return 301 /agenthub-sync/;
}
location /agenthub-sync/ {
    proxy_pass http://127.0.0.1:9446/;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_set_header X-Real-IP $remote_addr;
    proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
    proxy_set_header X-Forwarded-Proto $scheme;
    client_max_body_size 100m;
    proxy_request_buffering off;
    proxy_buffering off;
    proxy_read_timeout 180s;
}
```

配置完成后重载 Nginx：`sudo nginx -t && sudo nginx -s reload`。客户端直接填服务器 IP 或域名即会自动探测 `/agenthub-sync`。
