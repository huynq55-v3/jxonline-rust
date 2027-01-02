#!/usr/bin/env python3
"""Kiểm tra và đồng bộ dữ liệu Tẩy Tủy đảo (map 242-318), NPC/trap và script SHXT (#843).

Cách dùng:
    python scripts/sync_tay_tuy_dao.py --check
    python scripts/sync_tay_tuy_dao.py
    python scripts/sync_tay_tuy_dao.py --shxt-dir <SHXT 2006 client> --server-dir <server 6.0>

Nguồn dữ liệu (thông báo bắt buộc theo quy định dự án):
    - Địa hình client (*_Region_C.dat, .wor): lấy từ client SHXT 2006
      (617 file mong_canh, 92 file mong_canh_son_dong).
    - Dữ liệu vùng server (*_Region_S.dat): KHÔNG có trong client SHXT 2006,
      lấy từ thư mục server 6.0 (517 file mong_canh, 76 file mong_canh_son_dong).
    - Script Lua server (script/missions/clearskill/*, NPC và 12 trap):
      KHÔNG có trong client SHXT 2006, lấy từ server 6.0 và vá cục bộ SHXT.

Chạy lại nhiều lần vẫn an toàn (idempotent). Hỗ trợ cả cây dữ liệu đã đổi tên
sang tiếng Việt không dấu (ten_file.tsv) lẫn cây tên gốc sau `--hoan-tac`.
"""

from __future__ import annotations

import argparse
from pathlib import Path
import re
import shutil
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import convert_data_utf8 as conv  # noqa: E402

BOM = b"\xef\xbb\xbf"
TEN_FILE_TSV = ROOT / "crates/jx-data/src/ten_file.tsv"

ISLAND_MAPS = list(range(242, 249))
CAVE_MAPS = list(range(249, 319))
ALL_MAPS = ISLAND_MAPS + CAVE_MAPS  # 77 map: 242..=318

MAP_GROUPS = {
    "island": {
        "maps": ISLAND_MAPS,
        "new_rel": "dac_thu_dung_dia/mong_canh",
        "orig_rel": "特殊用地/梦境",
        "maplist_val": r"特殊用地\梦境",
        "expected_server_regions": 517,
        "expected_client_regions": 617,
    },
    "cave": {
        "maps": CAVE_MAPS,
        "new_rel": "dac_thu_dung_dia/mong_canh_son_dong",
        "orig_rel": "特殊用地/梦境山洞",
        "maplist_val": r"特殊用地\梦境山洞",
        "expected_server_regions": 76,
        "expected_client_regions": 92,
    },
}

CLEARSKILL_SCRIPTS = [
    "script/missions/clearskill/head.lua",
    "script/missions/clearskill/clearhole.lua",
    "script/missions/clearskill/testhole.lua",
    "script/missions/clearskill/mission.lua",
    "script/missions/clearskill/timer.lua",
    "script/missions/clearskill/camperman.lua",
    "script/missions/clearskill/playerdeath.lua",
]

NPC_SCRIPTS = [
    (
        "script/global/dac_thu_dung_dia/mong_canh/npc/lo_nhan_ban_tang.lua",
        "script/global/特殊用地/梦境/npc/路人_叛僧.lua",
    ),
    (
        "script/global/dac_thu_dung_dia/mong_canh/npc/lo_nhan_duoc_phien.lua",
        "script/global/特殊用地/梦境/npc/路人_药贩.lua",
    ),
]

TRAP_SCRIPTS = (
    [
        (
            f"script/global/dac_thu_dung_dia/mong_canh/trap/chien_dau_thiet_hoan_diem_{i}.lua",
            f"script/global/特殊用地/梦境/trap/战斗切换点{i}.lua",
        )
        for i in range(1, 5)
    ]
    + [
        (
            f"script/global/dac_thu_dung_dia/mong_canh/trap/mong_canh_to_mong_canh_son_dong_{i}.lua",
            f"script/global/特殊用地/梦境/trap/梦境to梦境山洞{i}.lua",
        )
        for i in range(1, 5)
    ]
    + [
        (
            f"script/global/dac_thu_dung_dia/mong_canh_son_dong/trap/mong_canh_son_dong_to_mong_canh_{i}.lua",
            f"script/global/特殊用地/梦境山洞/trap/梦境山洞to梦境{i}.lua",
        )
        for i in range(1, 5)
    ]
)

