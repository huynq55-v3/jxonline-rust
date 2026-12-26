#!/usr/bin/env python3
"""Kiểm kê và đồng bộ map Tống Kim (44, 323-386, 516-517) vào data/.

Cách dùng:
    python scripts/sync_tong_kim_maps.py --check
    python scripts/sync_tong_kim_maps.py --client-pak-dir <thư mục chứa update01.pak SHXT 2006>
    python scripts/sync_tong_kim_maps.py --client-dir <SHXT 2006 đã giải nén> --server-dir <server 6.0 đã giải nén>

Chạy lại nhiều lần vẫn an toàn (idempotent): file vùng đã có trong data/ được giữ nguyên,
WorldSet.ini chỉ thêm map khi đủ file vùng server và không tạo bản ghi trùng.
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BOM = b"\xef\xbb\xbf"

# Danh sách map chiến trường Tống Kim (loại trừ 332-335, 336-343, 356 là map khác).
TONG_KIM_MAPS = (
    [44]
    + list(range(323, 332))
    + list(range(344, 356))
    + list(range(357, 387))
    + [516, 517]
)
PINGYUAN_DUEL_MAPS = [357, 358, 359]
MILIN_MAPS = [381, 382, 383]
MILIN_REL = "特殊用地/密林战场"
PINGYUAN_DUEL_REL = "特殊用地/平原单挑战场"


class SyncError(Exception):
    pass


def parse_maplist(raw: bytes) -> dict[int, tuple[str, str]]:
    text = raw.decode("utf-8-sig", errors="replace")
    paths: dict[int, str] = {}
    names: dict[int, str] = {}
    section = ""
    for line in text.splitlines():
        clean = line.strip()
        if clean.startswith("[") and clean.endswith("]"):
            section = clean[1:-1].strip().lower()
            continue
        if section != "list" or "=" not in clean:
            continue
        key, val = clean.split("=", 1)
        key = key.strip()
        val = val.strip()
        if key.isdigit():
            paths[int(key)] = val.replace("\\", "/")
        elif key.lower().endswith("_name") and key[:-5].isdigit():
            names[int(key[:-5])] = val
    return {mid: (path, names.get(mid, "")) for mid, path in paths.items()}


def parse_worldset(raw: bytes) -> tuple[int, list[tuple[int, int]]]:
    entries: list[tuple[int, int]] = []
    count = -1
    section = ""
    for line in raw.splitlines():
        clean = line.removeprefix(BOM).split(b";", 1)[0].split(b"#", 1)[0].strip()
        if clean.startswith(b"[") and clean.endswith(b"]"):
            section = clean[1:-1].strip().lower().decode("ascii", errors="ignore")
            continue
        if b"=" not in clean:
            continue
        key, val = (p.strip() for p in clean.split(b"=", 1))
        if section == "init" and key.lower() == b"count":
            if not val.isdigit():
                raise SyncError("WorldSet.ini: Count không phải số nguyên")
            count = int(val)
        elif section == "world" and key.lower().startswith(b"world"):
            if not key[5:].isdigit() or not val.isdigit():
                raise SyncError(f"WorldSet.ini: dòng không hợp lệ {clean!r}")
            entries.append((int(key[5:]), int(val)))
    if count < 0 or sorted(k for k, _ in entries) != list(range(count)):
        raise SyncError(f"WorldSet.ini: Count={count} không khớp {len(entries)} mục World")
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
        raise SyncError("WorldSet.ini: không có dòng World nào")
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
        raise SyncError("WorldSet.ini: không thấy dòng Count")
    return updated, missing


def validate_region_file(raw: bytes) -> bool:
    if len(raw) < 4:
        return False
    count = struct.unpack_from("<I", raw, 0)[0]
    table_end = 4 + count * 8
    if not (1 <= count <= 32) or table_end > len(raw):
        return False
    off0, len0 = struct.unpack_from("<II", raw, 4)
    if len0 not in (0, 16 * 32 * 4):
        return False
    if len0 and table_end + off0 + len0 > len(raw):
        return False
    return True


def list_region_files(base: Path, suffix: str) -> dict[str, Path]:
    if not base.is_dir():
        return {}
    out: dict[str, Path] = {}
    for p in base.rglob("*"):
        if p.is_file() and p.name.lower().endswith(suffix.lower()):
            rel = p.relative_to(base).as_posix().lower()
            out[rel] = p
    return out


def find_case_insensitive(base: Path, rel: str) -> Path:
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


def copy_missing_regions(src_dir: Path, dst_dir: Path, suffix: str) -> int:
    src_files = list_region_files(src_dir, suffix)
    if not src_files:
        return 0
    dst_files = list_region_files(dst_dir, suffix)
    copied = 0
    for key, src in sorted(src_files.items()):
        if key in dst_files:
            continue
        raw = src.read_bytes()
        if not validate_region_file(raw):
            raise SyncError(f"File vùng lỗi: {src}")
        target = dst_dir / src.relative_to(src_dir)
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(raw)
        copied += 1
    return copied


def parse_wor_rect(raw: bytes) -> tuple[int, int, int, int]:
    text = raw.decode("utf-8-sig", errors="replace")
    m = re.search(r"(?mi)^rect\s*=\s*(-?\d+)\s*,\s*(-?\d+)\s*,\s*(-?\d+)\s*,\s*(-?\d+)", text)
    if not m:
        raise SyncError(".wor thiếu dòng rect hợp lệ")
    left, top, right, bottom = map(int, m.groups())
    if left > right or top > bottom:
        raise SyncError(f".wor có rect đảo ngược: {left},{top},{right},{bottom}")
    return left, top, right, bottom


def export_357_from_pak(pak_dir: Path, data_root: Path) -> int:
    """Trích xuất *_Region_C.dat của 特殊用地/平原单挑战场 từ update01.pak SHXT 2006 qua pak-unpack.

    Lưu ý: file .wor bên trong update01.pak có rect lỗi (95,94,100,80), nên dùng rect
    chuẩn từ data/client (hoặc data/server) là (95,95,100,99) để trích xuất từng vùng.
    """
    pak_path = next((p for p in pak_dir.iterdir() if p.name.lower() == "update01.pak"), None)
    if pak_path is None:
        raise SyncError(f"Không tìm thấy update01.pak trong {pak_dir}")
    wor_path = find_case_insensitive(data_root, f"server/maps/{PINGYUAN_DUEL_REL}.wor")
    if not wor_path.is_file():
        wor_path = find_case_insensitive(data_root, f"client/maps/{PINGYUAN_DUEL_REL}.wor")
    if not wor_path.is_file():
        raise SyncError(f"Thiếu {PINGYUAN_DUEL_REL}.wor trong {data_root}")
    left, top, right, bottom = parse_wor_rect(wor_path.read_bytes())

    build = subprocess.run(["cargo", "build", "-p", "pak-unpack"], cwd=ROOT, check=False)
    if build.returncode != 0:
        raise SyncError("Không biên dịch được pak-unpack")
    bin_name = "pak-unpack.exe" if os.name == "nt" else "pak-unpack"
    pak_unpack = ROOT / "target" / "debug" / bin_name
    if not pak_unpack.is_file():
        raise SyncError(f"Không thấy binary {pak_unpack}")

    dst_dir = find_case_insensitive(data_root, f"client/maps/{PINGYUAN_DUEL_REL}")
    existing = list_region_files(dst_dir, "_region_c.dat")
    with tempfile.TemporaryDirectory(prefix="tk-u01-") as tmp:
        tmp_path = Path(tmp)
        game_root = tmp_path / "game"
        (game_root / "data").mkdir(parents=True)
        dst_pak = game_root / "data" / "update01.pak"
        if hasattr(os, "symlink") and os.name != "nt":
            dst_pak.symlink_to(pak_path.resolve())
        else:
            shutil.copy2(pak_path, dst_pak)
        list_file = game_root / "u01.ini"
        list_file.write_text("[Package]\nPath=\\data\n0=update01.pak\n", encoding="ascii")

        copied = 0
        for ry in range(top, bottom + 1):
            for rx in range(left, right + 1):
                rel = f"v_{ry:03d}/{rx:03d}_region_c.dat"
                if rel in existing:
                    continue
                vpath = f"\\maps\\{PINGYUAN_DUEL_REL.replace('/', chr(92))}\\v_{ry:03d}\\{rx:03d}_Region_C.dat"
                out_file = tmp_path / rel
                res = subprocess.run(
                    [
                        str(pak_unpack),
                        "--root",
                        str(game_root),
                        "--list",
                        str(list_file),
                        "--out",
                        str(out_file),
                        vpath,
                    ],
                    cwd=ROOT,
                    capture_output=True,
                    check=False,
                )
                if res.returncode != 0 or not out_file.is_file():
                    continue
                raw = out_file.read_bytes()
                if not validate_region_file(raw):
                    raise SyncError(f"File vùng lỗi khi giải nén: {vpath}")
                target = dst_dir / rel
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(raw)
                copied += 1
        return copied


def audit(data_root: Path) -> list[dict]:
    ml_path = find_case_insensitive(data_root, "server/settings/maplist.ini")
    ws_path = find_case_insensitive(data_root, "server/maps/worldset.ini")
    maplist = parse_maplist(ml_path.read_bytes())
    _, ws_entries = parse_worldset(ws_path.read_bytes())
    ws_set = {mid for _, mid in ws_entries}
    rows = []
    for mid in TONG_KIM_MAPS:
        rel, name = maplist.get(mid, ("", ""))
        s_dir = find_case_insensitive(data_root, f"server/maps/{rel}") if rel else Path()
        c_dir = find_case_insensitive(data_root, f"client/maps/{rel}") if rel else Path()
        s_files = list_region_files(s_dir, "_region_s.dat")
        c_files = list_region_files(c_dir, "_region_c.dat")
        s_wor = find_case_insensitive(data_root, f"server/maps/{rel}.wor").is_file() if rel else False
        c_wor = find_case_insensitive(data_root, f"client/maps/{rel}.wor").is_file() if rel else False
        rows.append(
            {
                "id": mid,
                "name": name,
                "path": rel,
                "in_worldset": mid in ws_set,
                "server_wor": s_wor,
                "client_wor": c_wor,
                "server_regions": len(s_files),
                "client_regions": len(c_files),
            }
        )
    return rows


def sync(
    data_root: Path,
    *,
    check_only: bool = False,
    client_dir: Path | None = None,
    server_dir: Path | None = None,
    client_pak_dir: Path | None = None,
) -> dict:
    copied_c = 0
    copied_s = 0
    registered: list[int] = []

    if not check_only:
        s_357_wor = find_case_insensitive(data_root, f"server/maps/{PINGYUAN_DUEL_REL}.wor")
        c_357_wor = find_case_insensitive(data_root, f"client/maps/{PINGYUAN_DUEL_REL}.wor")
        if s_357_wor.is_file():
            if not c_357_wor.is_file():
                parse_wor_rect(s_357_wor.read_bytes())
                c_357_wor.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy2(s_357_wor, c_357_wor)
            else:
                try:
                    parse_wor_rect(c_357_wor.read_bytes())
                except SyncError:
                    parse_wor_rect(s_357_wor.read_bytes())
                    shutil.copy2(s_357_wor, c_357_wor)

        dst_357_c = find_case_insensitive(data_root, f"client/maps/{PINGYUAN_DUEL_REL}")
        if client_dir is not None:
            src_357_c = find_case_insensitive(client_dir, f"maps/{PINGYUAN_DUEL_REL}")
            copied_c += copy_missing_regions(src_357_c, dst_357_c, "_region_c.dat")
        elif client_pak_dir is not None:
            copied_c += export_357_from_pak(client_pak_dir, data_root)

        if server_dir is not None:
            src_381_s = find_case_insensitive(server_dir, f"maps/{MILIN_REL}")
            dst_381_s = find_case_insensitive(data_root, f"server/maps/{MILIN_REL}")
            if list_region_files(src_381_s, "_region_s.dat"):
                copied_s += copy_missing_regions(src_381_s, dst_381_s, "_region_s.dat")
                src_wor = find_case_insensitive(server_dir, f"maps/{MILIN_REL}.wor")
                dst_wor = find_case_insensitive(data_root, f"server/maps/{MILIN_REL}.wor")
                if src_wor.is_file() and not dst_wor.is_file():
                    dst_wor.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(src_wor, dst_wor)

        dst_381_s = find_case_insensitive(data_root, f"server/maps/{MILIN_REL}")
        dst_381_wor = find_case_insensitive(data_root, f"server/maps/{MILIN_REL}.wor")
        if list_region_files(dst_381_s, "_region_s.dat") and dst_381_wor.is_file():
            ws_path = find_case_insensitive(data_root, "server/maps/worldset.ini")
            old_ws = ws_path.read_bytes()
            new_ws, registered = add_worlds(old_ws, MILIN_MAPS)
            if new_ws != old_ws:
                ws_path.write_bytes(new_ws)

    rows = audit(data_root)
    blockers = []
    for r in rows:
        if r["id"] in PINGYUAN_DUEL_MAPS and r["client_regions"] == 0:
            blockers.append(f"Map {r['id']} ({r['path']}): thiếu _Region_C.dat ở client")
        if r["id"] in MILIN_MAPS and (r["server_regions"] == 0 or not r["in_worldset"]):
            parts = []
            if r["server_regions"] == 0:
                parts.append(f"thiếu _Region_S.dat ở server (hiện có {r['server_regions']}/420)")
            if not r["in_worldset"]:
                parts.append("chưa đăng ký WorldSet.ini")
            blockers.append(f"Map {r['id']} ({r['path']}): {', '.join(parts)}")
    return {
        "rows": rows,
        "copied_client": copied_c,
        "copied_server": copied_s,
        "registered": registered,
        "blockers": blockers,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--data-root", type=Path, default=ROOT / "data")
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--client-dir", type=Path, help="Thư mục client SHXT 2006 đã giải nén")
    parser.add_argument("--server-dir", type=Path, help="Thư mục server 6.0 đã giải nén")
    parser.add_argument("--client-pak-dir", type=Path, help="Thư mục chứa update01.pak của SHXT 2006")
    args = parser.parse_args(argv)
    try:
        res = sync(
            args.data_root,
            check_only=args.check,
            client_dir=args.client_dir,
            server_dir=args.server_dir,
            client_pak_dir=args.client_pak_dir,
        )
    except SyncError as err:
        print(f"LỖI: {err}", file=sys.stderr)
        return 1

    ok_registered = [r for r in res["rows"] if r["in_worldset"] and r["server_regions"] > 0 and r["client_regions"] > 0]
    print(
        f"Kiểm kê {len(res['rows'])} map Tống Kim: {len(ok_registered)} map đủ cả server/client; "
        f"chép mới {res['copied_client']} Region_C, {res['copied_server']} Region_S; "
        f"đăng ký WorldSet mới: {res['registered']}."
    )
    for b in res["blockers"]:
        print(f"BLOCKER: {b}")
    if args.check:
        bad = [
            r["id"]
            for r in res["rows"]
            if r["id"] not in MILIN_MAPS
            and (
                not r["in_worldset"]
                or not r["server_wor"]
                or not r["client_wor"]
                or r["server_regions"] == 0
                or r["client_regions"] == 0
            )
        ]
        if bad:
            print(f"LỖI KIỂM KÊ: các map thiếu dữ liệu/WorldSet: {bad}", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
