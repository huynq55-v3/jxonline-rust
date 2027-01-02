#!/usr/bin/env python3
"""Giới hạn kỹ năng khi nhập môn Nga My theo SHXT.

Chạy với thư mục data/server, thêm --check để chỉ kiểm tra.
"""
import argparse
from pathlib import Path

SCRIPT = Path("script/global/各派接引弟子/峨嵋接引弟子.lua")


def patched(source: bytes) -> bytes:
    old = b"add_em(GetLevel())"
    new = b"add_em(10)"
    if source.count(new) == 1 and old not in source:
        return source
    if source.count(old) != 1 or new in source:
        raise ValueError("Không xác định duy nhất lệnh cấp kỹ năng Nga My")
    return source.replace(old, new, 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, nargs="?", default=Path("data/server"))
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    path = args.root / SCRIPT
    if not path.exists():
        path = args.root / "script/global/各派接引弟子/峨嵋接引弟子.lua"
    try:
        before = path.read_bytes()
        after = patched(before)
        if before == after:
            return 0
        if args.check:
            print(f"Cần đồng bộ: {path}")
            return 1
        path.write_bytes(after)
    except (OSError, ValueError) as error:
        parser.exit(1, f"{error}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
