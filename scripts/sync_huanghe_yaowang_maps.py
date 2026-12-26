#!/usr/bin/env python3
"""Kiểm tra/đồng bộ 12 động luyện công ở Hoàng Hà và Dược Vương Cốc (#365).

Phạm vi map: 123, 124, 142, 143, 144, 146, 147, 148, 149, 150, 151, 152.
(Không mở Lưu Tiên động 125-130 thuộc #283.)

Cách dùng:
    python scripts/sync_huanghe_yaowang_maps.py --check
    python scripts/sync_huanghe_yaowang_maps.py <thư mục SHXT 2006> <thư mục server 6.0>

Chạy lại nhiều lần vẫn an toàn (idempotent): file đã có được giữ nguyên, WorldSet.ini
chỉ bổ sung map còn thiếu và tăng Count.
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import convert_data_utf8 as conv  # noqa: E402

BOM = b"\xef\xbb\xbf"
MAPS = [123, 124, 142, 143, 144, 146, 147, 148, 149, 150, 151, 152]
EXPECTED_LEVELS = {
    123: 75,
    124: 95,
    142: 75,
    143: 85,
    144: 95,
    146: 35,
    147: 55,
    148: 65,
    149: 75,
    150: 85,
    151: 85,
    152: 95,
}
MAP_PATHS = {
    123: "西北北区/黄河源头/老虎洞迷宫",
    124: "西北北区/黄河源头/轩辕洞迷宫",
    142: "西北北区/药王谷/药王洞二层",
    143: "西北北区/药王谷/药王洞三层",
    144: "西北北区/药王谷/药王洞四层",
    146: "西北北区/药王谷/雪豹洞二层",
    147: "西北北区/药王谷/雪豹洞三层",
    148: "西北北区/药王谷/雪豹洞四层",
    149: "西北北区/药王谷/雪豹洞五层",
    150: "西北北区/药王谷/雪豹洞六层",
    151: "西北北区/药王谷/雪豹洞七层",
    152: "西北北区/药王谷/雪豹洞八层",
}
SCRIPT_DIRS = [
    "script/西北北区/黄河源头",
    "script/西北北区/药王谷",
]
POST_SHXT_TOKENS = ("pgaming", "activitysys", "change_destiny", "jiefang_jieri", "150skilltask", "huoyuedu")


class SyncError(Exception):
    pass


def real_name(name: str) -> str:
    """Tên file GBK thô (Linux) hoặc UTF-8 -> tên Unicode."""
    raw = os.fsencode(name)
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        return raw.decode("gbk", errors="replace")


def find_ci(base: Path, rel: str) -> Path:
    cur = base
    for part in rel.replace("\\", "/").split("/"):
        if not part:
            continue
        if cur.is_dir():
            hit = next((p for p in cur.iterdir() if real_name(p.name).casefold() == part.casefold()), None)
            cur = hit if hit is not None else cur / part
        else:
            cur = cur / part
    return cur


def has_region_ci(map_dir: Path, suffix: str) -> bool:
    if not map_dir.is_dir():
        return False
    low = suffix.lower()
    return any(p.is_file() and real_name(p.name).lower().endswith(low) for p in map_dir.rglob("*"))


def export_maps(shxt: Path, jx60: Path, maps: list[int], out: Path) -> None:
    """Trích xuất địa hình từ client SHXT 2006 và vùng server từ maps.pak 6.0 qua pak-export."""
    env = os.environ | {
        "JX_OUT_ROOT": str(out),
        "JX_GAME_ROOT": str(shxt),
        "JX_SERVER_ROOT": str(jx60),
    }
    cmd = ["cargo", "run", "--release", "-p", "pak-export", "--", "map", *map(str, maps)]
    if subprocess.run(cmd, cwd=ROOT, env=env, check=False).returncode != 0:
        raise SyncError("pak-export không xuất được map từ package.ini / maps.pak")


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
    last = matches[-1]
    extra = b"".join(eol + f"World{count + i}={mid}".encode() for i, mid in enumerate(missing))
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


def check_maplist_levels(raw: bytes) -> None:
    kv = {}
    section = ""
    for line in raw.decode("utf-8-sig", errors="replace").splitlines():
        clean = line.strip()
        if clean.startswith("[") and clean.endswith("]"):
            section = clean[1:-1].strip().lower()
            continue
        if section == "list" and "=" in clean:
            k, v = clean.split("=", 1)
            kv[k.strip()] = v.strip()
    for mid, want in EXPECTED_LEVELS.items():
        flag = kv.get(f"{mid}_NpcAutoLevelFlag")
        lmin = kv.get(f"{mid}_NpcAutoLevelMin")
        lmax = kv.get(f"{mid}_NpcAutoLevelMax")
        if flag != "1" or lmin != str(want) or lmax != str(want):
            raise SyncError(f"Map {mid}: cấp quái không khớp ({flag}, {lmin}, {lmax}), kỳ vọng {want}")


def copy_scripts(dst_server: Path, src_server: Path) -> tuple[int, int]:
    copied = kept = 0
    for rel_dir in SCRIPT_DIRS:
        src_dir = find_ci(src_server, rel_dir)
        if not src_dir.is_dir():
            raise SyncError(f"Không tìm thấy thư mục script {rel_dir} trong {src_server}")
        for src in sorted(src_dir.rglob("*")):
            if not src.is_file():
                continue
            rel = "/".join(real_name(part) for part in src.relative_to(src_dir).parts)
            if not rel.lower().endswith(".lua"):
                continue
            dst = find_ci(dst_server, f"{rel_dir}/{rel}")
            if dst.is_file():
                kept += 1
                continue
            data, _ = conv.convert_bytes(src.read_bytes())
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_bytes(data if data.startswith(BOM) else BOM + data)
            copied += 1
    return copied, kept


def copy_map_files(src_root: Path, dst_root: Path, suffix: str) -> int:
    copied = 0
    low = suffix.lower()
    for rel in MAP_PATHS.values():
        s_wor = find_ci(src_root, f"maps/{rel}.wor")
        d_wor = find_ci(dst_root, f"maps/{rel}.wor")
        if s_wor.is_file() and not d_wor.is_file():
            d_wor.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(s_wor, d_wor)
            copied += 1
        s_dir = find_ci(src_root, f"maps/{rel}")
        d_dir = find_ci(dst_root, f"maps/{rel}")
        if s_dir.is_dir():
            for p in sorted(s_dir.rglob("*")):
                if p.is_file() and real_name(p.name).lower().endswith(low):
                    rel_parts = [real_name(part) for part in p.relative_to(s_dir).parts]
                    target = d_dir.joinpath(*rel_parts)
                    if not target.is_file():
                        target.parent.mkdir(parents=True, exist_ok=True)
                        shutil.copy2(p, target)
                        copied += 1
    return copied


def scan_post_shxt(dst_server: Path) -> list[str]:
    hits = []
    for rel_dir in SCRIPT_DIRS:
        d = find_ci(dst_server, rel_dir)
        if not d.is_dir():
            continue
        for f in sorted(d.rglob("*.lua")):
            txt = f.read_bytes().decode("utf-8-sig", errors="replace").lower()
            found = [tok for tok in POST_SHXT_TOKENS if tok in txt]
            if found:
                hits.append(f"{f.relative_to(dst_server).as_posix()}: {found}")
    return hits


def sync(data_root: Path, *, check_only: bool = False, shxt_dir: Path | None = None, server_dir: Path | None = None) -> dict:
    dst_server = data_root / "server"
    dst_client = data_root / "client"
    ws_path = find_ci(dst_server, "maps/worldset.ini")
    ml_path = find_ci(dst_server, "settings/maplist.ini")
    check_maplist_levels(ml_path.read_bytes())

    copied_map_c = copied_map_s = copied_lua = kept_lua = 0
    registered: list[int] = []
    if not check_only:
        if server_dir is not None:
            for rel_dir in SCRIPT_DIRS:
                if not find_ci(server_dir, rel_dir).is_dir():
                    raise SyncError(f"Không tìm thấy thư mục script {rel_dir} trong {server_dir}")
        use_pak = (
            shxt_dir is not None
            and server_dir is not None
            and find_ci(shxt_dir, "package.ini").is_file()
            and find_ci(server_dir, "package.ini").is_file()
        )
        if use_pak:
            export_maps(shxt_dir, server_dir, MAPS, data_root)
        else:
            if shxt_dir is not None:
                copied_map_c = copy_map_files(shxt_dir, dst_client, "_region_c.dat")
            if server_dir is not None:
                copied_map_s = copy_map_files(server_dir, dst_server, "_region_s.dat")
        if server_dir is not None:
            copied_lua, kept_lua = copy_scripts(dst_server, server_dir)

    missing_s = [m for m, rel in MAP_PATHS.items() if not has_region_ci(find_ci(dst_server, f"maps/{rel}"), "_region_s.dat")]
    missing_c = [m for m, rel in MAP_PATHS.items() if not has_region_ci(find_ci(dst_client, f"maps/{rel}"), "_region_c.dat")]

    # Chỉ bật map trong WorldSet.ini sau cùng khi đủ vùng cả server lẫn client.
    if not check_only and not missing_s and not missing_c:
        old_ws = ws_path.read_bytes()
        new_ws, registered = add_worlds(old_ws, MAPS)
        if new_ws != old_ws:
            ws_path.write_bytes(new_ws)

    _, entries = parse_worldset(ws_path.read_bytes())
    ws_set = {mid for _, mid in entries}
    missing_ws = [m for m in MAPS if m not in ws_set]
    post_shxt = scan_post_shxt(dst_server)
    return {
        "missing_ws": missing_ws,
        "missing_s": missing_s,
        "missing_c": missing_c,
        "post_shxt": post_shxt,
        "registered": registered,
        "copied_map_c": copied_map_c,
        "copied_map_s": copied_map_s,
        "copied_lua": copied_lua,
        "kept_lua": kept_lua,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("shxt", nargs="?", type=Path)
    parser.add_argument("server", nargs="?", type=Path)
    parser.add_argument("--data-root", type=Path, default=ROOT / "data")
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args(argv)
    try:
        res = sync(args.data_root, check_only=args.check, shxt_dir=args.shxt, server_dir=args.server)
    except SyncError as err:
        print(f"LỖI: {err}", file=sys.stderr)
        return 1
    print(
        f"Hoàng Hà & Dược Vương Cốc (12 map): đăng ký mới={res['registered']}, "
        f"chép Region_C/wor={res['copied_map_c']}, Region_S/wor={res['copied_map_s']}, "
        f"Lua mới={res['copied_lua']}, giữ nguyên={res['kept_lua']}, "
        f"thiếu WS={res['missing_ws']}, thiếu S={res['missing_s']}, thiếu C={res['missing_c']}, "
        f"post-SHXT={res['post_shxt']}"
    )
    if res["missing_ws"] or res["missing_s"] or res["missing_c"] or res["post_shxt"]:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