REQUIRED_TEN_FILE_ENTRIES = [
    ("特殊用地", "dac_thu_dung_dia"),
    ("梦境", "mong_canh"),
    ("梦境.wor", "mong_canh.wor"),
    ("梦境山洞", "mong_canh_son_dong"),
    ("梦境山洞.wor", "mong_canh_son_dong.wor"),
    ("路人_叛僧.lua", "lo_nhan_ban_tang.lua"),
    ("路人_药贩.lua", "lo_nhan_duoc_phien.lua"),
    ("战斗切换点1.lua", "chien_dau_thiet_hoan_diem_1.lua"),
    ("战斗切换点2.lua", "chien_dau_thiet_hoan_diem_2.lua"),
    ("战斗切换点3.lua", "chien_dau_thiet_hoan_diem_3.lua"),
    ("战斗切换点4.lua", "chien_dau_thiet_hoan_diem_4.lua"),
    ("梦境to梦境山洞1.lua", "mong_canh_to_mong_canh_son_dong_1.lua"),
    ("梦境to梦境山洞2.lua", "mong_canh_to_mong_canh_son_dong_2.lua"),
    ("梦境to梦境山洞3.lua", "mong_canh_to_mong_canh_son_dong_3.lua"),
    ("梦境to梦境山洞4.lua", "mong_canh_to_mong_canh_son_dong_4.lua"),
    ("梦境山洞to梦境1.lua", "mong_canh_son_dong_to_mong_canh_1.lua"),
    ("梦境山洞to梦境2.lua", "mong_canh_son_dong_to_mong_canh_2.lua"),
    ("梦境山洞to梦境3.lua", "mong_canh_son_dong_to_mong_canh_3.lua"),
    ("梦境山洞to梦境4.lua", "mong_canh_son_dong_to_mong_canh_4.lua"),
]

POST_SHXT_CLEARHOLE_TOKENS = (
    "CSP_JEnterClearMap_Skill2",
    "CSP_JEnterClearMap_Prop2",
    "CSP_JEnterClearMap_All2",
    "CSP_NEEDJEWEL_SKILL2",
    "CSP_NEEDJEWEL_PROP2",
    "2390",
    "2391",
    "Bạch Ngọc",
    "Tử Ngọc",
)


class SyncError(Exception):
    pass


def find_ci(base: Path, rel: str) -> Path:
    cur = base
    for part in rel.replace("\\", "/").split("/"):
        if not part:
            continue
        if cur.is_dir():
            hit = next((p for p in cur.iterdir() if p.name.casefold() == part.casefold()), None)
            cur = hit if hit is not None else cur / part
        else:
            cur = cur / part
    return cur


def resolve_dual_path(base: Path, new_rel: str, orig_rel: str) -> Path:
    """Ưu tiên tìm đường dẫn đã đổi tên (Vietnamese snake_case), fallback tên gốc."""
    p_new = find_ci(base, new_rel)
    if p_new.exists():
        return p_new
    p_orig = find_ci(base, orig_rel)
    if p_orig.exists():
        return p_orig
    # Nếu gốc đã có thư mục tiếng Việt thì trả về đường dẫn tiếng Việt để tạo mới nhất quán.
    if find_ci(base, "maps/dac_thu_dung_dia").is_dir() or find_ci(base, "script/global/dac_thu_dung_dia").is_dir():
        return p_new
    return p_orig


def list_region_files(base: Path, suffix: str) -> dict[str, Path]:
    if not base.is_dir():
        return {}
    out: dict[str, Path] = {}
    low = suffix.lower()
    for p in base.rglob("*"):
        if p.is_file() and p.name.lower().endswith(low):
            out[p.relative_to(base).as_posix().lower()] = p
    return out


def parse_worldset(raw: bytes) -> tuple[int, list[tuple[int, int]]]:
    section = ""
    count = -1
    entries: list[tuple[int, int]] = []
    for line in raw.splitlines():
        clean = line.removeprefix(BOM).split(b";", 1)[0].split(b"#", 1)[0].strip()
        if clean.startswith(b"[") and clean.endswith(b"]"):
            section = clean[1:-1].strip().lower().decode("ascii", errors="ignore")
            continue
        if b"=" not in clean:
            continue
        k, v = (p.strip() for p in clean.split(b"=", 1))
        if section == "init" and k.lower() == b"count":
            count = int(v)
        elif section == "world" and k.lower().startswith(b"world"):
            entries.append((int(k[5:]), int(v)))
    if count < 0 or sorted(k for k, _ in entries) != list(range(count)):
        raise SyncError(f"WorldSet.ini: Count={count} không khớp {len(entries)} mục")
    return count, entries


