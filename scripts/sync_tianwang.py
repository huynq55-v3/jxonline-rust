#!/usr/bin/env python3
"""Đồng bộ nền Thiên Vương theo manifest và vá cục bộ SHXT (#561, #565).

Không ghi đè trọn script/global/skills_table.lua hay dữ liệu phái khác.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sync_quest_data
from sync_quest_data import SyncError, commit_files
import sync_six_sects_shxt

MANIFEST = Path(__file__).with_name("tianwang_data_manifest.json")
RECRUITER = "script/global/各派接引弟子/天王接引弟子.lua"
SKILLS_TABLE = "script/global/skills_table.lua"
TWENEMY01 = "script/两湖区/天王帮/天王岛山洞/npc/twenemy01/twenemy01.lua"
TWNPC03 = "script/两湖区/天王帮/天王帮/npc/twnpc03/twnpc03.lua"
TWNPC06 = "script/两湖区/天王帮/天王帮/npc/twnpc06/twnpc06.lua"
BOM = b"\xef\xbb\xbf"

ALLBROTHER_INC_RE = re.compile(
    rb'(?mi)^[ \t]*Include[ \t]*\("\\\\script\\\\event\\\\springfestival08\\\\allbrother\\\\findnpctask\.lua"\)[ \t]*\r?\n'
)
ALLBROTHER_BLOCK_RE = re.compile(
    rb"(?ms)^[ \t]*if[ \t]+allbrother_0801_CheckIsDialog\(205\)[ \t]*==[ \t]*1[ \t]+then[ \t]*\r?\n"
    rb"[ \t]*allbrother_0801_FindNpcTaskDialog\(205\)[ \t]*\r?\n"
    rb"[ \t]*return[ \t]+0;?[ \t]*\r?\n"
    rb"[ \t]*end[ \t]*\r?\n"
)

EVENTSYS_MAIN_RE = re.compile(
    rb"(?ms)^function main\(\)[ \t]*\r?\n.*?^end[ \t]*(?:\r?\n|$)"
)
EVENTSYS_INC_RE = re.compile(
    rb'(?mi)^[ \t]*Include\("\\\\script\\\\(?:misc\\\\eventsys\\\\eventsys|dailogsys\\\\dailog)\.lua"\)[ \t]*\r?\n'
)


def patch_recruiter_bytes(content: bytes) -> bytes:
    """Sửa add_tw(GetLevel()) -> add_tw(10) để nhập môn cấp cao không cấp vượt bậc."""
    bom = BOM if content.startswith(BOM) else b""
    body = content.removeprefix(bom)
    if b"add_tw(GetLevel())" in body:
        body, count = re.subn(rb"add_tw\(GetLevel\(\)\)", b"add_tw(10)", body)
        if count != 1:
            raise SyncError(f"{RECRUITER}: tìm thấy {count} chỗ add_tw(GetLevel()); không ghi")
    elif b"add_tw(10)" not in body:
        raise SyncError(f"{RECRUITER}: không tìm thấy add_tw(GetLevel()) hay add_tw(10); không ghi")
    return bom + body


def patch_skills_table_tw(content: bytes) -> bytes:
    """Chỉ vá add_tw (bỏ 708/1058/1059/1060) và tbAllSkill.tianwang[9]; không chạm phái khác."""
    bom = BOM if content.startswith(BOM) else b""
    body = content.removeprefix(bom)
    body = sync_six_sects_shxt.patch_function(body, "tw", (322, 323, 325), (708, 1058, 1059, 1060))

    block_re = re.compile(
        rb"(?ms)^(?P<indent>[ \t]+)tianwang[ \t]*=[ \t]*\{.*?^(?P=indent)\},?[ \t]*(?:\r?\n|$)"
    )
    matches = list(block_re.finditer(body))
    if len(matches) == 1:
        block = matches[0]
        def strip_708(m: re.Match[bytes]) -> bytes:
            cells = m[2].split(b",")
            if any(not c.strip().isdigit() for c in cells):
                raise SyncError(f"{SKILLS_TABLE}: tbAllSkill.tianwang[9] không hợp lệ")
            kept = [c for c in cells if int(c) != 708]
            return m[1] + b",".join(kept) + m[3]
        updated, count = re.subn(rb"(\[9\][ \t]*=[ \t]*\{)([^{}\r\n]*)(\})", strip_708, block[0])
        if count != 1:
            raise SyncError(f"{SKILLS_TABLE}: không tìm thấy tbAllSkill.tianwang[9]")
        body = body[:block.start()] + updated + body[block.end():]
    elif len(matches) > 1:
        raise SyncError(f"{SKILLS_TABLE}: có nhiều nhánh tbAllSkill.tianwang")

    return bom + body


def patch_twenemy01_bytes(content: bytes) -> bytes:
    """Sửa GetItemCount("Kê Huyết Thạch ") < 3 -> GetItemCount(91) < 3 (khớp twnpc02.lua)."""
    bom = BOM if content.startswith(BOM) else b""
    body = content.removeprefix(bom)
    old_call = 'GetItemCount("Kê Huyết Thạch ")'.encode("utf-8")
    if old_call in body:
        body, count = re.subn(re.escape(old_call), b"GetItemCount(91)", body)
        if count != 1:
            raise SyncError(f"{TWENEMY01}: tìm thấy {count} chỗ GetItemCount chuỗi; không ghi")
    elif b"GetItemCount(91)" not in body:
        raise SyncError(f"{TWENEMY01}: không tìm thấy GetItemCount Kê Huyết Thạch hay 91; không ghi")
    return bom + body


def patch_twnpc03_bytes(content: bytes) -> bytes:
    """Gỡ hook EventSys/dailogsys hậu SHXT trên Dương Hồ, giữ nguyên Uworld121."""
    bom = BOM if content.startswith(BOM) else b""
    body = content.removeprefix(bom)
    eol = b"\r\n" if b"\r\n" in body else b"\n"
    if b"function old_main()" not in body:
        raise SyncError(f"{TWNPC03}: thiếu hàm old_main(); không ghi")
    body = EVENTSYS_INC_RE.sub(b"", body)
    match = EVENTSYS_MAIN_RE.search(body)
    if match is None:
        raise SyncError(f"{TWNPC03}: không tìm thấy function main(); không ghi")
    clean_main = (
        b"function main()\n"
        b"\t-- SHXT #565: di thang vao old_main().\n"
        b"\told_main()\n"
        b"end\n"
    ).replace(b"\n", eol)
    if match.group(0) != clean_main:
        body = body[:match.start()] + clean_main + body[match.end():]
    if b"EventSys" in body:
        raise SyncError(f"{TWNPC03}: còn tham chiếu EventSys chưa xử lý; không ghi")
    return bom + body


def patch_twnpc06_bytes(content: bytes) -> bytes:
    """Gỡ Include và hook sự kiện hậu SHXT allbrother_0801 khỏi twnpc06.lua (Hà Tẩu)."""
    bom = BOM if content.startswith(BOM) else b""
    body = content.removeprefix(bom)
    body = ALLBROTHER_INC_RE.sub(b"", body)
    body = ALLBROTHER_BLOCK_RE.sub(b"", body)
    if b"allbrother_0801" in body:
        raise SyncError(f"{TWNPC06}: còn tham chiếu allbrother_0801 chưa xử lý; không ghi")
    return bom + body


def apply_local_patches(server_root: Path, check: bool = False) -> list[str]:
    targets = [
        (RECRUITER, patch_recruiter_bytes),
        (SKILLS_TABLE, patch_skills_table_tw),
        (TWENEMY01, patch_twenemy01_bytes),
        (TWNPC03, patch_twnpc03_bytes),
        (TWNPC06, patch_twnpc06_bytes),
    ]
    writes: dict[Path, bytes] = {}
    expected: dict[Path, bytes] = {}
    changed: list[str] = []
    for rel, patcher in targets:
        path = sync_quest_data.safe(server_root, rel)
        if not path.is_file():
            raise SyncError(f"Thiếu file cần vá: {rel}")
        original = path.read_bytes()
        updated = patcher(original)
        if updated != original:
            writes[path] = updated
            expected[path] = original
            changed.append(rel)
    if writes and not check:
        commit_files(writes, expected)
    return changed


def main(argv: list[str] | None = None) -> int:
    args = list(sys.argv[1:] if argv is None else argv)
    if "--patch-only" in args:
        parser = argparse.ArgumentParser(description=__doc__)
        parser.add_argument("--patch-only", action="store_true")
        parser.add_argument("--check", action="store_true")
        parser.add_argument("server_root", nargs="?", type=Path, default=Path("data/server"))
        ns = parser.parse_args(args)
        try:
            changed = apply_local_patches(ns.server_root, check=ns.check)
        except (OSError, ValueError, SyncError) as err:
            print(f"LỖI: {err}")
            return 1
        for rel in changed:
            print(("Cần vá: " if ns.check else "Đã vá: ") + rel)
        print(f"{len(changed)} file {'cần vá' if ns.check else 'đã vá'}.")
        return int(ns.check and bool(changed))

    parser = argparse.ArgumentParser(add_help=False)
    parser.add_argument("--output", type=Path, default=Path("data"))
    parser.add_argument("--check", action="store_true")
    known, _ = parser.parse_known_args(args)

    old_argv = sys.argv
    try:
        sys.argv = [old_argv[0], *args]
        rc = sync_quest_data.main(MANIFEST)
    finally:
        sys.argv = old_argv
    if rc != 0:
        return rc

    server_root = known.output / "server"
    if all((server_root / rel).is_file() for rel in (RECRUITER, SKILLS_TABLE, TWENEMY01, TWNPC03, TWNPC06)):
        try:
            changed = apply_local_patches(server_root, check=known.check)
        except (OSError, ValueError, SyncError) as err:
            print(f"LỖI: {err}")
            return 1
        for rel in changed:
            print(("Cần vá: " if known.check else "Đã vá: ") + rel)
        if known.check and changed:
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
