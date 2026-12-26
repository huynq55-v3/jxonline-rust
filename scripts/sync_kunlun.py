#!/usr/bin/env python3
"""Đồng bộ nền Côn Lôn theo manifest và vá cục bộ SHXT (#560, #563).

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

MANIFEST = Path(__file__).with_name("kunlun_data_manifest.json")
RECRUITER = "script/global/各派接引弟子/昆仑接引弟子.lua"
SKILLS_TABLE = "script/global/skills_table.lua"
TONG_XIYAN = "script/西北北区/昆仑派/昆仑派/npc/路人_童夕颜.lua"
XUANJIZI = "script/西北北区/昆仑派/正殿/npc/路人_璇玑子.lua"
L60_CHEST = "script/西北北区/黄河源头/留仙洞六层/obj/捡拾_kll60_宝箱.lua"
SNOW_LEOPARD = "script/西北北区/药王谷/雪豹洞一层/npc/战斗_kll30_雪豹.lua"
BOM = b"\xef\xbb\xbf"

EVENTSYS_MAIN_RE = re.compile(
    rb"(?ms)^function main\(\)[ \t]*\r?\n.*?^end[ \t]*(?:\r?\n|$)"
)
EVENTSYS_INC_RE = re.compile(
    rb'(?mi)^[ \t]*Include\("\\\\script\\\\(?:misc\\\\eventsys\\\\eventsys|dailogsys\\\\dailog)\.lua"\)[ \t]*\r?\n'
)
XUANJIZI_INC_RE = re.compile(
    rb'(?mi)^[ \t]*(?:--[^\r\n]*)?Include\("\\\\script\\\\(?:task\\\\lv120skill\\\\head|misc\\\\daiyitoushi\\\\toushi_function|task\\\\150skilltask\\\\g_task|dailogsys\\\\g_dialog)\.lua"\)[^\r\n]*\r?\n'
)

KL_CHECK_YES_PATTERN = re.compile(
    rb"(?ms)^function kl_check_yes\(\)[^\r\n]*\r?\n.*?^end;[ \t]*(?:\r?\n|$)"
)
KL_CHECK_YES_CLEAN = (
    b"function kl_check_yes()\n"
    b"\t-- SHXT #563: da vo hieu hoa ma sao chep sai tu Nga My.\n"
    b"end;\n"
)


def patch_recruiter_bytes(content: bytes) -> bytes:
    """Sửa add_kl(GetLevel()) -> add_kl(10) và vô hiệu hóa kl_check_yes() sai từ Nga My."""
    bom = BOM if content.startswith(BOM) else b""
    body = content.removeprefix(bom)
    eol = b"\r\n" if b"\r\n" in body else b"\n"

    if b"add_kl(GetLevel())" in body:
        body, count = re.subn(rb"add_kl\(GetLevel\(\)\)", b"add_kl(10)", body)
        if count != 1:
            raise SyncError(f"{RECRUITER}: tìm thấy {count} chỗ add_kl(GetLevel()); không ghi")
    elif b"add_kl(10)" not in body:
        raise SyncError(f"{RECRUITER}: không tìm thấy add_kl(GetLevel()) hay add_kl(10); không ghi")

    clean_fn = KL_CHECK_YES_CLEAN.replace(b"\n", eol)
    match = KL_CHECK_YES_PATTERN.search(body)
    if match is None:
        raise SyncError(f"{RECRUITER}: không tìm thấy hàm kl_check_yes(); không ghi")
    if match.group(0) != clean_fn:
        body = body[:match.start()] + clean_fn + body[match.end():]
    return bom + body


def patch_skills_table_kl(content: bytes) -> bytes:
    """Chỉ vá add_kl (giữ 630, bỏ 717/1080/1081) và tbAllSkill.kunlun[9]; không chạm phái khác."""
    bom = BOM if content.startswith(BOM) else b""
    body = content.removeprefix(bom)
    body = sync_six_sects_shxt.patch_function(body, "kl", (372, 375, 394), (717, 1080, 1081))
    if not re.search(rb"AddMagic\(630[,)]", body):
        raise SyncError(f"{SKILLS_TABLE}: add_kl thiếu kỹ năng 630 được duyệt giữ lại")

    # Chỉ sửa hàng [9] trong nhánh kunlun của tbAllSkill (nếu bảng này tồn tại).
    block_re = re.compile(
        rb"(?ms)^(?P<indent>[ \t]+)kunlun[ \t]*=[ \t]*\{.*?^(?P=indent)\},?[ \t]*(?:\r?\n|$)"
    )
    matches = list(block_re.finditer(body))
    if len(matches) == 1:
        block = matches[0]
        def strip_717(m: re.Match[bytes]) -> bytes:
            cells = m[2].split(b",")
            if any(not c.strip().isdigit() for c in cells):
                raise SyncError(f"{SKILLS_TABLE}: tbAllSkill.kunlun[9] không hợp lệ")
            kept = [c for c in cells if int(c) != 717]
            return m[1] + b",".join(kept) + m[3]
        updated, count = re.subn(rb"(\[9\][ \t]*=[ \t]*\{)([^{}\r\n]*)(\})", strip_717, block[0])
        if count != 1:
            raise SyncError(f"{SKILLS_TABLE}: không tìm thấy tbAllSkill.kunlun[9]")
        body = body[:block.start()] + updated + body[block.end():]
    elif len(matches) > 1:
        raise SyncError(f"{SKILLS_TABLE}: có nhiều nhánh tbAllSkill.kunlun")

    return bom + body


def patch_eventsys_to_old_main(rel: str, content: bytes) -> bytes:
    """Gỡ hook EventSys/dailogsys hậu SHXT và cho main() gọi thẳng old_main()."""
    bom = BOM if content.startswith(BOM) else b""
    body = content.removeprefix(bom)
    eol = b"\r\n" if b"\r\n" in body else b"\n"
    if b"function old_main()" not in body:
        raise SyncError(f"{rel}: thiếu hàm old_main(); không ghi")
    body = EVENTSYS_INC_RE.sub(b"", body)
    match = EVENTSYS_MAIN_RE.search(body)
    if match is None:
        raise SyncError(f"{rel}: không tìm thấy function main(); không ghi")
    clean_main = (
        b"function main()\n"
        b"\t-- SHXT #564: di thang vao old_main().\n"
        b"\told_main()\n"
        b"end\n"
    ).replace(b"\n", eol)
    if match.group(0) != clean_main:
        body = body[:match.start()] + clean_main + body[match.end():]
    if b"EventSys" in body:
        raise SyncError(f"{rel}: còn tham chiếu EventSys chưa xử lý; không ghi")
    return bom + body


def patch_xuanjizi_bytes(content: bytes) -> bytes:
    """Bỏ G_TASK/lv120skill/daiyitoushi ở main() và gọi thẳng common_talk()."""
    bom = BOM if content.startswith(BOM) else b""
    body = content.removeprefix(bom)
    eol = b"\r\n" if b"\r\n" in body else b"\n"
    if b"function common_talk()" not in body:
        raise SyncError(f"{XUANJIZI}: thiếu hàm common_talk(); không ghi")
    body = XUANJIZI_INC_RE.sub(b"", body)
    match = EVENTSYS_MAIN_RE.search(body)
    if match is None:
        raise SyncError(f"{XUANJIZI}: không tìm thấy function main(); không ghi")
    clean_main = (
        b"function main()\n"
        b"\t-- SHXT #564: di thang vao common_talk().\n"
        b"\tcommon_talk()\n"
        b"end\n"
    ).replace(b"\n", eol)
    if match.group(0) != clean_main:
        body = body[:match.start()] + clean_main + body[match.end():]
    # oldentence() có thể được gọi từ script khác. Giữ đường gọi này trong SHXT.
    old_menu = re.compile(rb'(?ms)^\tlocal tbDes = \{"[^\r\n]*#daiyitoushi_main\(9\)[^\r\n]*\r?\n.*?^\tSay\([^\r\n]*getn\(tbDes\)[^\r\n]*\r?\n')
    body = old_menu.sub(b"\tcommon_talk()" + eol, body)
    # check_skill() chỉ còn một Say cũ đang hoạt động, làm hiện hai hội thoại.
    check = re.compile(rb"(?ms)^function check_skill\(\)[^\r\n]*\r?\n.*?^end[;]?[ \t]*(?:\r?\n|$)")
    replacement = (b"function check_skill()\n"
                   b"\t-- SHXT #572: khong mo hoi thoai ky nang sau moc 90.\n"
                   b"end\n").replace(b"\n", eol)
    body, count = check.subn(lambda _: replacement, body)
    if count != 1:
        raise SyncError(f"{XUANJIZI}: không tìm thấy duy nhất check_skill(); không ghi")
    return bom + body


def patch_l60_chest(content: bytes) -> bytes:
    """Sửa lời gọi Talk thiếu hai đối số ở nhánh rương thiếu chìa."""
    old = 'Talk("Không có 5 chiếc chìa khóa kia, bạn không thể mở được rương để lấy đá ")'.encode()
    new = 'Talk(1,"","Không có 5 chiếc chìa khóa kia, bạn không thể mở được rương để lấy đá ")'.encode()
    if old in content:
        if content.count(old) != 1:
            raise SyncError(f"{L60_CHEST}: trùng lời gọi Talk; không ghi")
        return content.replace(old, new)
    if new not in content:
        raise SyncError(f"{L60_CHEST}: không tìm thấy nhánh thiếu chìa; không ghi")
    return content


def patch_snow_leopard_bytes(content: bytes) -> bytes:
    """Sửa GetItemCount("Dạ Minh Châu") < 3 -> GetItemCount(111) < 3 (khớp 路人_朱缺.lua)."""
    bom = BOM if content.startswith(BOM) else b""
    body = content.removeprefix(bom)
    old_call = 'GetItemCount("Dạ Minh Châu")'.encode("utf-8")
    if old_call in body:
        body, count = re.subn(re.escape(old_call), b"GetItemCount(111)", body)
        if count != 1:
            raise SyncError(f"{SNOW_LEOPARD}: tìm thấy {count} chỗ GetItemCount chuỗi; không ghi")
    elif b"GetItemCount(111)" not in body:
        raise SyncError(f"{SNOW_LEOPARD}: không tìm thấy GetItemCount Dạ Minh Châu hay 111; không ghi")
    return bom + body


def apply_local_patches(server_root: Path, check: bool = False) -> list[str]:
    targets = [
        (RECRUITER, patch_recruiter_bytes),
        (SKILLS_TABLE, patch_skills_table_kl),
        (TONG_XIYAN, lambda b: patch_eventsys_to_old_main(TONG_XIYAN, b)),
        (XUANJIZI, patch_xuanjizi_bytes),
        (L60_CHEST, patch_l60_chest),
        (SNOW_LEOPARD, patch_snow_leopard_bytes),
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
    if (server_root / RECRUITER).is_file() and (server_root / SKILLS_TABLE).is_file():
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
