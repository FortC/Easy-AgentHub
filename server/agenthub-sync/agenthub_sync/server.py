"""Easy-AgentHub Cloud Sync HTTP Server.

Zero-dependency Python 3 standard-library service designed to run behind Nginx
on 127.0.0.1:9446 (e.g. exposed at /agenthub-sync/) or standalone on LAN.
"""

from __future__ import annotations

import argparse
import base64
import gzip
import hmac
import io
import json
import logging
import os
import re
import shutil
import threading
import time
import zipfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, unquote, urlsplit

from . import __version__
from .protocol import (
    atomic_write,
    bounded_gunzip,
    encode_json,
    utc_now_iso,
    valid_namespace,
    valid_slug,
    validate_config_bundle,
    validate_skill_bundle,
)


class SyncStore:
    """Thread-safe filesystem store for multi-device Easy-AgentHub sync."""

    def __init__(
        self,
        root: Path,
        token: str,
        max_skill_mb: int = 50,
        max_total_mb: int = 1024,
    ):
        if not token or len(token) < 12:
            raise ValueError("AGENTHUB_SYNC_TOKEN must be at least 12 characters")
        self.root = Path(root)
        self.root.mkdir(parents=True, exist_ok=True)
        self.token = token
        self.max_skill_bytes = max(1, int(max_skill_mb)) * 1024 * 1024
        self.max_total_bytes = max(10, int(max_total_mb)) * 1024 * 1024
        self.lock = threading.RLock()

    def namespaces_root(self) -> Path:
        return self.root / "namespaces"

    def ns_dir(self, ns: str) -> Path:
        return self.namespaces_root() / valid_namespace(ns)

    def skills_dir(self, ns: str) -> Path:
        return self.ns_dir(ns) / "skills"

    def skill_dir(self, ns: str, skill_id: str) -> Path:
        return self.skills_dir(ns) / valid_slug(skill_id, "skill_id")

    def config_dir(self, ns: str) -> Path:
        return self.ns_dir(ns) / "config"

    def list_namespaces(self) -> list[str]:
        base = self.namespaces_root()
        if not base.is_dir():
            return ["default"]
        names = sorted(p.name for p in base.iterdir() if p.is_dir())
        if "default" not in names:
            names.insert(0, "default")
        return names

    def total_storage_bytes(self) -> int:
        total = 0
        base = self.namespaces_root()
        if not base.is_dir():
            return 0
        for p in base.rglob("*"):
            if p.is_file():
                try:
                    total += p.stat().st_size
                except OSError:
                    pass
        return total

    def get_catalog(self, ns: str) -> dict:
        ns = valid_namespace(ns)
        with self.lock:
            skills: list[dict] = []
            sroot = self.skills_dir(ns)
            if sroot.is_dir():
                for child in sorted(sroot.iterdir(), key=lambda p: p.name.lower()):
                    meta_path = child / "meta.json"
                    if child.is_dir() and meta_path.is_file():
                        try:
                            meta = json.loads(meta_path.read_bytes())
                            skills.append(
                                {
                                    "id": meta["id"],
                                    "name": meta.get("name", meta["id"]),
                                    "description": meta.get("description", ""),
                                    "version": meta.get("version"),
                                    "content_sha256": meta["content_sha256"],
                                    "file_count": meta.get("file_count", 0),
                                    "total_size": meta.get("total_size", 0),
                                    "updated_at": meta.get("updated_at", ""),
                                    "device_name": meta.get("device_name", ""),
                                }
                            )
                        except (OSError, ValueError, KeyError):
                            continue

            cfg_meta_path = self.config_dir(ns) / "meta.json"
            rules: list[dict] = []
            if cfg_meta_path.is_file():
                try:
                    cm = json.loads(cfg_meta_path.read_bytes())
                    rules = cm.get("rules") or []
                    cfg_summary = {
                        "exists": True,
                        "sha256": cm.get("sha256", ""),
                        "size": cm.get("size", 0),
                        "updated_at": cm.get("updated_at", ""),
                        "device_name": cm.get("device_name", ""),
                        "mcp_count": cm.get("mcp_count", 0),
                        "preset_count": cm.get("preset_count", 0),
                        "cli_count": cm.get("cli_count", 0),
                        "agent_count": cm.get("agent_count", 0),
                        "rule_count": cm.get("rule_count", len(rules)),
                    }
                except (OSError, ValueError, KeyError):
                    cfg_summary = self._empty_config_summary()
            else:
                cfg_summary = self._empty_config_summary()

            return {
                "namespace": ns,
                "server_time": utc_now_iso(),
                "storage_bytes": self.total_storage_bytes(),
                "quota_bytes": self.max_total_bytes,
                "skills": skills,
                "rules": rules,
                "config": cfg_summary,
            }

    @staticmethod
    def _empty_config_summary() -> dict:
        return {
            "exists": False,
            "sha256": "",
            "size": 0,
            "updated_at": "",
            "device_name": "",
            "mcp_count": 0,
            "preset_count": 0,
            "cli_count": 0,
            "agent_count": 0,
            "rule_count": 0,
        }

    def put_skill(self, ns: str, skill_id: str, payload: dict) -> dict:
        ns = valid_namespace(ns)
        skill_id = valid_slug(skill_id, "skill_id")
        meta, normalized_files = validate_skill_bundle(
            payload, skill_id, self.max_skill_bytes
        )
        full_bundle = {
            "schema": 1,
            "id": meta["id"],
            "name": meta["name"],
            "description": meta["description"],
            "version": meta["version"],
            "content_sha256": meta["content_sha256"],
            "updated_at": meta["updated_at"],
            "device_name": meta["device_name"],
            "files": normalized_files,
        }
        gz_bytes = gzip.compress(encode_json(full_bundle), compresslevel=6)
        meta_bytes = encode_json(meta)

        with self.lock:
            target = self.skill_dir(ns, skill_id)
            old_size = 0
            if target.is_dir():
                for p in target.rglob("*"):
                    if p.is_file():
                        old_size += p.stat().st_size
            projected = self.total_storage_bytes() - old_size + len(gz_bytes) + len(meta_bytes)
            if projected > self.max_total_bytes:
                raise OverflowError("Server storage quota exceeded")
            atomic_write(target / "bundle.json.gz", gz_bytes)
            atomic_write(target / "meta.json", meta_bytes)
            return {
                "id": meta["id"],
                "name": meta["name"],
                "description": meta["description"],
                "version": meta["version"],
                "content_sha256": meta["content_sha256"],
                "file_count": meta["file_count"],
                "total_size": meta["total_size"],
                "updated_at": meta["updated_at"],
                "device_name": meta["device_name"],
            }

    def get_skill_gz(self, ns: str, skill_id: str) -> tuple[bytes, dict]:
        ns = valid_namespace(ns)
        skill_id = valid_slug(skill_id, "skill_id")
        with self.lock:
            target = self.skill_dir(ns, skill_id)
            gz_path = target / "bundle.json.gz"
            meta_path = target / "meta.json"
            if not gz_path.is_file() or not meta_path.is_file():
                raise FileNotFoundError(f"Skill not found in cloud: {skill_id}")
            return gz_path.read_bytes(), json.loads(meta_path.read_bytes())

    def delete_skill(self, ns: str, skill_id: str) -> bool:
        ns = valid_namespace(ns)
        skill_id = valid_slug(skill_id, "skill_id")
        with self.lock:
            target = self.skill_dir(ns, skill_id)
            if not target.is_dir():
                raise FileNotFoundError(f"Skill not found in cloud: {skill_id}")
            shutil.rmtree(target)
            return True

    def put_config(self, ns: str, payload: dict) -> dict:
        ns = valid_namespace(ns)
        meta, stored_bundle = validate_config_bundle(payload)
        gz_bytes = gzip.compress(encode_json(stored_bundle), compresslevel=6)
        meta_bytes = encode_json(meta)
        with self.lock:
            target = self.config_dir(ns)
            old_size = 0
            if target.is_dir():
                for p in target.rglob("*"):
                    if p.is_file():
                        old_size += p.stat().st_size
            projected = self.total_storage_bytes() - old_size + len(gz_bytes) + len(meta_bytes)
            if projected > self.max_total_bytes:
                raise OverflowError("Server storage quota exceeded")
            atomic_write(target / "config.json.gz", gz_bytes)
            atomic_write(target / "meta.json", meta_bytes)
            return meta

    def get_config_gz(self, ns: str) -> tuple[bytes, dict]:
        ns = valid_namespace(ns)
        with self.lock:
            target = self.config_dir(ns)
            gz_path = target / "config.json.gz"
            meta_path = target / "meta.json"
            if not gz_path.is_file() or not meta_path.is_file():
                raise FileNotFoundError("No cloud config snapshot found in this namespace")
            return gz_path.read_bytes(), json.loads(meta_path.read_bytes())


