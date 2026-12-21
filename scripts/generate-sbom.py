#!/usr/bin/env python3
"""Generate a CycloneDX 1.5 SBOM from Cargo.lock and package-lock.json.

Usage: python scripts/generate-sbom.py [--output sbom.cdx.json]
Deterministic, offline, and dependency-free (Python 3.11+ stdlib only).
"""

from __future__ import annotations

import argparse
import base64
import datetime as dt
import hashlib
import json
import sys
import tomllib
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def cargo_components() -> list[dict]:
    lock = ROOT / "src-tauri" / "Cargo.lock"
    if not lock.is_file():
        return []
    data = tomllib.loads(lock.read_text(encoding="utf-8"))
    components = []
    for pkg in data.get("package", []):
        name = pkg.get("name", "")
        version = pkg.get("version", "")
        if not name or not version:
            continue
        comp = {
            "type": "library",
            "bom-ref": f"pkg:cargo/{name}@{version}",
            "name": name,
            "version": version,
            "purl": f"pkg:cargo/{name}@{version}",
        }
        checksum = pkg.get("checksum")
        if checksum:
            comp["hashes"] = [{"alg": "SHA-256", "content": checksum}]
        components.append(comp)
    return components


def npm_components() -> list[dict]:
    lock = ROOT / "package-lock.json"
    if not lock.is_file():
        return []
    data = json.loads(lock.read_text(encoding="utf-8"))
    packages = data.get("packages", {})
    components = []
    if isinstance(packages, dict):
        for path, meta in packages.items():
            if not path or not isinstance(meta, dict):
                continue
            if "node_modules/" in path:
                name = path.split("node_modules/")[-1]
            else:
                name = meta.get("name") or path
            version = meta.get("version")
            if not name or not version:
                continue
            comp = {
                "type": "library",
                "bom-ref": f"pkg:npm/{name}@{version}",
                "name": name,
                "version": version,
                "purl": f"pkg:npm/{name}@{version}",
            }
            if meta.get("dev"):
                comp["properties"] = [{"name": "cdx:npm:dev", "value": "true"}]
            integrity = meta.get("integrity", "")
            if integrity.startswith("sha512-"):
                try:
                    digest = base64.b64decode(integrity.split("sha512-", 1)[1]).hex()
                    if len(digest) == 128:
                        comp["hashes"] = [{"alg": "SHA-512", "content": digest}]
                except Exception:
                    pass
            elif integrity.startswith("sha256-"):
                try:
                    digest = base64.b64decode(integrity.split("sha256-", 1)[1]).hex()
                    if len(digest) == 64:
                        comp["hashes"] = [{"alg": "SHA-256", "content": digest}]
                except Exception:
                    pass
            components.append(comp)
    return components


def bundled_components() -> list[dict]:
    """Components redistributed in the Windows full package (not source build deps)."""
    runtime_manifest = ROOT / "src-tauri" / "runtime-sources.json"
    bundled_meta = ROOT / "scripts" / "bundled-runtime.json"
    if not runtime_manifest.is_file() or not bundled_meta.is_file():
        return []
    sources = json.loads(runtime_manifest.read_text(encoding="utf-8")).get("sources", [])
    meta = json.loads(bundled_meta.read_text(encoding="utf-8"))
    bundled_ids = set(meta.get("bundledCores", []))
    components = []
    for source in sources:
        if source.get("id") not in bundled_ids:
            continue
        raw_version = str(source.get("version", ""))
        version = raw_version[1:] if raw_version[:1] in ("v", "V") else raw_version
        project = str(source.get("project", "")).rstrip("/")
        repo = project.removeprefix("https://github.com/")
        comp = {
            "type": "application",
            "bom-ref": f"pkg:github/{repo}@{version}",
            "name": str(source.get("id", "")),
            "version": version,
            "purl": f"pkg:github/{repo}@{version}",
            "licenses": [{"license": {"id": str(source.get("license", ""))}}],
            "externalReferences": [
                {"type": "website", "url": project},
                {"type": "vcs", "url": project},
                {"type": "distribution", "url": str(source.get("url", ""))},
            ],
            "properties": [
                {"name": "gatedock:distribution", "value": "windows-x64-full"},
                {"name": "gatedock:archive", "value": str(source.get("asset", ""))},
            ],
        }
        sha256 = str(source.get("sha256", ""))
        if len(sha256) == 64:
            comp["hashes"] = [{"alg": "SHA-256", "content": sha256}]
        components.append(comp)
    wintun = meta.get("wintun")
    if isinstance(wintun, dict):
        version = str(wintun.get("version", ""))
        comp = {
            "type": "library",
            "bom-ref": f"pkg:generic/wintun@{version}",
            "name": "wintun",
            "version": version,
            "licenses": [{"license": {"name": str(wintun.get("license", "Wintun Prebuilt Binaries License"))}}],
            "externalReferences": [{"type": "website", "url": str(wintun.get("project", ""))}],
            "properties": [
                {"name": "gatedock:distribution", "value": "windows-x64-full"},
                {"name": "gatedock:archive:sha256", "value": str(wintun.get("sha256", ""))},
                {"name": "gatedock:dll:sha256", "value": str(wintun.get("dllSha256", ""))},
                {"name": "gatedock:license", "value": str(wintun.get("license", ""))},
            ],
        }
        components.append(comp)
    return components


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", default="sbom.cdx.json")
    args = parser.parse_args()

    package_json = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))
    cargo_toml = tomllib.loads((ROOT / "src-tauri" / "Cargo.toml").read_text(encoding="utf-8"))
    version = package_json.get("version") or cargo_toml.get("package", {}).get("version", "0.0.0")

    unique: dict[str, dict] = {}
    for comp in cargo_components() + npm_components() + bundled_components():
        unique.setdefault(comp["bom-ref"], comp)
    components = [unique[k] for k in sorted(unique)]

    digest = hashlib.sha256(
        json.dumps(components, sort_keys=True, separators=(",", ":")).encode("utf-8")
    ).hexdigest()
    serial = uuid.uuid5(uuid.NAMESPACE_URL, f"gatedock-sbom:{version}:{digest}")

    bom = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "serialNumber": f"urn:uuid:{serial}",
        "version": 1,
        "metadata": {
            "timestamp": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "tools": {"components": [{"type": "application", "name": "gatedock-sbom-script", "version": "1.0.0"}]},
            "component": {
                "type": "application",
                "bom-ref": f"pkg:generic/gatedock@{version}",
                "name": "gatedock",
                "version": version,
                "licenses": [{"license": {"id": "GPL-3.0-only"}}],
            },
        },
        "components": components,
    }
    out = Path(args.output)
    if not out.is_absolute():
        out = ROOT / out
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(bom, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"SBOM written: {out} ({len(components)} components)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())