def add_worlds(raw: bytes, map_ids: list[int]) -> tuple[bytes, list[int]]:
    count, entries = parse_worldset(raw)
    existing = {mid for _, mid in entries}
    missing = [mid for mid in map_ids if mid not in existing]
    if not missing:
        return raw, []
    eol = b"\r\n" if b"\r\n" in raw else b"\n"
    matches = list(re.finditer(rb"(?mi)^World\d+\s*=[^\r\n]*", raw))
    if not matches:
        raise SyncError("WorldSet.ini không có dòng World nào")
    last = matches[-1]
    extra = b"".join(eol + f"World{count + i:02d}={mid}".encode() for i, mid in enumerate(missing))
    updated = raw[: last.end()] + extra + raw[last.end() :]
    updated, n = re.subn(
        rb"(?mi)^(Count\s*=\s*)\d+",
        lambda m: m.group(1) + str(count + len(missing)).encode(),
        updated,
        count=1,
    )
    if n != 1:
        raise SyncError("WorldSet.ini không có dòng Count")
    return updated, missing


def check_maplist(raw: bytes) -> list[str]:
    errors: list[str] = []
    kv: dict[str, str] = {}
    section = ""
    for line in raw.decode("utf-8-sig", errors="replace").splitlines():
        clean = line.strip()
        if clean.startswith("[") and clean.endswith("]"):
            section = clean[1:-1].strip().lower()
            continue
        if section == "list" and "=" in clean:
            k, v = clean.split("=", 1)
            kv[k.strip()] = v.strip()
    for grp in MAP_GROUPS.values():
        expected_val = grp["maplist_val"]
        for mid in grp["maps"]:
            got = kv.get(str(mid), "").replace("/", "\\")
            if got != expected_val:
                errors.append(f"MapList.ini: map {mid} kỳ vọng {expected_val!r}, nhận {got!r}")
            name = kv.get(f"{mid}_name", "").strip()
            if not name:
                errors.append(f"MapList.ini: thiếu {mid}_name")
    return errors


def check_revivepos(raw: bytes) -> list[str]:
    errors: list[str] = []
    sections: dict[str, dict[str, str]] = {}
    cur = ""
    for line in raw.decode("utf-8-sig", errors="replace").splitlines():
        clean = line.strip()
        if not clean or clean.startswith(";") or clean.startswith("#"):
            continue
        if clean.startswith("[") and clean.endswith("]"):
            cur = clean[1:-1].strip()
            sections.setdefault(cur, {})
            continue
        if "=" in clean and cur:
            k, v = clean.split("=", 1)
            sections[cur][k.strip()] = v.strip()
    for mid in ISLAND_MAPS:
        sec = sections.get(str(mid))
        if not sec:
            errors.append(f"RevivePos.ini: thiếu mục [{mid}]")
            continue
        pt = re.sub(r"\s+", "", sec.get("1", ""))
        if pt != "51680,102400":
            errors.append(f"RevivePos.ini: [{mid}] mục 1 kỳ vọng '51680, 102400', nhận {sec.get('1')!r}")
    return errors


def check_tab_entry(raw: bytes, target_id: str, expected_script: str, label: str) -> list[str]:
    want = expected_script.replace("/", "\\").lower()
    for line in raw.decode("utf-8-sig", errors="replace").splitlines():
        parts = [p.strip() for p in line.split("\t")]
        if len(parts) >= 2 and parts[0] == target_id:
            got = parts[1].replace("/", "\\").lower()
            if got == want:
                return []
            return [f"{label}: ID {target_id} kỳ vọng {expected_script!r}, nhận {parts[1]!r}"]
    return [f"{label}: không tìm thấy ID {target_id} ({expected_script})"]


def check_ten_file_tsv(tsv_path: Path = TEN_FILE_TSV) -> list[str]:
    if not tsv_path.is_file():
        return [f"Thiếu bảng tên file: {tsv_path}"]
    mapping: dict[str, str] = {}
    for line in tsv_path.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#") or "\t" not in line:
            continue
        old, new = line.split("\t", 1)
        mapping[old] = new
    errors: list[str] = []
    for orig, new in REQUIRED_TEN_FILE_ENTRIES:
        if mapping.get(orig.lower()) != new:
            errors.append(f"ten_file.tsv: thiếu hoặc lệch ánh xạ {orig!r} -> {new!r}")
    return errors


