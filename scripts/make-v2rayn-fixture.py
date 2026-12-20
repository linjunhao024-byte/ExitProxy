#!/usr/bin/env python3
"""Create a minimal, privacy-safe v2rayN 7.x data fixture for ExitProxy tests.

The fixture contains only synthetic nodes/rules and is suitable for committing
to CI output artifacts or generating locally before running `cargo test`.
Usage: python scripts/make-v2rayn-fixture.py <output-dir>
"""

from __future__ import annotations

import json
import sqlite3
import sys
from pathlib import Path


PROFILE_COLUMNS = [
    "IndexId", "ConfigType", "Remarks", "Address", "Port", "Network",
    "StreamSecurity", "Sni", "Flow", "Password", "Username", "Fingerprint",
    "PublicKey", "ShortId", "SpiderX", "Mldsa65Verify", "ProtoExtra",
    "TransportExtra", "Subid", "RequestHost", "Path", "AllowInsecure",
    "Alpn", "HeaderType", "EchConfigList", "VerifyPeerCertByName", "Security",
]

RULES = [
    {"Id": "fixture-rule-01", "Remarks": "Fixture direct domain", "OutboundTag": "direct", "Enabled": True, "Domain": ["domain:falixnodes.net"]},
    {"Id": "fixture-rule-02", "Remarks": "Fixture direct process", "OutboundTag": "direct", "Enabled": True, "Process": ["tailscaled.exe"]},
    {"Id": "fixture-rule-03", "Remarks": "Fixture example domain", "OutboundTag": "direct", "Enabled": True, "Domain": ["domain:example.org"]},
    {"Id": "fixture-rule-04", "Remarks": "Fixture private network", "OutboundTag": "direct", "Enabled": True, "Ip": ["10.0.0.0/8"]},
    {"Id": "fixture-rule-05", "Remarks": "Fixture https port", "OutboundTag": "proxy", "Enabled": True, "Port": "443", "Network": "tcp"},
    {"Id": "fixture-rule-06", "Remarks": "Fixture block udp 443", "OutboundTag": "block", "Enabled": True, "Port": "443", "Network": "udp"},
    {"Id": "fixture-rule-07", "Remarks": "Fixture geo cn", "OutboundTag": "direct", "Enabled": True, "Domain": ["geosite:cn"]},
    {"Id": "fixture-rule-08", "Remarks": "Fixture full domain", "OutboundTag": "proxy", "Enabled": True, "Domain": ["full:api.example.com"]},
    {"Id": "fixture-rule-09", "Remarks": "Fixture lan range", "OutboundTag": "direct", "Enabled": True, "Ip": ["192.168.0.0/16"]},
    {"Id": "fixture-rule-10", "Remarks": "Fixture browser process", "OutboundTag": "proxy", "Enabled": True, "Process": ["chrome.exe"]},
    {"Id": "fixture-rule-11", "Remarks": "Fixture blocked domain", "OutboundTag": "block", "Enabled": True, "Domain": ["domain:ads.example.net"]},
]


