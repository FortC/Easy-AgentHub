"""Validation, deterministic hashing, and atomic file helpers for agenthub-sync."""

from __future__ import annotations

import base64
import gzip
import hashlib
import io
import json
import os
import re
import time
import uuid
from pathlib import Path, PurePosixPath

HASH_RE = re.compile(r"^[0-9a-f]{64}$")
SLUG_RE = re.compile(r"^[A-Za-z0-9._-]{1,120}$")
NAMESPACE_RE = re.compile(r"^[A-Za-z0-9._-]{1,64}$")

WINDOWS_RESERVED = {
    "CON", "PRN", "AUX", "NUL",
    "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
    "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
}


def utc_now_iso() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def encode_json(value: object) -> bytes:
    return json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode("utf-8")


def atomic_write(path: Path, data: bytes) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(f"{path.name}.{uuid.uuid4().hex}.tmp")
    try:
        with tmp.open("xb") as f:
            f.write(data)
            f.flush()
            os.fsync(f.fileno())
        os.replace(str(tmp), str(path))
    finally:
        try:
            tmp.unlink(missing_ok=True)
        except OSError:
            pass


def valid_namespace(ns: str) -> str:
    if not isinstance(ns, str) or ns in (".", "..") or not NAMESPACE_RE.fullmatch(ns):
        raise ValueError("Invalid namespace (allowed: 1-64 chars of A-Za-z0-9._-)")
    return ns


def valid_slug(name: str, label: str = "identifier") -> str:
    if not isinstance(name, str):
        raise ValueError(f"Invalid {label}")
    s = name.strip()
    if s in ("", ".", "..") or "/" in s or "\\" in s or ".." in s or not SLUG_RE.fullmatch(s):
        raise ValueError(f"Invalid {label}: {name!r}")
    return s


def valid_rel_path(rel: str) -> str:
    if not isinstance(rel, str) or not rel or len(rel) > 240 or "\\" in rel:
        raise ValueError(f"Invalid relative path: {rel!r}")
    if rel.startswith("/") or rel.endswith("/"):
        raise ValueError(f"Path must be relative and non-directory: {rel!r}")
    p = PurePosixPath(rel)
    if p.is_absolute():
        raise ValueError(f"Absolute path not allowed: {rel!r}")
    parts = p.parts
    if not parts:
        raise ValueError(f"Empty path: {rel!r}")
    for part in parts:
        if part in ("", ".", ".."):
            raise ValueError(f"Path traversal not allowed: {rel!r}")
        if part.endswith(" ") or part.endswith("."):
            raise ValueError(f"Trailing space or dot not allowed: {rel!r}")
        if any(ord(c) < 32 or c in ':<>\"|?*' for c in part):
            raise ValueError(f"Illegal character in path: {rel!r}")
        stem = part.split(".", 1)[0].upper()
        if stem in WINDOWS_RESERVED:
            raise ValueError(f"Reserved filename in path: {rel!r}")
    return "/".join(parts)


def compute_skill_content_hash(file_entries: list[dict]) -> str:
    """Canonical SHA-256 over sorted (path, size, file_sha256) tuples.

    Must remain byte-for-byte compatible with the Rust client's computation:
    each sorted file contributes `f"{path}:{size}:{sha256}\n"` in UTF-8.
    """
    h = hashlib.sha256()
    for item in sorted(file_entries, key=lambda x: x["path"]):
        line = f"{item['path']}:{item['size']}:{item['sha256']}\n"
        h.update(line.encode("utf-8"))
    return h.hexdigest()


def bounded_gunzip(raw: bytes, max_output_bytes: int) -> bytes:
    """Safely decompress gzip data with strict output size cap against zip bombs."""
    out = io.BytesIO()
    total = 0
    with gzip.GzipFile(fileobj=io.BytesIO(raw), mode="rb") as gz:
        while True:
            chunk = gz.read(65536)
            if not chunk:
                break
            total += len(chunk)
            if total > max_output_bytes:
                raise ValueError(
                    f"Decompressed payload exceeds limit ({max_output_bytes} bytes)"
                )
            out.write(chunk)
    return out.getvalue()