class SyncHandler(BaseHTTPRequestHandler):
    server_version = f"EasyAgentHubSync/{__version__}"
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt: str, *args) -> None:
        logging.info("%s %s", self.client_ip(), fmt % args)

    def client_ip(self) -> str:
        peer = self.client_address[0]
        if peer in ("127.0.0.1", "::1"):
            fwd = self.headers.get("X-Real-IP", "").strip()
            if fwd and re.fullmatch(r"[0-9a-fA-F:.]+", fwd):
                return fwd
        return peer

    def send_json(self, status: int, value: object, head_only: bool = False) -> None:
        body = encode_json(value)
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.end_headers()
        if not head_only:
            self.wfile.write(body)

    def send_bytes(
        self,
        status: int,
        data: bytes,
        content_type: str,
        extra_headers: dict[str, str] | None = None,
        head_only: bool = False,
    ) -> None:
        self.send_response(status)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self.send_header("Cache-Control", "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        if extra_headers:
            for k, v in extra_headers.items():
                self.send_header(k, v)
        self.end_headers()
        if not head_only:
            self.wfile.write(data)

    def _drain_small_body(self) -> None:
        try:
            size = int(self.headers.get("Content-Length", "0"))
        except ValueError:
            size = -1
        if 0 < size <= 4 * 1024 * 1024:
            self.rfile.read(size)
        elif size > 4 * 1024 * 1024:
            self.close_connection = True

    def check_auth(self) -> bool:
        ip = self.client_ip()
        now = time.time()
        with self.server.auth_lock:
            fails = [t for t in self.server.auth_failures.get(ip, []) if now - t < 900]
            if len(fails) >= 10:
                self.server.auth_failures[ip] = fails
                self._drain_small_body()
                self.send_json(429, {"error": "Too many failed authentication attempts; retry later"})
                return False

        auth = self.headers.get("Authorization", "")
        expected = "Bearer " + self.server.store.token
        if hmac.compare_digest(auth, expected):
            with self.server.auth_lock:
                self.server.auth_failures.pop(ip, None)
            return True

        with self.server.auth_lock:
            fails = [t for t in self.server.auth_failures.get(ip, []) if now - t < 900]
            fails.append(now)
            self.server.auth_failures[ip] = fails
        self._drain_small_body()
        self.send_json(401, {"error": "Invalid or missing sync token"})
        return False

    def read_json_or_gzip_body(self, max_raw_bytes: int, max_decompressed_bytes: int) -> dict:
        try:
            size = int(self.headers.get("Content-Length", "-1"))
        except ValueError as exc:
            raise ValueError("Invalid Content-Length") from exc
        if size < 0:
            raise ValueError("Content-Length header is required")
        if size > max_raw_bytes:
            raise OverflowError(f"Request body exceeds limit ({max_raw_bytes} bytes)")
        raw = self.rfile.read(size)
        if len(raw) != size:
            raise ValueError("Incomplete request body")

        ctype = (self.headers.get("Content-Type") or "").lower()
        cenc = (self.headers.get("Content-Encoding") or "").lower()
        is_gz = "gzip" in ctype or "gzip" in cenc or raw[:2] == b"\x1f\x8b"
        if is_gz:
            raw = bounded_gunzip(raw, max_decompressed_bytes)
        try:
            return json.loads(raw.decode("utf-8"))
        except (UnicodeError, json.JSONDecodeError) as exc:
            raise ValueError(f"Invalid JSON body: {exc}") from exc

    def dispatch(self) -> None:
        self.connection.settimeout(120)
        store: SyncStore = self.server.store
        parsed = urlsplit(self.path)
        query = parse_qs(parsed.query)
        raw_parts = [unquote(seg) for seg in parsed.path.strip("/").split("/") if seg]
        is_head = self.command == "HEAD"
        is_read = self.command in ("GET", "HEAD")

        # Public health check (used for IP auto-discovery, exposes zero user data)
        if is_read and raw_parts in ([], ["health"], ["v1", "health"]):
            return self.send_json(
                200,
                {
                    "status": "ok",
                    "service": "easy-agenthub-sync",
                    "schema": 1,
                    "version": __version__,
                    "auth_required": True,
                    "max_skill_mb": store.max_skill_bytes // (1024 * 1024),
                    "max_total_mb": store.max_total_bytes // (1024 * 1024),
                    "server_time": utc_now_iso(),
                },
                head_only=is_head,
            )

        # Everything else requires valid Bearer token
        if not self.check_auth():
            return

        if is_read and raw_parts == ["v1", "auth", "verify"]:
            return self.send_json(
                200,
                {
                    "ok": True,
                    "service": "easy-agenthub-sync",
                    "version": __version__,
                    "namespaces": store.list_namespaces(),
                    "storage_bytes": store.total_storage_bytes(),
                    "quota_bytes": store.max_total_bytes,
                    "server_time": utc_now_iso(),
                },
                head_only=is_head,
            )

        # /v1/sync/<namespace>/...
        if len(raw_parts) >= 4 and raw_parts[0] == "v1" and raw_parts[1] == "sync":
            ns = raw_parts[2]
            sub = raw_parts[3:]

            # GET /v1/sync/<ns>/catalog
            if is_read and sub == ["catalog"]:
                return self.send_json(200, store.get_catalog(ns), head_only=is_head)

            # /v1/sync/<ns>/skills/<skill_id>
            if len(sub) == 2 and sub[0] == "skills":
                skill_id = sub[1]
                if is_read:
                    gz_bytes, meta = store.get_skill_gz(ns, skill_id)
                    fmt = (query.get("format") or [""])[0].lower()
                    if fmt == "json":
                        raw = bounded_gunzip(gz_bytes, store.max_skill_bytes * 2 + 4 * 1024 * 1024)
                        return self.send_bytes(
                            200,
                            raw,
                            "application/json; charset=utf-8",
                            {"X-Content-SHA256": meta["content_sha256"]},
                            head_only=is_head,
                        )
                    return self.send_bytes(
                        200,
                        gz_bytes,
                        "application/gzip",
                        {"X-Content-SHA256": meta["content_sha256"]},
                        head_only=is_head,
                    )
                if self.command == "PUT":
                    max_raw = store.max_skill_bytes * 2 + 4 * 1024 * 1024
                    payload = self.read_json_or_gzip_body(max_raw, max_raw)
                    saved = store.put_skill(ns, skill_id, payload)
                    return self.send_json(200, saved)
                if self.command == "DELETE":
                    store.delete_skill(ns, skill_id)
                    return self.send_json(200, {"deleted": True, "id": skill_id})
                return self.send_json(405, {"error": "Method not allowed"})

            # GET /v1/sync/<ns>/skills/<skill_id>/download.zip
            if is_read and len(sub) == 3 and sub[0] == "skills" and sub[2] == "download.zip":
                skill_id = sub[1]
                gz_bytes, meta = store.get_skill_gz(ns, skill_id)
                raw = bounded_gunzip(gz_bytes, store.max_skill_bytes * 2 + 4 * 1024 * 1024)
                bundle = json.loads(raw.decode("utf-8"))
                zbuf = io.BytesIO()
                with zipfile.ZipFile(zbuf, mode="w", compression=zipfile.ZIP_DEFLATED) as zf:
                    for f in bundle["files"]:
                        info = zipfile.ZipInfo(f"{meta['id']}/{f['path']}")
                        info.external_attr = ((f.get("mode", 0o644) & 0o777) | 0o100000) << 16
                        zf.writestr(info, base64.b64decode(f["content_b64"]))
                zip_bytes = zbuf.getvalue()
                return self.send_bytes(
                    200,
                    zip_bytes,
                    "application/zip",
                    {
                        "Content-Disposition": f'attachment; filename="{meta["id"]}.zip"',
                        "X-Content-SHA256": meta["content_sha256"],
                    },
                    head_only=is_head,
                )

            # /v1/sync/<ns>/config
            if sub == ["config"]:
                if is_read:
                    gz_bytes, meta = store.get_config_gz(ns)
                    fmt = (query.get("format") or [""])[0].lower()
                    if fmt == "json":
                        raw = bounded_gunzip(gz_bytes, 32 * 1024 * 1024)
                        return self.send_bytes(
                            200,
                            raw,
                            "application/json; charset=utf-8",
                            {"X-Content-SHA256": meta["sha256"]},
                            head_only=is_head,
                        )
                    return self.send_bytes(
                        200,
                        gz_bytes,
                        "application/gzip",
                        {"X-Content-SHA256": meta["sha256"]},
                        head_only=is_head,
                    )
                if self.command == "PUT":
                    payload = self.read_json_or_gzip_body(32 * 1024 * 1024, 32 * 1024 * 1024)
                    saved = store.put_config(ns, payload)
                    return self.send_json(200, saved)
                return self.send_json(405, {"error": "Method not allowed"})

        return self.send_json(404, {"error": "Not found"})

    def _handle(self) -> None:
        try:
            self.dispatch()
        except FileNotFoundError as exc:
            self.send_json(404, {"error": str(exc)})
        except OverflowError as exc:
            self.send_json(413, {"error": str(exc)})
        except ValueError as exc:
            self.send_json(400, {"error": str(exc)})
        except Exception as exc:
            logging.exception("Unhandled error handling %s %s", self.command, self.path)
            self.send_json(500, {"error": f"Internal server error: {exc}"})

    do_GET = _handle
    do_HEAD = _handle
    do_PUT = _handle
    do_POST = _handle
    do_DELETE = _handle


class SyncHTTPServer(ThreadingHTTPServer):
    daemon_threads = True
    allow_reuse_address = True

    def __init__(self, addr: tuple[str, int], store: SyncStore):
        self.store = store
        self.auth_lock = threading.Lock()
        self.auth_failures: dict[str, list[float]] = {}
        super().__init__(addr, SyncHandler)


def run_server(
    host: str,
    port: int,
    data_dir: str,
    token: str,
    max_skill_mb: int = 50,
    max_total_mb: int = 1024,
) -> None:
    logging.basicConfig(
        level=logging.INFO,
        format="%(asctime)s [%(levelname)s] %(message)s",
    )
    store = SyncStore(
        Path(data_dir),
        token=token,
        max_skill_mb=max_skill_mb,
        max_total_mb=max_total_mb,
    )
    httpd = SyncHTTPServer((host, port), store)
    logging.info(
        "Easy-AgentHub Cloud Sync v%s listening on http://%s:%d (data=%s, quota=%dMB)",
        __version__,
        host,
        port,
        data_dir,
        max_total_mb,
    )
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        logging.info("Shutting down...")
    finally:
        httpd.server_close()


def main() -> None:
    parser = argparse.ArgumentParser(description="Easy-AgentHub Cloud Sync Server")
    parser.add_argument("--host", default=os.environ.get("AGENTHUB_SYNC_HOST", "127.0.0.1"))
    parser.add_argument(
        "--port", type=int, default=int(os.environ.get("AGENTHUB_SYNC_PORT", "9446"))
    )
    parser.add_argument(
        "--data", default=os.environ.get("AGENTHUB_SYNC_DATA", "./data")
    )
    parser.add_argument(
        "--token", default=os.environ.get("AGENTHUB_SYNC_TOKEN", "")
    )
    parser.add_argument(
        "--max-skill-mb",
        type=int,
        default=int(os.environ.get("AGENTHUB_MAX_SKILL_MB", "50")),
    )
    parser.add_argument(
        "--max-total-mb",
        type=int,
        default=int(os.environ.get("AGENTHUB_MAX_TOTAL_MB", "1024")),
    )
    args = parser.parse_args()
    run_server(
        host=args.host,
        port=args.port,
        data_dir=args.data,
        token=args.token,
        max_skill_mb=args.max_skill_mb,
        max_total_mb=args.max_total_mb,
    )


if __name__ == "__main__":
    main()
