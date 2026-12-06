"""Unit and integration tests for Easy-AgentHub Cloud Sync Server."""

from __future__ import annotations

import base64
import gzip
import json
import tempfile
import threading
import unittest
from pathlib import Path
from urllib.error import HTTPError
from urllib.request import Request, urlopen

import sys

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from agenthub_sync.protocol import (  # noqa: E402
    compute_skill_content_hash,
    sha256_hex,
    valid_rel_path,
    valid_slug,
)
from agenthub_sync.server import SyncHTTPServer, SyncStore  # noqa: E402


class TestAgentHubSyncServer(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.token = "test-sync-token-1234567890"
        self.store = SyncStore(Path(self.tmp.name), token=self.token, max_skill_mb=5, max_total_mb=20)
        self.server = SyncHTTPServer(("127.0.0.1", 0), self.store)
        self.port = self.server.server_address[1]
        self.base = f"http://127.0.0.1:{self.port}"
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()

    def tearDown(self) -> None:
        self.server.shutdown()
        self.server.server_close()
        self.tmp.cleanup()

    def _req(self, method: str, path: str, body: bytes | None = None, token: str | None = None, content_type: str = "application/json"):
        headers = {}
        if token is not None:
            headers["Authorization"] = f"Bearer {token}"
        if body is not None:
            headers["Content-Type"] = content_type
        req = Request(self.base + path, data=body, headers=headers, method=method)
        with urlopen(req, timeout=10) as resp:
            return resp.status, resp.headers, resp.read()

    def test_health_is_public_and_catalog_requires_auth(self) -> None:
        status, _, raw = self._req("GET", "/v1/health")
        self.assertEqual(status, 200)
        data = json.loads(raw)
        self.assertEqual(data["service"], "easy-agenthub-sync")

        with self.assertRaises(HTTPError) as ctx:
            self._req("GET", "/v1/sync/default/catalog")
        self.assertEqual(ctx.exception.code, 401)

        status, _, raw = self._req("GET", "/v1/auth/verify", token=self.token)
        self.assertEqual(status, 200)
        self.assertTrue(json.loads(raw)["ok"])

    def test_skill_push_catalog_pull_zip_delete_roundtrip(self) -> None:
        md_bytes = b"---\nname: demo-skill\ndescription: Hello cloud\n---\n# Demo\n"
        py_bytes = b"print('hello')\n"
        files = [
            {
                "path": "SKILL.md",
                "size": len(md_bytes),
                "sha256": sha256_hex(md_bytes),
                "mode": 0o644,
                "content_b64": base64.b64encode(md_bytes).decode("ascii"),
            },
            {
                "path": "scripts/run.py",
                "size": len(py_bytes),
                "sha256": sha256_hex(py_bytes),
                "mode": 0o755,
                "content_b64": base64.b64encode(py_bytes).decode("ascii"),
            },
        ]
        content_sha = compute_skill_content_hash(files)
        bundle = {
            "schema": 1,
            "id": "demo-skill",
            "name": "demo-skill",
            "description": "Hello cloud",
            "version": "1.0.0",
            "device_name": "PC-A",
            "content_sha256": content_sha,
            "files": files,
        }
        gz_payload = gzip.compress(json.dumps(bundle).encode("utf-8"))
        status, _, raw = self._req(
            "PUT",
            "/v1/sync/default/skills/demo-skill",
            body=gz_payload,
            token=self.token,
            content_type="application/gzip",
        )
        self.assertEqual(status, 200)
        saved = json.loads(raw)
        self.assertEqual(saved["content_sha256"], content_sha)
        self.assertEqual(saved["file_count"], 2)

        # Catalog lists the skill
        status, _, raw = self._req("GET", "/v1/sync/default/catalog", token=self.token)
        self.assertEqual(status, 200)
        cat = json.loads(raw)
        self.assertEqual(len(cat["skills"]), 1)
        self.assertEqual(cat["skills"][0]["id"], "demo-skill")
        self.assertEqual(cat["skills"][0]["device_name"], "PC-A")

        # Pull gzip bundle
        status, headers, raw = self._req("GET", "/v1/sync/default/skills/demo-skill", token=self.token)
        self.assertEqual(status, 200)
        self.assertEqual(headers.get("X-Content-SHA256"), content_sha)
        pulled = json.loads(gzip.decompress(raw).decode("utf-8"))
        self.assertEqual(len(pulled["files"]), 2)
        self.assertEqual(base64.b64decode(pulled["files"][0]["content_b64"]), md_bytes)

        # Download zip works too
        status, headers, zip_raw = self._req(
            "GET", "/v1/sync/default/skills/demo-skill/download.zip", token=self.token
        )
        self.assertEqual(status, 200)
        self.assertTrue(zip_raw.startswith(b"PK"))

        # Delete from cloud
        status, _, _ = self._req("DELETE", "/v1/sync/default/skills/demo-skill", token=self.token)
        self.assertEqual(status, 200)
        status, _, raw = self._req("GET", "/v1/sync/default/catalog", token=self.token)
        self.assertEqual(len(json.loads(raw)["skills"]), 0)

    def test_config_and_rules_roundtrip(self) -> None:
        rule_bytes = b"# Global Rules\nAlways answer in Chinese.\n"
        payload = {
            "schema": 1,
            "device_name": "LAPTOP-B",
            "hub_sanitized_json": json.dumps({"schema_version": 2, "mcps": [{"id": "ctx7"}], "presets": [], "cli_tools": [], "agents": []}),
            "rules": [
                {
                    "filename": "global-rules.md",
                    "size": len(rule_bytes),
                    "sha256": sha256_hex(rule_bytes),
                    "content_b64": base64.b64encode(rule_bytes).decode("ascii"),
                }
            ],
        }
        gz_payload = gzip.compress(json.dumps(payload).encode("utf-8"))
        status, _, raw = self._req(
            "PUT",
            "/v1/sync/work/config",
            body=gz_payload,
            token=self.token,
            content_type="application/gzip",
        )
        self.assertEqual(status, 200)
        meta = json.loads(raw)
        self.assertEqual(meta["mcp_count"], 1)
        self.assertEqual(meta["rule_count"], 1)

        status, _, raw = self._req("GET", "/v1/sync/work/config", token=self.token)
        self.assertEqual(status, 200)
        pulled = json.loads(gzip.decompress(raw).decode("utf-8"))
        self.assertEqual(len(pulled["rules"]), 1)
        self.assertEqual(base64.b64decode(pulled["rules"][0]["content_b64"]), rule_bytes)

    def test_rejects_path_traversal(self) -> None:
        with self.assertRaises(ValueError):
            valid_slug("../evil")
        with self.assertRaises(ValueError):
            valid_rel_path("../../etc/passwd")
        with self.assertRaises(ValueError):
            valid_rel_path("a\\b.txt")
        with self.assertRaises(ValueError):
            valid_rel_path("CON.txt")


if __name__ == "__main__":
    unittest.main()
