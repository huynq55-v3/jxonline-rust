#!/usr/bin/env python3
"""Sửa điều kiện lời thoại sau cửa thứ ba của Nga My."""
import argparse
from pathlib import Path

NEW_PATH = Path("script/西南北区/峨嵋派/峨嵋派/npc/emnpc04/emnpc04.lua")
OLD_PATH = Path("script/西南北区/峨嵋派/峨嵋派/npc/emnpc04/emnpc04.lua")


def patched(source: bytes) -> bytes:
    old = b"elseif (Uworld == 60) then"
    new = b"elseif (Uworld36 == 60) then"
    if source.count(new) == 1 and old not in source:
        return source
    if source.count(old) != 1 or new in source:
        raise ValueError("Không xác định được điều kiện thoại cửa thứ ba")
    return source.replace(old, new, 1)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, nargs="?", default=Path("data/server"))
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    path = args.root / NEW_PATH
    if not path.exists():
        path = args.root / OLD_PATH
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
