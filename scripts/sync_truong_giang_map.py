#!/usr/bin/env python3
"""Đồng bộ map 9, 12, 23 (#112). Không mở map 10.

Dùng --check để kiểm tra data hiện có. Với gói gốc, truyền --client và
--server là thư mục SHXT 2006 và server 6.0 chứa package.ini / maps.pak.
Có thể dùng các thư mục đã giải nén với --extracted.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from sync_tong_kim_maps import SyncError, add_worlds, parse_maplist, parse_worldset, find_case_insensitive

ROOT = Path(__file__).resolve().parents[1]
MAPS = {
    9: "西南北区/长江源头/长江源头",
    12: "西南北区/成都/成都信相寺后院地道迷宫",
    23: "西南北区/青城山/神仙洞迷宫",
}
MAPS_NEW = {
    9: "西南北区/长江源头/长江源头",
    12: "西南北区/成都/成都信相寺后院地道迷宫",
    23: "西南北区/青城山/神仙洞迷宫",
}
TRAPS = (
    "西南北区/长江源头/长江源头/trap/长江源头to成都.lua",
    "西南北区/长江源头/长江源头/trap/长江源头to峨嵋派.lua",
    "西南北区/长江源头/长江源头/trap/长江源头to雁石洞.lua",
    "西南北区/成都/成都/连接trap/成都to长江源头.lua",
    "西南北区/峨嵋派/峨嵋派/trap/峨嵋派to长江源头.lua",
    "西南北区/成都/成都/连接trap/成都to信相寺后院地道迷宫.lua",
    "西南北区/成都/信相寺后院地道/trap/信相寺后院地道to成都.lua",
    *(
        f"西南北区/青城山/{folder}/trap/{name}.lua"
        for n in (6, 8, 9)
        for folder, name in (
            ("青城山", f"青城山to神仙洞接口{n}"),
            ("神仙洞迷宫", f"神仙洞接口{n}to青城山"),
        )
    ),
)
TRAPS_NEW = {
    "西南北区/长江源头/长江源头/trap/长江源头to成都.lua": "西南北区/长江源头/长江源头/trap/长江源头to成都.lua",
    "西南北区/长江源头/长江源头/trap/长江源头to峨嵋派.lua": "西南北区/长江源头/长江源头/trap/长江源头to峨嵋派.lua",
    "西南北区/长江源头/长江源头/trap/长江源头to雁石洞.lua": "西南北区/长江源头/长江源头/trap/长江源头to雁石洞.lua",
    "西南北区/成都/成都/连接trap/成都to长江源头.lua": "西南北区/成都/成都/连接trap/成都to长江源头.lua",
    "西南北区/峨嵋派/峨嵋派/trap/峨嵋派to长江源头.lua": "西南北区/峨嵋派/峨嵋派/trap/峨嵋派to长江源头.lua",
    "西南北区/成都/成都/连接trap/成都to信相寺后院地道迷宫.lua": "西南北区/成都/成都/连接trap/成都to信相寺后院地道迷宫.lua",
    "西南北区/成都/信相寺后院地道/trap/信相寺后院地道to成都.lua": "西南北区/成都/信相寺后院地道/trap/信相寺后院地道to成都.lua",
    **{
        f"西南北区/青城山/{folder}/trap/{name}.lua": f"西南北区/青城山/{folder_new}/trap/{name_new}.lua"
        for n in (6, 8, 9)
        for folder, name, folder_new, name_new in (
            ("青城山", f"青城山to神仙洞接口{n}", "thanh_thanh_son", f"thanh_thanh_son_to_than_tien_dong_tiep_khau_{n}"),
            ("神仙洞迷宫", f"神仙洞接口{n}to青城山", "than_tien_dong_me_cung", f"than_tien_dong_tiep_khau_{n}_to_thanh_thanh_son"),
        )
    },
}


def locate(root: Path, rel: str) -> Path:
    return find_case_insensitive(root, rel)


def regions(root: Path, rel: str, side: str) -> dict[str, Path]:
    directory = locate(root, f"maps/{rel}")
    suffix = f"_region_{side}.dat"
    return {
        p.relative_to(directory).as_posix().lower(): p
        for p in directory.rglob("*")
        if p.is_file() and p.name.lower().endswith(suffix)
    } if directory.is_dir() else {}


def copy_new(src: Path, dst: Path) -> None:
    if not dst.is_file():
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src, dst)


def sync(data: Path, client: Path | None = None, server: Path | None = None,
         *, check: bool = False, extracted: bool = False) -> dict:
    srv = data / "server"
    cli = data / "client"
    ws = locate(srv, "maps/worldset.ini")
    ml = locate(srv, "settings/maplist.ini")
    paths = parse_maplist(ml.read_bytes())
    for mid, rel in MAPS.items():
        if mid not in paths or paths[mid][0] != rel:
            raise SyncError(f"MapList: đường dẫn map {mid} không khớp")
    raw = ws.read_bytes()
    parse_worldset(raw)

    if not check and (client or server):
        if not client or not server:
            raise SyncError("Cần cả nguồn client và server")
        if not extracted:
            # Export vào thư mục tạm để không ghi đè dữ liệu đang dùng.
            with tempfile.TemporaryDirectory(prefix="jx112-") as tmp:
                stage = Path(tmp)
                dest = stage / "server/settings/maplist.ini"
                dest.parent.mkdir(parents=True)
                shutil.copy2(ml, dest)
                env = os.environ | {
                    "JX_OUT_ROOT": str(stage), "JX_GAME_ROOT": str(client.resolve()),
                    "JX_SERVER_ROOT": str(server.resolve()),
                }
                subprocess.run(["cargo", "run", "--release", "-p", "pak-export", "--",
                                "map", *map(str, MAPS)], cwd=ROOT, env=env, check=True)
                # Ưu tiên Lua đã giải nén từ SHXT, sau đó tới gói server.
                extract_traps(stage, client, server)
                result = install(data, ws, raw, stage / "client", stage / "server", stage, stage)
                # Địa hình tham chiếu sprite đã được pak-export lấy ra.
                for src in (stage / "client").rglob("*"):
                    if src.is_file() and "maps" not in src.relative_to(stage / "client").parts:
                        copy_new(src, data / "client" / src.relative_to(stage / "client"))
                return result
        return install(data, ws, raw, client, server, client, server)

    return inspect(data)


def extract_traps(stage: Path, client: Path, server: Path) -> None:
    subprocess.run(["cargo", "build", "-p", "pak-unpack"], cwd=ROOT, check=True)
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    unpack = target / "debug" / ("pak-unpack.exe" if os.name == "nt" else "pak-unpack")
    for rel in TRAPS:
        dst = stage / "script" / rel
        for root in (client, server):
            loose = locate(root, f"script/{rel}")
            if loose.is_file():
                copy_new(loose, dst)
                break
            result = subprocess.run(
                [str(unpack), "--root", str(root.resolve()), "--out", str(dst),
                 f"\\script\\{rel.replace('/', chr(92))}"],
                cwd=ROOT, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False,
            )
            if result.returncode == 0 and dst.is_file():
                if root == server:
                    print(f"Dùng Lua từ server 6.0 vì gói SHXT thiếu script/{rel}")
                break
        if not dst.is_file():
            raise SyncError(f"Không tìm thấy Lua trap {rel}")


def install(data: Path, ws: Path, raw: bytes, map_client: Path, map_server: Path,
            lua_client: Path, lua_server: Path) -> dict:
    import convert_data_utf8 as conv

    # Ưu tiên vùng client SHXT, dùng vùng từ server 6.0 nếu thiếu.
    sources = {}
    for mid, rel in MAPS.items():
        client_regions = regions(map_client, rel, "c")
        server_c = regions(map_server, rel, "c")
        server_regions = regions(map_server, rel, "s")
        client_wor = locate(map_client, f"maps/{rel}.wor")
        server_wor = locate(map_server, f"maps/{rel}.wor")
        if not client_wor.is_file():
            client_wor = server_wor
        if not server_wor.is_file():
            server_wor = client_wor
        if not client_wor.is_file() or not server_wor.is_file() or not (client_regions or server_c) or not server_regions:
            raise SyncError(f"Nguồn thiếu .wor hoặc vùng của map {mid}")
        for name, src in server_c.items():
            if name not in client_regions:
                print(f"Dùng vùng client từ server 6.0 vì SHXT thiếu {rel}/{name}")
                client_regions[name] = src
        print(f"Dùng vùng server 6.0 cho map {mid}: {rel}/*_Region_S.dat, client không có vùng server")
        sources[mid] = (client_wor, server_wor, client_regions, server_regions)
    for mid, rel in MAPS.items():
        client_wor, server_wor, client_regions, server_regions = sources[mid]
        for wor, dst, files in ((client_wor, data / "client", client_regions),
                                (server_wor, data / "server", server_regions)):
            copy_new(wor, locate(dst, f"maps/{rel}.wor"))
            dest = locate(dst, f"maps/{rel}")
            for name, src in files.items():
                # Tên thư mục và vùng không phân biệt hoa thường.
                copy_new(src, locate(dest, name))
    for rel in TRAPS:
        c = locate(lua_client, f"script/{rel}")
        s = locate(lua_server, f"script/{rel}")
        src = c if c.is_file() else s
        dst = locate(data / "server", f"script/{rel}")
        if not c.is_file() and s.is_file():
            print(f"Dùng Lua server 6.0 vì SHXT không có trap phía server: script/{rel}")
        if src.is_file() and not dst.is_file():
            content, _ = conv.convert_bytes(src.read_bytes())
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_bytes(content if content.startswith(b"\xef\xbb\xbf") else b"\xef\xbb\xbf" + content)
    result = inspect(data)
    if result["missing_regions"] or result["missing_traps"]:
        raise SyncError(f"Chưa đủ vùng hoặc trap, chưa đăng ký map: {result}")
    updated, added = add_worlds(raw, list(MAPS))
    if updated != raw:
        ws.write_bytes(updated)
    return inspect(data) | {"registered": added}


def has_map_side(root: Path, mid: int, rel: str, side: str) -> bool:
    for cand in (rel, MAPS_NEW[mid]):
        if locate(root, f"maps/{cand}.wor").is_file() and regions(root, cand, side):
            return True
    return False


def has_trap(server_root: Path, rel: str) -> bool:
    for cand in (rel, TRAPS_NEW[rel]):
        if locate(server_root, f"script/{cand}").is_file():
            return True
    return False


def inspect(data: Path) -> dict:
    ws = locate(data / "server", "maps/worldset.ini")
    _, entries = parse_worldset(ws.read_bytes())
    ids = {mid for _, mid in entries}
    missing = [
        (mid, side) for mid, rel in MAPS.items()
        for kind, side in (("client", "c"), ("server", "s"))
        if not has_map_side(data / kind, mid, rel, side)
    ]
    return {
        "missing_worlds": [mid for mid in MAPS if mid not in ids],
        "missing_regions": missing,
        "missing_traps": [rel for rel in TRAPS if not has_trap(data / "server", rel)],
        "map10_closed": 10 not in ids,
    }


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--data-root", type=Path, default=ROOT / "data")
    p.add_argument("--client", type=Path)
    p.add_argument("--server", type=Path)
    p.add_argument("--extracted", action="store_true")
    p.add_argument("--check", action="store_true")
    args = p.parse_args()
    try:
        result = sync(args.data_root, args.client, args.server, check=args.check, extracted=args.extracted)
    except (SyncError, OSError, subprocess.CalledProcessError) as exc:
        print(f"LỖI: {exc}", file=sys.stderr)
        return 1
    print(result)
    return int(bool(result["missing_worlds"] or result["missing_regions"]
                    or result["missing_traps"]))


if __name__ == "__main__":
    raise SystemExit(main())