def patch_lo_nhan_ban_tang_bytes(raw: bytes) -> bytes:
    """Vá lỗi gõ sai hoa/thường `OnCanCel` -> `OnCancel` trong lo_nhan_ban_tang.lua."""
    bom = BOM if raw.startswith(BOM) else b""
    body = raw.removeprefix(bom)
    patched = body.replace(b"/OnCanCel", b"/OnCancel")
    return bom + patched


def patch_clearhole_bytes(raw: bytes) -> bytes:
    """Loại bỏ nhánh hậu SHXT Bạch Ngọc (2390) / Tử Ngọc (2391) khỏi clearhole.lua."""
    bom = BOM if raw.startswith(BOM) else b""
    text = raw.removeprefix(bom).decode("utf-8")
    crlf = "\r\n" in text
    norm = text.replace("\r\n", "\n")

    # Gỡ các dòng comment nhắc Bạch Ngọc / Tử Ngọc trong strNoFree.
    lines = norm.split("\n")
    filtered: list[str] = []
    for ln in lines:
        stripped = ln.strip()
        if stripped.startswith("--") and any(
            tok in ln
            for tok in (
                "CSP_JEnterClearMap_Skill2",
                "CSP_JEnterClearMap_Prop2",
                "CSP_JEnterClearMap_All2",
                "Bạch Ngọc",
                "Tử Ngọc",
            )
        ):
            continue
        filtered.append(ln)
    norm = "\n".join(filtered)

    # Gỡ 3 hàm hậu SHXT `CSP_JEnterClearMap_Skill2`, `CSP_JEnterClearMap_Prop2`, `CSP_JEnterClearMap_All2`
    # cùng chú thích đi kèm ngay phía trước (nếu có).
    norm = re.sub(
        r"(?ms)(?:\n--[^\n]*(?:潜能点|技能点&潜能点)[^\n]*\n--[^\n]*JewelEnter[^\n]*)*"
        r"\n*function\s+CSP_JEnterClearMap_(?:Skill2|Prop2|All2)\s*\(\).*?^end;?[ \t]*\n*",
        "\n",
        norm,
    )
    norm = norm.rstrip("\n") + "\n"

    for tok in POST_SHXT_CLEARHOLE_TOKENS:
        if tok in norm:
            raise SyncError(f"clearhole.lua: vẫn còn dấu vết hậu SHXT {tok!r} sau khi vá")

    encoded = (norm.replace("\n", "\r\n") if crlf else norm).encode("utf-8")
    return bom + encoded


def patch_head_bytes(raw: bytes) -> bytes:
    """Loại bỏ hằng số Bạch Ngọc / Tử Ngọc hậu SHXT khỏi head.lua."""
    bom = BOM if raw.startswith(BOM) else b""
    text = raw.removeprefix(bom).decode("utf-8")
    crlf = "\r\n" in text
    lines = text.replace("\r\n", "\n").split("\n")
    kept = [
        ln
        for ln in lines
        if "CSP_NEEDJEWEL_SKILL2" not in ln and "CSP_NEEDJEWEL_PROP2" not in ln
    ]
    out = "\n".join(kept)
    encoded = (out.replace("\n", "\r\n") if crlf else out).encode("utf-8")
    return bom + encoded


def copy_map_group(src_root: Path, dst_root: Path, grp: dict, suffix: str) -> int:
    copied = 0
    s_wor = resolve_dual_path(src_root, f"maps/{grp['new_rel']}.wor", f"maps/{grp['orig_rel']}.wor")
    d_wor = resolve_dual_path(dst_root, f"maps/{grp['new_rel']}.wor", f"maps/{grp['orig_rel']}.wor")
    if s_wor.is_file() and not d_wor.is_file():
        d_wor.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(s_wor, d_wor)
        copied += 1
    s_dir = resolve_dual_path(src_root, f"maps/{grp['new_rel']}", f"maps/{grp['orig_rel']}")
    d_dir = resolve_dual_path(dst_root, f"maps/{grp['new_rel']}", f"maps/{grp['orig_rel']}")
    src_files = list_region_files(s_dir, suffix)
    dst_files = list_region_files(d_dir, suffix)
    for key, p in sorted(src_files.items()):
        if key in dst_files:
            continue
        target = d_dir / p.relative_to(s_dir)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(p, target)
        copied += 1
    return copied


