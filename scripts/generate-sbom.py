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


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", default="sbom.cdx.json")
    args = parser.parse_args()

    package_json = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))
    cargo_toml = tomllib.loads((ROOT / "src-tauri" / "Cargo.toml").read_text(encoding="utf-8"))
    version = package_json.get("version") or cargo_toml.get("package", {}).get("version", "0.0.0")

    unique: dict[str, dict] = {}
    for comp in cargo_components() + npm_components():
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