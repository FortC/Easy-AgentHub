#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Easy-AgentHub 云端同步服务端 — 跨平台 SSH 远程一键部署向导。

零第三方依赖（仅需本机 Python 3 + OpenSSH），支持 Windows / macOS / Linux。
既可交互式向导运行，也可命令行参数全自动执行：

  python oneclick_deploy.py
  python oneclick_deploy.py --host 203.0.113.10 --user root --key ~/.ssh/id_rsa --mode direct
  python oneclick_deploy.py --host 203.0.113.10 --user root --mode nginx
"""

from __future__ import annotations

import argparse
import io
import json
import os
import pathlib
import subprocess
import sys
import tarfile
from urllib.error import URLError
from urllib.request import urlopen

PACKAGE_ROOT = pathlib.Path(__file__).resolve().parent.parent


def build_tar_gz(src_dir: pathlib.Path) -> bytes:
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tf:
        for p in sorted(src_dir.rglob("*")):
            if any(part in ("__pycache__", "tests", "sync-data") for part in p.parts):
                continue
            if p.is_dir():
                continue
            rel = p.relative_to(src_dir).as_posix()
            data = p.read_bytes()
            if p.suffix in (".sh", ".py", ".md", ".yml", ".yaml"):
                data = data.replace(b"\r\n", b"\n")
            info = tarfile.TarInfo(rel)
            info.size = len(data)
            info.mode = 0o755 if p.suffix == ".sh" else 0o644
            tf.addfile(info, io.BytesIO(data))
    return buf.getvalue()


def build_ssh_base(host: str, user: str, ssh_port: int, key: str | None) -> list[str]:
    cmd = ["ssh", "-p", str(ssh_port), "-o", "StrictHostKeyChecking=accept-new"]
    if key:
        cmd += ["-i", os.path.expanduser(key)]
    cmd.append(f"{user}@{host}")
    return cmd


def prompt_if_empty(val: str | None, label: str, default: str = "") -> str:
    if val is not None and val.strip():
        return val.strip()
    hint = f" [{default}]" if default else ""
    ans = input(f"{label}{hint}: ").strip()
    return ans or default


def main() -> int:
    ap = argparse.ArgumentParser(description="Easy-AgentHub 云端同步服务端 SSH 一键部署程序")
    ap.add_argument("--host", help="目标 Linux 服务器公网/内网 IP 或域名")
    ap.add_argument("--user", default=None, help="SSH 用户名（默认 root）")
    ap.add_argument("--ssh-port", type=int, default=22, help="SSH 端口（默认 22）")
    ap.add_argument("--key", default=None, help="SSH 私钥路径（可选，不填则使用默认密钥或密码登录）")
    ap.add_argument(
        "--mode",
        choices=("direct", "nginx"),
        default=None,
        help="direct=直接监听 0.0.0.0:<port>（开箱直连）；nginx=仅监听 127.0.0.1:<port>（配合 Nginx /agenthub-sync/ 反代）",
    )
    ap.add_argument("--port", type=int, default=9446, help="同步服务监听端口（默认 9446）")
    args = ap.parse_args()

    print("=== Easy-AgentHub 自建云端同步服务 · SSH 一键部署工具 ===")
    host = prompt_if_empty(args.host, "请输入目标 Linux 服务器 IP 或域名")
    if not host:
        print("[ERROR] 未填写服务器地址，已取消。")
        return 1
    user = prompt_if_empty(args.user, "SSH 用户名", "root")
    key = args.key
    if key is None and not args.host:
        key_in = input("SSH 私钥路径（留空则使用默认密钥或交互密码）: ").strip()
        key = key_in or None
    mode = args.mode
    if mode is None:
        if args.host:
            mode = "direct"
        else:
            mode_in = input("部署模式 [direct=直接暴露端口9446 / nginx=本机127.0.0.1配合反代] (默认 direct): ").strip().lower()
            mode = "nginx" if mode_in == "nginx" else "direct"

    listen_host = "127.0.0.1" if mode == "nginx" else "0.0.0.0"
    sudo_prefix = "" if user == "root" else "sudo "

    print(f"\n[1/3] 打包服务端代码 ({PACKAGE_ROOT}) ...")
    tar_bytes = build_tar_gz(PACKAGE_ROOT)

    print(f"[2/3] 上传并安装到 {user}@{host}:{args.ssh_port}（监听 {listen_host}:{args.port}）...")
    firewall_cmd = ""
    if mode == "direct":
        firewall_cmd = (
            f" && (({sudo_prefix}firewall-cmd --permanent --add-port={args.port}/tcp && {sudo_prefix}firewall-cmd --reload) 2>/dev/null "
            f"|| {sudo_prefix}ufw allow {args.port}/tcp 2>/dev/null || true)"
        )
    remote_cmd = (
        f"rm -rf /tmp/agenthub-sync-stage && mkdir -p /tmp/agenthub-sync-stage "
        f"&& tar -xzf - -C /tmp/agenthub-sync-stage "
        f"&& {sudo_prefix}env LISTEN_HOST={listen_host} PORT={args.port} bash /tmp/agenthub-sync-stage/deploy/install.sh "
        f"&& rm -rf /tmp/agenthub-sync-stage"
        f"{firewall_cmd} "
        f"&& echo '__TOKEN_BEGIN__' && {sudo_prefix}grep '^AGENTHUB_SYNC_TOKEN=' /etc/agenthub-sync/server.env && echo '__TOKEN_END__'"
    )

    ssh_cmd = build_ssh_base(host, user, args.ssh_port, key) + [remote_cmd]
    proc = subprocess.run(ssh_cmd, input=tar_bytes, capture_output=True)
    stdout = proc.stdout.decode("utf-8", errors="replace")
    stderr = proc.stderr.decode("utf-8", errors="replace")

    token = ""
    clean_lines = []
    in_tok = False
    for line in stdout.splitlines():
        if line.strip() == "__TOKEN_BEGIN__":
            in_tok = True
            continue
        if line.strip() == "__TOKEN_END__":
            in_tok = False
            continue
        if in_tok:
            if line.strip().startswith("AGENTHUB_SYNC_TOKEN="):
                token = line.strip().split("=", 1)[1].strip()
        else:
            clean_lines.append(line)

    if clean_lines:
        print("\n".join(clean_lines))
    if proc.returncode != 0:
        print(f"[FAIL] 远程部署失败:\n{stderr.strip()}")
        return 1

    print("\n[3/3] 连通性验证 ...")
    probe_urls = (
        [f"http://{host}/agenthub-sync/v1/health"]
        if mode == "nginx"
        else [f"http://{host}:{args.port}/v1/health"]
    )
    reachable_url = None
    for u in probe_urls:
        try:
            with urlopen(u, timeout=6) as r:
                info = json.loads(r.read().decode("utf-8", errors="replace"))
                if info.get("service") == "easy-agenthub-sync":
                    reachable_url = u.removesuffix("/v1/health")
                    print(f"[PASS] 外网健康检查通过: {u} (v{info.get('version', '?')})")
                    break
        except (URLError, TimeoutError, ValueError, OSError) as exc:
            print(f"[WARN] 外网暂无法直连 {u}: {exc}")

    print("\n====================================================================")
    print(" 部署完成！在 Easy-AgentHub「云端多机同步」中填入以下配置即可使用：")
    print("====================================================================")
    if mode == "direct":
        print(f"  服务器地址:  {host}")
        if not reachable_url:
            print(f"  提示: 请在云服务器安全组中放行 TCP {args.port} 端口，客户端填 {host} 即可自动探测 :{args.port}")
    else:
        print(f"  服务器地址:  {host}  （配好 Nginx /agenthub-sync/ 反代后直接填 IP 即可）")
    if token:
        print(f"  访问令牌:    {token}")
    print("  同步空间:    default")
    print("====================================================================")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