def validate_skill_bundle(
    payload: dict, expected_skill_id: str, max_skill_bytes: int
) -> tuple[dict, list[dict]]:
    """Validate an uploaded skill bundle and return (normalized_meta, normalized_files).

    Each item in normalized_files keeps content_b64 verified against sha256 and size.
    """
    if not isinstance(payload, dict):
        raise ValueError("Skill bundle must be a JSON object")
    if payload.get("schema", 1) != 1:
        raise ValueError("Unsupported bundle schema version")

    skill_id = valid_slug(payload.get("id", expected_skill_id), "skill_id")
    if skill_id != expected_skill_id:
        raise ValueError("Skill id in payload does not match URL path")

    name = str(payload.get("name") or skill_id).strip()[:160] or skill_id
    description = str(payload.get("description") or "").strip()[:1000]
    raw_ver = payload.get("version")
    version = str(raw_ver).strip()[:64] if raw_ver is not None and str(raw_ver).strip() else None
    device_name = str(payload.get("device_name") or "").strip()[:120]
    files_raw = payload.get("files")
    if not isinstance(files_raw, list) or len(files_raw) == 0:
        raise ValueError("Skill bundle must contain at least one file")
    if len(files_raw) > 5000:
        raise ValueError("Too many files in a single skill (max 5000)")

    seen_lower: set[str] = set()
    normalized_files: list[dict] = []
    meta_files: list[dict] = []
    total_size = 0

    for item in files_raw:
        if not isinstance(item, dict):
            raise ValueError("Each file entry must be an object")
        rel = valid_rel_path(item.get("path", ""))
        low = rel.lower()
        if low in seen_lower:
            raise ValueError(f"Duplicate file path in skill: {rel}")
        seen_lower.add(low)

        b64 = item.get("content_b64")
        if not isinstance(b64, str):
            raise ValueError(f"Missing content_b64 for file: {rel}")
        try:
            raw_bytes = base64.b64decode(b64.encode("ascii"), validate=True)
        except Exception as exc:
            raise ValueError(f"Invalid base64 for file {rel}: {exc}") from exc

        actual_size = len(raw_bytes)
        expected_size = item.get("size")
        if expected_size is not None and int(expected_size) != actual_size:
            raise ValueError(f"File size mismatch for {rel}")

        actual_sha = sha256_hex(raw_bytes)
        expected_sha = item.get("sha256")
        if expected_sha is not None:
            if not isinstance(expected_sha, str) or not HASH_RE.fullmatch(expected_sha):
                raise ValueError(f"Invalid sha256 format for {rel}")
            if expected_sha != actual_sha:
                raise ValueError(f"File checksum mismatch for {rel}")

        total_size += actual_size
        if total_size > max_skill_bytes:
            raise ValueError(
                f"Skill total size exceeds server limit ({max_skill_bytes // (1024 * 1024)} MB)"
            )

        mode = int(item.get("mode", 0o644)) & 0o777
        if mode == 0:
            mode = 0o644

        normalized_files.append(
            {
                "path": rel,
                "size": actual_size,
                "sha256": actual_sha,
                "mode": mode,
                "content_b64": b64,
            }
        )
        meta_files.append({"path": rel, "size": actual_size, "sha256": actual_sha, "mode": mode})

    normalized_files.sort(key=lambda x: x["path"])
    meta_files.sort(key=lambda x: x["path"])

    content_sha256 = compute_skill_content_hash(meta_files)
    claimed_sha = payload.get("content_sha256")
    if claimed_sha and claimed_sha != content_sha256:
        raise ValueError("Skill content_sha256 mismatch")

    now_iso = utc_now_iso()
    meta = {
        "schema": 1,
        "id": skill_id,
        "name": name,
        "description": description,
        "version": version,
        "content_sha256": content_sha256,
        "file_count": len(meta_files),
        "total_size": total_size,
        "updated_at": now_iso,
        "device_name": device_name,
        "files": meta_files,
    }
    return meta, normalized_files


