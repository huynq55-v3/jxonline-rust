#!/usr/bin/env python3
"""Cập nhật script nhập môn Nga My trong data/server/ (data/ không nằm trong git).

Cách dùng:
    python3 scripts/sync_nga_my_nhap_mon.py

Chạy lại nhiều lần vẫn an toàn: đổi `add_em(GetLevel())` thành `add_em(10)` trong
`script/global/各派接引弟子/峨嵋接引弟子.lua` để nhập môn chỉ cho skill 85 và 80.
"""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RECRUITER = "script/global/各派接引弟子/峨嵋接引弟子.lua"


def find_case_insensitive(base: Path, rel: str) -> Path | None:
    cur = base
    for part in rel.split("/"):
        if not cur.is_dir():
            return None
        cur = next((p for p in cur.iterdir() if p.name.lower() == part.lower()), None)
        if cur is None:
            return None
    return cur


def main() -> int:
    server = ROOT / "data" / "server"
    path = find_case_insensitive(server, RECRUITER)
    if path is None:
        print(f"LỖI: không tìm thấy {RECRUITER} trong {server}", file=sys.stderr)
        return 1

    old = path.read_bytes()
    new = old.replace(b"add_em(GetLevel())", b"add_em(10)")
    if b"add_em(10)" not in new:
        print(f"LỖI: {path} khác bản đã biết: không thấy add_em", file=sys.stderr)
        return 1

    if new != old:
        path.write_bytes(new)
        print(f"Đã cập nhật {path} -> add_em(10).")
    else:
        print(f"Không thay đổi: {path} đã dùng add_em(10).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