def create_fixture(root: Path) -> None:
    (root / "guiConfigs").mkdir(parents=True, exist_ok=True)
    (root / "guiLogs").mkdir(parents=True, exist_ok=True)
    (root / "binConfigs").mkdir(parents=True, exist_ok=True)
    (root / "bin" / "srss").mkdir(parents=True, exist_ok=True)

    gui_config = {
        "IndexId": "fixture-node-1",
        "Inbound": [{"LocalPort": 10808, "Protocol": "socks", "UdpEnabled": True}],
        "SysProxyType": 0,
        "EnableTun": False,
        "SimpleDNSItem": {
            "RemoteDNS": "https://cloudflare-dns.com/dns-query",
            "FakeIP": False,
        },
        "TunModeItem": {
            "AutoRoute": True,
            "StrictRoute": True,
            "Stack": "gvisor",
            "Mtu": 9000,
        },
    }
    (root / "guiConfigs" / "guiNConfig.json").write_text(
        json.dumps(gui_config, indent=2), encoding="utf-8"
    )
    (root / "guiLogs" / "fixture.log").write_text(
        "2026-01-01 00:00:00 fixture log line\n", encoding="utf-8"
    )
    (root / "binConfigs" / "config.json").write_text(
        json.dumps({"log": {"loglevel": "warning"}, "inbounds": [], "outbounds": []}, indent=2),
        encoding="utf-8",
    )

    db_path = root / "guiConfigs" / "guiNDB.db"
    if db_path.exists():
        db_path.unlink()
    conn = sqlite3.connect(db_path)
    try:
        conn.execute(
            f"CREATE TABLE ProfileItem ({', '.join('\"' + c + '\" TEXT' for c in PROFILE_COLUMNS)})"
        )
        profile = {c: None for c in PROFILE_COLUMNS}
        profile.update(
            {
                "IndexId": "fixture-node-1",
                "ConfigType": "5",
                "Remarks": "Fixture VLESS Node",
                "Address": "example.com",
                "Port": "443",
                "Network": "raw",
                "StreamSecurity": "tls",
                "Sni": "example.com",
                "Flow": "",
                "Password": "11111111-1111-1111-1111-111111111111",
                "Username": "",
                "Fingerprint": "chrome",
                "PublicKey": "",
                "ShortId": "",
                "SpiderX": "/",
                "Mldsa65Verify": "",
                "ProtoExtra": "{}",
                "TransportExtra": "{}",
                "Subid": "fixture-sub",
                "RequestHost": "",
                "Path": "",
                "AllowInsecure": "false",
                "Alpn": "h2,http/1.1",
                "HeaderType": "none",
                "EchConfigList": "",
                "VerifyPeerCertByName": "",
                "Security": "auto",
            }
        )
        placeholders = ", ".join("?" for _ in PROFILE_COLUMNS)
        columns = ", ".join('"' + c + '"' for c in PROFILE_COLUMNS)
        conn.execute(
            f"INSERT INTO ProfileItem ({columns}) VALUES ({placeholders})",
            [profile[c] for c in PROFILE_COLUMNS],
        )
        conn.execute(
            "CREATE TABLE ProfileExItem (IndexId TEXT, Delay INTEGER, Speed REAL, Message TEXT, Sort INTEGER)"
        )
        conn.execute(
            "INSERT INTO ProfileExItem (IndexId, Delay, Speed, Message, Sort) VALUES (?, ?, ?, ?, ?)",
            ("fixture-node-1", 120, 10.5, "fixture", 1),
        )
        conn.execute(
            "CREATE TABLE RoutingItem (Id TEXT, Remarks TEXT, RuleSet TEXT, RuleNum INTEGER, IsActive INTEGER, Sort INTEGER)"
        )
        conn.execute(
            "INSERT INTO RoutingItem (Id, Remarks, RuleSet, RuleNum, IsActive, Sort) VALUES (?, ?, ?, ?, ?, ?)",
            (
                "fixture-routing",
                "Fixture Routing",
                json.dumps(RULES, ensure_ascii=False),
                len(RULES),
                1,
                1,
            ),
        )
        conn.execute(
            "CREATE TABLE SubItem (Id TEXT, Remarks TEXT, Url TEXT, Enabled INTEGER, UpdateTime INTEGER, AutoUpdateInterval INTEGER, Sort INTEGER)"
        )
        conn.execute(
            "INSERT INTO SubItem (Id, Remarks, Url, Enabled, UpdateTime, AutoUpdateInterval, Sort) VALUES (?, ?, ?, ?, ?, ?, ?)",
            ("fixture-sub", "Fixture Subscription", "https://example.invalid/sub", 0, 0, 0, 1),
        )
        conn.commit()
    finally:
        conn.close()


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: make-v2rayn-fixture.py <output-dir>", file=sys.stderr)
        return 2
    out = Path(sys.argv[1]).resolve()
    create_fixture(out)
    print(f"fixture ready: {out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())