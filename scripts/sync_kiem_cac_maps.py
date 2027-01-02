#!/usr/bin/env python3
"""Đồng bộ bốn map Kiếm Các (#364).

python3 scripts/sync_kiem_cac_maps.py <client SHXT> <server 6.0>
python3 scripts/sync_kiem_cac_maps.py --check

Nguồn server có package.ini được xuất qua pak-export. Nguồn đã giải nén
có thể dùng trực tiếp. File đích có sẵn được giữ nguyên.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
import convert_data_utf8 as conv
from sync_xishan_liangshui_maps import add_worlds, parse_worldset, SyncError

MAP_PATHS = {
    5: "西北南区/剑阁西北/经皇洞迷宫",
    6: "西北南区/剑阁西北/锁云洞迷宫",
    19: "西南北区/剑阁西南",
    43: "中原北区/剑阁中原",
}
SCRIPT_DIRS = [
    "script/西北南区/剑阁西北/经皇洞迷宫",
    "script/西北南区/剑阁西北/锁云洞迷宫",
    "script/西南北区/剑阁西南",
    "script/中原北区/剑阁中原",
]
INCOMING = [
    "script/西南北区/成都/成都/连接trap/成都to剑阁西南.lua",
    "script/中原北区/伏牛山/天心洞迷宫/trap/天心洞4to剑阁中原.lua",
]
REQUIRED = INCOMING + [
    "script/西南北区/剑阁西南/trap/剑阁西南to经皇洞.lua",
    "script/西南北区/剑阁西南/trap/剑阁西南to成都.lua",
    "script/中原北区/剑阁中原/trap/剑阁中原to锁云洞.lua",
    "script/中原北区/剑阁中原/trap/剑阁中原to天心洞4.lua",
    "script/西北南区/剑阁西北/经皇洞迷宫/经皇洞to剑阁西南.lua",
    "script/西北南区/剑阁西北/经皇洞迷宫/经皇洞to锁云洞.lua",
    "script/西北南区/剑阁西北/经皇洞迷宫/经皇洞1to金光洞1.lua",
    "script/西北南区/剑阁西北/经皇洞迷宫/经皇洞2to金光洞2.lua",
    "script/西北南区/剑阁西北/经皇洞迷宫/经皇洞3to金光洞3.lua",
    "script/西北南区/剑阁西北/锁云洞迷宫/锁云洞to剑阁中原.lua",
    "script/西北南区/剑阁西北/锁云洞迷宫/锁云洞to经皇洞.lua",
    "script/西北南区/剑阁西北/锁云洞迷宫/锁云洞1to锁云洞2.lua",
    "script/西北南区/剑阁西北/锁云洞迷宫/锁云洞2to锁云洞1.lua",
    "script/西北南区/剑阁西北/锁云洞迷宫/锁云洞to金光洞.lua",
]
BOM = b"\xef\xbb\xbf"


def find_ci(base: Path, rel: str) -> Path:
    current = base
    for part in rel.replace("\\", "/").split("/"):
        if not part:
            continue
        if current.is_dir():
            children = {p.name.casefold(): p for p in current.iterdir()}
            match = children.get(part.casefold())
            if match is not None:
                current = match
                continue
        current = current / part
    return current


def check_levels(path: Path) -> None:
    values = {}
    for line in path.read_text(encoding="utf-8-sig").splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            values[k.strip()] = v.strip()
    for mid, level in [(5, 45), (6, 45), (19, 25), (43, 25)]:
        for suffix, expected in [("Flag", 1), ("Min", level), ("Max", level)]:
            if values.get(f"{mid}_NpcAutoLevel{suffix}") != str(expected):
                raise SyncError(f"Map {mid}: cấp quái {suffix} không phải {expected}")


def copy_regions(src: Path, dst: Path, suffix: str, wor_src: Path | None = None) -> int:
    count = 0
    for rel in MAP_PATHS.values():
        src_dir = find_ci(src, f"maps/{rel}")
        wor = find_ci(wor_src or src, f"maps/{rel}.wor")
        files = [p for p in src_dir.rglob("*") if p.is_file() and p.name.lower().endswith(suffix.lower())] if src_dir.is_dir() else []
        if not wor.is_file() or not files:
            raise SyncError(f"Thiếu .wor hoặc {suffix}: {src}/maps/{rel}")
        pairs = [(wor, find_ci(dst, f"maps/{rel}.wor"))]
        if suffix.lower() == "_region_c.dat":
            image = find_ci(src, f"maps/{rel}24.jpg")
            if image.is_file():
                pairs.append((image, find_ci(dst, f"maps/{rel}24.jpg")))
        pairs.extend((p, find_ci(dst, f"maps/{rel}/{p.relative_to(src_dir).as_posix()}")) for p in files)
        for source, target in pairs:
            if not target.is_file():
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(source, target)
                count += 1
    return count


def copy_exported_assets(src: Path, dst: Path) -> int:
    """Giữ cả sprite và ảnh mà pak-export tìm được từ vùng địa hình."""
    count = 0
    for source in sorted(src.rglob("*")):
        if not source.is_file():
            continue
        target = find_ci(dst, source.relative_to(src).as_posix())
        if not target.is_file():
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(source, target)
            count += 1
    return count


def copy_scripts(src: Path, dst: Path) -> int:
    files = []
    for rel in SCRIPT_DIRS:
        directory = find_ci(src, rel)
        if directory.is_dir():
            files.extend((p, f"{rel}/{p.relative_to(directory).as_posix()}")
                         for p in sorted(directory.rglob("*.lua")))
    for rel in INCOMING:
        p = find_ci(src, rel)
        if not p.is_file():
            raise SyncError(f"Thiếu script nguồn {rel}")
        files.append((p, rel))
    count = 0
    for source, rel in files:
        target = find_ci(dst, rel)
        if target.is_file():
            continue
        data = source.read_bytes()
        if not data.startswith(BOM):
            data, _ = conv.convert_bytes(data)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        count += 1
    return count


def verify(data: Path) -> None:
    server, client = data / "server", data / "client"
    check_levels(find_ci(server, "settings/maplist.ini"))
    _, entries = parse_worldset(find_ci(server, "maps/worldset.ini").read_bytes())
    for mid, rel in MAP_PATHS.items():
        if mid not in {v for _, v in entries}:
            raise SyncError(f"Map {mid} chưa có trong WorldSet.ini")
        for side, root, suffix in [("client", client, "_Region_C.dat"), ("server", server, "_Region_S.dat")]:
            folder = find_ci(root, f"maps/{rel}")
            if not find_ci(root, f"maps/{rel}.wor").is_file() or not any(p.is_file() and p.name.lower().endswith(suffix.lower()) for p in folder.rglob("*")):
                raise SyncError(f"Map {mid}: thiếu .wor hoặc vùng {side}")
    for rel in REQUIRED:
        if not find_ci(server, rel).is_file():
            raise SyncError(f"Thiếu script {rel}")


def sync(data: Path, shxt: Path, server_src: Path) -> tuple[int, int, int]:
    server, client = data / "server", data / "client"
    ws = find_ci(server, "maps/worldset.ini")
    check_levels(find_ci(server, "settings/maplist.ini"))
    updated, _ = add_worlds(ws.read_bytes(), list(MAP_PATHS))
    for rel in REQUIRED:
        if not find_ci(server_src, rel).is_file():
            raise SyncError(f"Thiếu script nguồn {rel}")
    # pak-export đọc package.ini và xuất vào thư mục tạm, giữ nguyên dữ liệu hiện có.
    with tempfile.TemporaryDirectory() as tmp:
        source = server_src
        terrain = shxt
        if (server_src / "package.ini").is_file():
            stage = Path(tmp)
            (stage / "server/settings").mkdir(parents=True)
            shutil.copy2(find_ci(server, "settings/maplist.ini"), stage / "server/settings/maplist.ini")
            env = os.environ | {"JX_OUT_ROOT": str(stage), "JX_GAME_ROOT": str(shxt),
                                "JX_SERVER_ROOT": str(server_src)}
            subprocess.run(["cargo", "run", "--release", "-p", "pak-export", "--", "map",
                            *map(str, MAP_PATHS)], cwd=ROOT, env=env, check=True)
            terrain, source = stage / "client", stage / "server"
        # Script khu vực lấy từ cây server đã giải nén.
        c = copy_regions(terrain, client, "_Region_C.dat")
        if terrain != shxt:
            c += copy_exported_assets(terrain, client)
        s = copy_regions(source, server, "_Region_S.dat", wor_src=terrain)
        lua = copy_scripts(server_src, server)
    if ws.read_bytes() != updated:
        ws.write_bytes(updated)
    verify(data)
    return c, s, lua


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("shxt", type=Path, nargs="?")
    p.add_argument("server", type=Path, nargs="?")
    p.add_argument("--data-root", type=Path, default=ROOT / "data")
    p.add_argument("--check", action="store_true")
    args = p.parse_args()
    try:
        if args.check:
            verify(args.data_root)
        elif args.shxt and args.server:
            print("Số file mới (client, server, Lua):", sync(args.data_root, args.shxt, args.server))
        else:
            p.error("cần hai thư mục nguồn hoặc --check")
    except (SyncError, OSError, subprocess.CalledProcessError) as err:
        print(f"LỖI: {err}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