def copy_missing_lua(src_server: Path, dst_server: Path) -> int:
    copied = 0
    pairs: list[tuple[str, str]] = [(p, p) for p in CLEARSKILL_SCRIPTS] + NPC_SCRIPTS + TRAP_SCRIPTS
    for new_rel, orig_rel in pairs:
        dst = resolve_dual_path(dst_server, new_rel, orig_rel)
        if dst.is_file():
            continue
        src = resolve_dual_path(src_server, new_rel, orig_rel)
        if not src.is_file():
            continue
        data, _ = conv.convert_bytes(src.read_bytes())
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_bytes(data if data.startswith(BOM) else BOM + data)
        copied += 1
    return copied


def sync(
    data_root: Path,
    *,
    check_only: bool = False,
    shxt_dir: Path | None = None,
    server_dir: Path | None = None,
    tsv_path: Path = TEN_FILE_TSV,
) -> dict:
    dst_server = data_root / "server"
    dst_client = data_root / "client"
    ws_path = find_ci(dst_server, "maps/worldset.ini")
    ml_path = find_ci(dst_server, "settings/maplist.ini")
    rv_path = find_ci(dst_server, "settings/revivepos.ini")
    ms_path = find_ci(dst_server, "settings/task/missions.txt")
    tt_path = find_ci(dst_server, "settings/timertask.txt")

    copied_map_c = copied_map_s = copied_lua = 0
    registered: list[int] = []
    patched_files: list[str] = []
    errors: list[str] = []

    if not check_only:
        if shxt_dir is not None:
            for grp in MAP_GROUPS.values():
                copied_map_c += copy_map_group(shxt_dir, dst_client, grp, "_region_c.dat")
        if server_dir is not None:
            for grp in MAP_GROUPS.values():
                copied_map_s += copy_map_group(server_dir, dst_server, grp, "_region_s.dat")
            copied_lua = copy_missing_lua(server_dir, dst_server)
        if ws_path.is_file():
            old_ws = ws_path.read_bytes()
            new_ws, registered = add_worlds(old_ws, ALL_MAPS)
            if new_ws != old_ws:
                ws_path.write_bytes(new_ws)

    # Kiểm tra / vá cục bộ script SHXT.
    npc_path = resolve_dual_path(dst_server, NPC_SCRIPTS[0][0], NPC_SCRIPTS[0][1])
    clearhole_path = find_ci(dst_server, "script/missions/clearskill/clearhole.lua")
    head_path = find_ci(dst_server, "script/missions/clearskill/head.lua")

    patch_jobs = [
        ("lo_nhan_ban_tang.lua", npc_path, patch_lo_nhan_ban_tang_bytes),
        ("clearhole.lua", clearhole_path, patch_clearhole_bytes),
        ("head.lua", head_path, patch_head_bytes),
    ]
    for label, path, fn in patch_jobs:
        if not path.is_file():
            errors.append(f"Thiếu script bắt buộc: {label} ({path})")
            continue
        old = path.read_bytes()
        new = fn(old)
        if new != old:
            patched_files.append(label)
            if check_only:
                errors.append(f"{label}: chưa áp dụng bản vá SHXT (chạy sync_tay_tuy_dao.py không có --check)")
            else:
                path.write_bytes(new)

    # Kiểm tra cấu hình.
    if ws_path.is_file():
        _, ws_entries = parse_worldset(ws_path.read_bytes())
        ws_set = {mid for _, mid in ws_entries}
        missing_ws = [m for m in ALL_MAPS if m not in ws_set]
        if missing_ws:
            errors.append(f"WorldSet.ini thiếu {len(missing_ws)} map: {missing_ws[:10]}")
    else:
        errors.append(f"Thiếu {ws_path}")

    if ml_path.is_file():
        errors.extend(check_maplist(ml_path.read_bytes()))
    else:
        errors.append(f"Thiếu {ml_path}")

    if rv_path.is_file():
        errors.extend(check_revivepos(rv_path.read_bytes()))
    else:
        errors.append(f"Thiếu {rv_path}")

    if ms_path.is_file():
        errors.extend(check_tab_entry(ms_path.read_bytes(), "10", r"\script\missions\clearskill\mission.lua", "missions.txt"))
    else:
        errors.append(f"Thiếu {ms_path}")

    if tt_path.is_file():
        errors.extend(check_tab_entry(tt_path.read_bytes(), "20", r"\script\missions\clearskill\timer.lua", "timertask.txt"))
    else:
        errors.append(f"Thiếu {tt_path}")

    # Kiểm tra file vùng server (nguồn server 6.0) & địa hình client (nguồn SHXT 2006).
    region_counts: dict[str, dict[str, int]] = {}
    for key, grp in MAP_GROUPS.items():
        s_dir = resolve_dual_path(dst_server, f"maps/{grp['new_rel']}", f"maps/{grp['orig_rel']}")
        c_dir = resolve_dual_path(dst_client, f"maps/{grp['new_rel']}", f"maps/{grp['orig_rel']}")
        s_wor = resolve_dual_path(dst_server, f"maps/{grp['new_rel']}.wor", f"maps/{grp['orig_rel']}.wor")
        c_wor = resolve_dual_path(dst_client, f"maps/{grp['new_rel']}.wor", f"maps/{grp['orig_rel']}.wor")
        s_cnt = len(list_region_files(s_dir, "_region_s.dat"))
        c_cnt = len(list_region_files(c_dir, "_region_c.dat"))
        region_counts[key] = {"server": s_cnt, "client": c_cnt}
        if not s_wor.is_file():
            errors.append(f"Thiếu server .wor: {grp['new_rel']}.wor")
        if not c_wor.is_file():
            errors.append(f"Thiếu client .wor: {grp['new_rel']}.wor")
        if s_cnt == 0:
            errors.append(f"Thiếu file vùng server (*_Region_S.dat) cho {grp['new_rel']}")
        if c_cnt == 0:
            errors.append(f"Thiếu địa hình client (*_Region_C.dat) cho {grp['new_rel']}")

    # Kiểm tra đủ 7 script clearskill, 2 NPC và 12 trap.
    for rel in CLEARSKILL_SCRIPTS:
        if not find_ci(dst_server, rel).is_file():
            errors.append(f"Thiếu script clearskill: {rel}")
    for new_rel, orig_rel in NPC_SCRIPTS:
        if not resolve_dual_path(dst_server, new_rel, orig_rel).is_file():
            errors.append(f"Thiếu script NPC: {new_rel}")
    for new_rel, orig_rel in TRAP_SCRIPTS:
        if not resolve_dual_path(dst_server, new_rel, orig_rel).is_file():
            errors.append(f"Thiếu script trap: {new_rel}")

    return {
        "registered": registered,
        "copied_map_c": copied_map_c,
        "copied_map_s": copied_map_s,
        "copied_lua": copied_lua,
        "patched_files": patched_files,
        "region_counts": region_counts,
        "errors": errors,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--data-root", type=Path, default=ROOT / "data")
    parser.add_argument("--shxt-dir", type=Path, help="Thư mục client SHXT 2006 đã giải nén (địa hình Region_C/.wor)")
    parser.add_argument("--server-dir", type=Path, help="Thư mục server 6.0 (dữ liệu vùng Region_S và script Lua)")
    parser.add_argument("--check", action="store_true", help="Chỉ kiểm tra, không ghi thay đổi")
    args = parser.parse_args(argv)

    try:
        res = sync(
            args.data_root,
            check_only=args.check,
            shxt_dir=args.shxt_dir,
            server_dir=args.server_dir,
        )
    except SyncError as err:
        print(f"LỖI: {err}", file=sys.stderr)
        return 1

    isl = res["region_counts"]["island"]
    cave = res["region_counts"]["cave"]
    print(
        f"Tẩy Tủy đảo (242-248: 7 đảo, 249-318: 70 sơn động): "
        f"đăng ký WorldSet mới={len(res['registered'])}, "
        f"chép Region_C/wor={res['copied_map_c']}, Region_S/wor={res['copied_map_s']}, "
        f"Lua mới={res['copied_lua']}, vá SHXT={res['patched_files']}"
    )
    print(
        f"Nguồn địa hình (client SHXT 2006): "
        f"mong_canh={isl['client']} file Region_C, mong_canh_son_dong={cave['client']} file Region_C."
    )
    print(
        f"[LƯU Ý NGUỒN SERVER 6.0] Client SHXT 2006 không có dữ liệu vùng server (*_Region_S.dat) "
        f"và script máy chủ: mong_canh={isl['server']} file Region_S, "
        f"mong_canh_son_dong={cave['server']} file Region_S "
        f"(tổng {isl['server'] + cave['server']} file vùng + 21 file script clearskill/NPC/trap) "
        f"được lấy từ server 6.0."
    )
    if res["errors"]:
        for err in res["errors"]:
            print(f"LỖI: {err}", file=sys.stderr)
        return 1
    print("OK: Dữ liệu Tẩy Tủy đảo (242-318), NPC, 12 trap và bản vá SHXT đã đầy đủ.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
