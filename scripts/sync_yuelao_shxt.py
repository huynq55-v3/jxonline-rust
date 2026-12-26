#!/usr/bin/env python3
"""Gỡ các Include / hook đời sau SHXT khỏi script Nguyệt Lão (月老.lua).

Chạy sau khi đồng bộ dữ liệu: python scripts/sync_yuelao_shxt.py [data/server]
Thêm --check để kiểm tra mà không ghi.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import re

YUELAO_REL = "script/西南北区/江津村/职能npc/月老.lua"

REMOVE_LINES = [
    rb'(?m)^[ \t]*Include\("\\\\script\\\\event\\\\valentine2007\\\\event\.lua"\);?[ \t]*(?:\r?\n|$)',
    rb'(?m)^[ \t]*Include\("\\\\script\\\\activitysys\\\\g_activity\.lua"\);?[ \t]*(?:\r?\n|$)',
    rb'(?m)^[ \t]*Include\("\\\\script\\\\dailogsys\\\\g_dialog\.lua"\);?[ \t]*(?:\r?\n|$)',
    rb'(?m)^[ \t]*Include\("\\\\script\\\\activitysys\\\\playerfunlib\.lua"\);?[ \t]*(?:\r?\n|$)',
    rb'(?m)^[ \t]*Include\("\\\\script\\\\activitysys\\\\answer\.lua"\);?[ \t]*(?:\r?\n|$)',
    rb'(?m)^[ \t]*G_ACTIVITY:OnMessage\("ClickNpc",[ \t]*tbDailog\)[ \t]*(?:\r?\n|$)',
]


def patch_bytes(content: bytes) -> bytes:
    bom = b"\xef\xbb\xbf" if content.startswith(b"\xef\xbb\xbf") else b""
    body = content.removeprefix(bom)
    for pattern in REMOVE_LINES:
        body = re.sub(pattern, b"", body)
    return bom + body


def sync(root: Path, check: bool = False) -> list[str]:
    path = root / YUELAO_REL
    if not path.is_file():
        raise FileNotFoundError(f"missing {path}")
    original = path.read_bytes()
    updated = patch_bytes(original)
    changed: list[str] = []
    if updated != original:
        changed.append(YUELAO_REL)
        if not check:
            path.write_bytes(updated)
    return changed


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("data_server", nargs="?", default="data/server")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()

    changed = sync(Path(args.data_server), check=args.check)
    if args.check:
        if changed:
            print("Pending updates:", ", ".join(changed))
            return 1
        print("OK: clean")
        return 0
    if changed:
        print("Updated:", ", ".join(changed))
    else:
        print("OK: already clean")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