def validate_config_bundle(payload: dict, max_config_bytes: int = 16 * 1024 * 1024) -> tuple[dict, dict]:
    """Validate uploaded sanitized hub config + global rules bundle."""
    if not isinstance(payload, dict):
        raise ValueError("Config bundle must be a JSON object")
    if payload.get("schema", 1) != 1:
        raise ValueError("Unsupported config bundle schema")

    raw_hub_json = payload.get("hub_sanitized_json")
    if not isinstance(raw_hub_json, str) or not raw_hub_json.strip():
        raise ValueError("Missing hub_sanitized_json")
    if len(raw_hub_json.encode("utf-8")) > max_config_bytes:
        raise ValueError("hub_sanitized_json exceeds size limit")

    try:
        parsed_hub = json.loads(raw_hub_json)
    except json.JSONDecodeError as exc:
        raise ValueError(f"hub_sanitized_json is not valid JSON: {exc}") from exc
    if not isinstance(parsed_hub, dict):
        raise ValueError("hub_sanitized_json must be a JSON object")

    device_name = str(payload.get("device_name") or "").strip()[:120]
    rules_in = payload.get("rules") or []
    if not isinstance(rules_in, list) or len(rules_in) > 200:
        raise ValueError("Invalid rules list")

    seen_rules: set[str] = set()
    normalized_rules: list[dict] = []
    rule_metas: list[dict] = []
    total_size = len(raw_hub_json.encode("utf-8"))

    for r in rules_in:
        if not isinstance(r, dict):
            raise ValueError("Each rule entry must be an object")
        fname = valid_slug(r.get("filename", ""), "rule filename")
        low = fname.lower()
        if low in seen_rules:
            raise ValueError(f"Duplicate rule filename: {fname}")
        seen_rules.add(low)

        b64 = r.get("content_b64")
        if not isinstance(b64, str):
            raise ValueError(f"Missing content_b64 for rule: {fname}")
        try:
            raw_bytes = base64.b64decode(b64.encode("ascii"), validate=True)
        except Exception as exc:
            raise ValueError(f"Invalid base64 for rule {fname}: {exc}") from exc

        size = len(raw_bytes)
        sha = sha256_hex(raw_bytes)
        if r.get("sha256") and r["sha256"] != sha:
            raise ValueError(f"Checksum mismatch for rule {fname}")
        total_size += size
        if total_size > max_config_bytes:
            raise ValueError("Config + rules bundle exceeds size limit")

        normalized_rules.append(
            {
                "filename": fname,
                "size": size,
                "sha256": sha,
                "content_b64": b64,
            }
        )
        rule_metas.append(
            {
                "filename": fname,
                "size": size,
                "sha256": sha,
                "updated_at": utc_now_iso(),
                "device_name": device_name,
            }
        )

    normalized_rules.sort(key=lambda x: x["filename"])
    rule_metas.sort(key=lambda x: x["filename"])

    now_iso = utc_now_iso()
    h = hashlib.sha256()
    h.update(raw_hub_json.encode("utf-8"))
    for rm in rule_metas:
        h.update(f"\n{rm['filename']}:{rm['size']}:{rm['sha256']}".encode("utf-8"))
    bundle_sha = h.hexdigest()

    meta = {
        "schema": 1,
        "exists": True,
        "sha256": bundle_sha,
        "size": total_size,
        "updated_at": now_iso,
        "device_name": device_name,
        "mcp_count": len(parsed_hub.get("mcps") or []),
        "preset_count": len(parsed_hub.get("presets") or []),
        "cli_count": len(parsed_hub.get("cli_tools") or []),
        "agent_count": len(parsed_hub.get("agents") or []),
        "rule_count": len(rule_metas),
        "rules": rule_metas,
    }
    stored_bundle = {
        "schema": 1,
        "sha256": bundle_sha,
        "updated_at": now_iso,
        "device_name": device_name,
        "hub_sanitized_json": raw_hub_json,
        "rules": normalized_rules,
    }
    return meta, stored_bundle
