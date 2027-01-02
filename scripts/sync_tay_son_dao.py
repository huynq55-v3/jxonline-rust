#!/usr/bin/env python3
"""Kiểm tra/đồng bộ Tây Sơn đảo (342) theo phạm vi SHXT 2005 (#380).

Lưu ý phạm vi:
- Chỉ mở map 342 (Tây Sơn đảo, `江南区/西山屿` / `江南区/西山屿`).
- KHÔNG mở map 343 (Mật thất Hoành Sơn) vì 22 file `*_region_s.dat` đều trống
  (0 NPC, 0 quái, 0 trap, 0 obj) và không có lối vào/ra thời SHXT.
- Báo rõ nguồn dữ liệu lấy từ server 6.0 (không có trong client SHXT 2006):
  * 748 file `*_region_s.dat` của map 342.
  * `script/江南区/金山岛/*` (`boatman.lua`, `npc_tiejiang.lua`,
    `npc_yaofan.lua`, `box.lua`, `changestate1.lua`, `changestate2.lua`).
  * `settings/droprate/goldennpc/goldendroprate_jinshandao.ini` (tắt mục hậu SHXT `[144] 6,1,1672`).

Cách dùng:
    python scripts/sync_tay_son_dao.py --check
    python scripts/sync_tay_son_dao.py --apply
    python scripts/sync_tay_son_dao.py --check --data-root <thư mục data>
"""

from __future__ import annotations

import argparse
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
BOM = b"\xef\xbb\xbf"
MAP_ID = 342

MAP_CLIENT_CANDIDATES = (
    "maps/江南区/西山屿",
    "maps/江南区/西山屿",
)
MAP_SERVER_CANDIDATES = (
    "maps/江南区/西山屿",
    "maps/江南区/西山屿",
)
ISLAND_SCRIPT_CANDIDATES = (
    "script/江南区/金山岛",
    "script/江南区/金山岛",
)
REQUIRED_ISLAND_SCRIPTS = (
    "npc/boatman.lua",
    "npc/npc_tiejiang.lua",
    "npc/npc_yaofan.lua",
    "obj/box.lua",
    "trap/changestate1.lua",
    "trap/changestate2.lua",
)
ENTRANCE_SCRIPT_DIRS = (
    "script/江南区/西山村/npc",
    "script/江南区/西山村/npc",
)
GOLDEN_DROPRATE_REL = "settings/droprate/goldennpc/goldendroprate_jinshandao.ini"
NORMAL_DROPRATE_REL = "settings/droprate/npcdroprate90.ini"

NPC_BUXINGRENSHI_LUA = """-- 西山村 不醒人士 对话脚本 (khôi phục luồng gốc SHXT 2005 Uworld1064, #380)

Include("\\\\script\\\\task\\\\newtask\\\\newtask_head.lua")
Include("\\\\script\\\\task\\\\newtask\\\\xishancun\\\\xishancun_head.lua")

COUNT_SHENMI_JUANZHOU = 100

function main()
\tUworld1064 = nt_getTask(1064)
\tif (GetLevel() >= 100) then
\t\tif (Uworld1064 == 0) then
\t\t\tDescribe(DescLink_BuXingRenShi .. "<#>: Hồ lô ngọt đây! Vị khách quan này trông lạ mặt, hẳn không phải người thôn Tây Sơn chúng ta.",
\t\t\t\t2, "Hỏi thăm đường đi Tây Sơn đảo/task002", "Mua kẹo hồ lô/task001")
\t\telseif (Uworld1064 == 1) then
\t\t\tDescribe(DescLink_BuXingRenShi .. format("<#>: %d mảnh Mật đồ thần bí ngươi đã thu thập đủ chưa?", COUNT_SHENMI_JUANZHOU),
\t\t\t\t2, "Giao 100 Mật đồ thần bí/task004", "Để ta đi tìm thêm/no")
\t\telse
\t\t\tSay("Bất Tỉnh Nhân Sĩ: Đến Tây Sơn đảo nhất định phải hết sức cẩn thận, tìm Tây Sơn Tiểu Nhị trong thôn để ra đảo.", 0)
\t\tend
\telse
\t\tDescribe(DescLink_BuXingRenShi .. "<#>: Hồ lô ngọt đây! Vị khách quan này trông lạ mặt, mua một xâu kẹo hồ lô đi!",
\t\t\t1, "Mua kẹo hồ lô/task001")
\tend
end

function task001()
\tlocal name = GetName()
\tTalk(1, "", name .. ": Xâu kẹo hồ lô này ngon quá đi!")
end

function task002()
\tlocal name = GetName()
\tDescribe(DescLink_BuXingRenShi .. "<#>: Ngươi tìm ta có việc gì?"
\t\t.. name .. format("<#>: Nghe nói ngươi biết đường tới Tây Sơn đảo, có thể chỉ cho ta không?<enter>Bất Tỉnh Nhân Sĩ: Chuyện này đã hàng chục năm rồi, đại hiệp phải thu thập đủ %d Mật đồ thần bí cho ta thì ta mới nhớ lại được.", COUNT_SHENMI_JUANZHOU),
\t\t2, "Được! Ta sẽ đi tìm ngay/task003", "Ta không hứng thú/no")
end

function task003()
\tnt_setTask(1064, 1)
end

function task004()
\tGiveItemUI("Giao diện giao Mật đồ",
\t\tformat("Bất Tỉnh Nhân Sĩ: Hãy bỏ đúng %d Mật đồ thần bí vào ô bên dưới.", COUNT_SHENMI_JUANZHOU),
\t\t"juanzhou", "no")
end

function juanzhou(ncount)
\tlocal scrollcount = 0
\tlocal scrollidx = {}
\tlocal y = 0
\tfor i = 1, ncount do
\t\tlocal nItemIdx = GetGiveItemUnit(i)
\t\tlocal itemgenre, detailtype, parttype = GetItemProp(nItemIdx)
\t\tif (itemgenre == 6 and detailtype == 1 and parttype == 196) then
\t\t\ty = y + 1
\t\t\tscrollidx[y] = nItemIdx
\t\t\tscrollcount = scrollcount + GetItemStackCount(nItemIdx)
\t\tend
\tend
\tif (y ~= ncount) then
\t\tSay("Mật đồ thần bí chưa đúng, ngươi hãy kiểm tra lại xem!",
\t\t\t2, "Để ta đặt lại/task004", "Để ta kiểm tra xem sao/no")
\t\treturn
\tend
\tif (scrollcount > COUNT_SHENMI_JUANZHOU) then
\t\tSay(format("Ta chỉ cần %d Mật đồ thần bí, ngươi đừng đưa nhiều hơn!", COUNT_SHENMI_JUANZHOU),
\t\t\t2, "Để ta đặt lại/task004", "Để ta kiểm tra xem sao/no")
\t\treturn
\tend
\tif (scrollcount < COUNT_SHENMI_JUANZHOU) then
\t\tSay("Mật đồ thần bí ngươi giao chưa đủ số lượng, kiểm tra lại xem!",
\t\t\t2, "Để ta đặt lại/task004", "Để ta kiểm tra xem sao/no")
\t\treturn
\tend
\tfor i = 1, y do
\t\tRemoveItemByIndex(scrollidx[i])
\tend
\tnt_setTask(1064, 2)
\ttask005()
end

function task005()
\tlocal name = GetName()
\tDescribe(DescLink_BuXingRenShi .. format("<#>: Thật không ngờ ngươi đã thu thập đủ %d Mật đồ thần bí. Tây Sơn đảo hiểm nguy khôn lường, ngươi có chắc muốn đi?", COUNT_SHENMI_JUANZHOU)
\t\t.. name .. "<#>: Ta đã quyết tâm rồi, xin hãy chỉ đường!<enter>Bất Tỉnh Nhân Sĩ: Hãy tìm Tây Sơn Tiểu Nhị (214, 195) trong thôn này, nói là ta bảo ngươi đi, hắn sẽ đưa ngươi ra đảo.",
\t\t1, "Kết thúc đối thoại/no")
end

function no()
end
"""

NPC_XISHANXIAOER_LUA = """-- 西山村 西山小二 对话脚本 (khôi phục luồng gốc SHXT 2005 Uworld1064, #380)

Include("\\\\script\\\\task\\\\newtask\\\\newtask_head.lua")
Include("\\\\script\\\\task\\\\newtask\\\\xishancun\\\\xishancun_head.lua")

function main()
\tUworld1064 = nt_getTask(1064)
\tif (Uworld1064 < 2) then
\t\tTalk(1, "", "Tây Sơn Tiểu Nhị: Mấy hôm nay trên đảo sóng gió bất thường, không có lệnh của Bất Tỉnh Nhân Sĩ ta không dám đưa khách ra khơi đâu.")
\telseif (Uworld1064 == 2) then
\t\tDescribe(DescLink_XiShanXiaoEr .. "<#>: Khách quan muốn ra Tây Sơn đảo sao? Đã có lời dặn của Bất Tỉnh Nhân Sĩ thì ta đưa ngươi đi ngay. Trên đảo hung hiểm, xin hãy cẩn thận!",
\t\t\t2, "Đưa ta lên Tây Sơn đảo ngay/task007", "Để ta chuẩn bị thêm chút nữa/task006")
\telseif (Uworld1064 == 3) then
\t\tSay("Tây Sơn Tiểu Nhị: Đại hiệp đã chuẩn bị sẵn sàng ra Tây Sơn đảo chưa?",
\t\t\t2, "Đưa ta lên Tây Sơn đảo ngay/task007", "Để ta chuẩn bị thêm chút nữa/task006")
\tend
end

function task006()
\tnt_setTask(1064, 3)
end

function task007()
\tnt_setTask(1064, 0)
\tSetFightState(1)
\tNewWorld(342, 1177, 2410)
\tDisabledUseTownP(1)
\tSetRevPos(175, 1)
end

function no()
end
"""

BANNED_MARKERS = ("DiViSonDao", "pgaming", "G_ACTIVITY", "DailogClass")


class SyncError(Exception):
    pass


def count_region_files(folder: Path, suffix: str) -> int:
    if not folder.is_dir():
        return 0
    return sum(
        1
        for p in folder.rglob("*")
        if p.is_file() and p.name.casefold().endswith(suffix.casefold())
    )


def first_existing(base: Path, candidates: tuple[str, ...]) -> Path | None:
    for rel in candidates:
        p = base / rel
        if p.is_dir():
            return p
    return None


def find_file_ci(base: Path, rel: str) -> Path | None:
    """Tìm file không phân biệt hoa-thường trên Linux/Windows."""
    direct = base / rel
    if direct.is_file():
        return direct
    cur = base
    for part in Path(rel).parts:
        nxt = cur / part
        if nxt.exists():
            cur = nxt
            continue
        if not cur.is_dir():
            return None
        match = next((p for p in cur.iterdir() if p.name.casefold() == part.casefold()), None)
        if match is None:
            return None
        cur = match
    return cur if cur.is_file() else None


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


def ensure_worldset_342(raw: bytes) -> tuple[bytes, bool]:
    count, entries = parse_worldset(raw)
    if any(mid == MAP_ID for _, mid in entries):
        return raw, False
    eol = b"\r\n" if b"\r\n" in raw else b"\n"
    matches = list(re.finditer(rb"(?mi)^World\d+\s*=[^\r\n]*", raw))
    if not matches:
        raise SyncError("WorldSet.ini không có mục World nào")
    last = matches[-1]
    extra = eol + f"World{count:02d}={MAP_ID}".encode()
    updated = raw[: last.end()] + extra + raw[last.end() :]
    updated, n = re.subn(
        rb"(?mi)^(Count\s*=\s*)\d+",
        lambda m: m.group(1) + str(count + 1).encode(),
        updated,
        count=1,
    )
    if n != 1:
        raise SyncError("WorldSet.ini không có dòng Count")
    return updated, True


def check_maplist(raw: bytes) -> None:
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
    expected = {
        "342_NpcAutoLevelFlag": "1",
        "342_NpcAutoLevelMin": "95",
        "342_NpcAutoLevelMax": "95",
        "342_NormalDropRate": r"\settings\droprate\npcdroprate90.ini",
        "342_GoldenDropRate": r"\settings\droprate\goldennpc\goldendroprate_jinshandao.ini",
    }
    for k, want in expected.items():
        got = kv.get(k)
        if got != want:
            raise SyncError(f"MapList.ini: {k}={got!r}, kỳ vọng {want!r}")


def check_revive_175(raw: bytes) -> None:
    section = ""
    found = None
    for line in raw.decode("utf-8-sig", errors="replace").splitlines():
        clean = line.strip()
        if clean.startswith("[") and clean.endswith("]"):
            section = clean[1:-1].strip()
            continue
        if section == "175" and clean.startswith("1="):
            found = clean.split("=", 1)[1].strip()
            break
    if found is None or found.replace(" ", "") != "53440,101440":
        raise SyncError(f"RevivePos.ini [175] mục 1={found!r}, kỳ vọng '53440, 101440'")


def patch_golden_droprate_post_shxt(text: str) -> tuple[str, bool]:
    """Đặt RandRate=0 cho các mục Particular=1672 (hậu SHXT) trong goldendroprate_jinshandao.ini."""
    lines = text.splitlines(keepends=True)
    out: list[str] = []
    block: list[str] = []
    changed = False

    def flush_block() -> None:
        nonlocal changed, block
        if not block:
            return
        kv: dict[str, str] = {}
        for bl in block:
            s = bl.strip()
            if "=" in s and not s.startswith("["):
                k, v = s.split("=", 1)
                kv[k.strip()] = v.strip()
        if (
            kv.get("Genre") == "6"
            and kv.get("Detail") == "1"
            and kv.get("Particular") == "1672"
            and kv.get("RandRate") not in (None, "0")
        ):
            new_block: list[str] = []
            for bl in block:
                if re.match(r"^\s*RandRate\s*=", bl):
                    eol = "\r\n" if bl.endswith("\r\n") else ("\n" if bl.endswith("\n") else "")
                    new_block.append(f"RandRate=0{eol}")
                    changed = True
                else:
                    new_block.append(bl)
            block = new_block
        out.extend(block)
        block = []

    for line in lines:
        if line.strip().startswith("[") and line.strip().endswith("]"):
            flush_block()
        block.append(line)
    flush_block()
    return "".join(out), changed


def check_or_apply(data_root: Path, apply: bool) -> list[str]:
    client = data_root / "client"
    server = data_root / "server"
    issues: list[str] = []
    updated: list[str] = []

    # 1. Địa hình client SHXT 2006
    cli_map = first_existing(client, MAP_CLIENT_CANDIDATES)
    cli_cnt = count_region_files(cli_map, "_region_c.dat") if cli_map else 0
    if cli_cnt == 0:
        issues.append("client: thiếu vùng _region_c.dat cho map 342")

    # 2. Vùng server (nguồn server 6.0)
    srv_map = first_existing(server, MAP_SERVER_CANDIDATES)
    srv_cnt = count_region_files(srv_map, "_region_s.dat") if srv_map else 0
    if srv_cnt == 0:
        issues.append("server: thiếu vùng _region_s.dat cho map 342 (nguồn server 6.0)")

    # 3. WorldSet.ini
    ws_path = find_file_ci(server, "maps/WorldSet.ini")
    if ws_path is None:
        issues.append("server: thiếu maps/WorldSet.ini")
    else:
        raw = ws_path.read_bytes()
        new_raw, changed = ensure_worldset_342(raw)
        if changed:
            if apply:
                ws_path.write_bytes(new_raw)
                updated.append(f"{ws_path.relative_to(server)} (thêm World=342)")
            else:
                issues.append(f"server: {ws_path.relative_to(server)} chưa có map 342")

    # 4. MapList.ini & RevivePos.ini
    ml_path = find_file_ci(server, "settings/MapList.ini")
    if ml_path is None:
        issues.append("server: thiếu settings/MapList.ini")
    else:
        try:
            check_maplist(ml_path.read_bytes())
        except SyncError as exc:
            issues.append(str(exc))

    rp_path = find_file_ci(server, "settings/RevivePos.ini")
    if rp_path is None:
        issues.append("server: thiếu settings/RevivePos.ini")
    else:
        try:
            check_revive_175(rp_path.read_bytes())
        except SyncError as exc:
            issues.append(str(exc))

    # 5. Droprate files (tắt mục hậu SHXT 6,1,1672)
    if find_file_ci(server, NORMAL_DROPRATE_REL) is None:
        issues.append(f"server: thiếu {NORMAL_DROPRATE_REL}")
    gold_path = find_file_ci(server, GOLDEN_DROPRATE_REL)
    if gold_path is None:
        issues.append(f"server: thiếu {GOLDEN_DROPRATE_REL}")
    else:
        gold_txt = gold_path.read_text(encoding="utf-8", errors="replace")
        patched_txt, changed = patch_golden_droprate_post_shxt(gold_txt)
        if changed:
            if apply:
                gold_path.write_text(patched_txt, encoding="utf-8", newline="")
                updated.append(f"{gold_path.relative_to(server)} (tắt RandRate mục hậu SHXT 6,1,1672)")
            else:
                issues.append(f"server: {gold_path.relative_to(server)} còn RandRate > 0 ở mục hậu SHXT 6,1,1672")

    # 6. Island scripts (nguồn server 6.0)
    island_dir = first_existing(server, ISLAND_SCRIPT_CANDIDATES)
    if island_dir is None:
        issues.append("server: thiếu thư mục script đảo kim_son_dao")
    else:
        for rel in REQUIRED_ISLAND_SCRIPTS:
            if not (island_dir / rel).is_file():
                issues.append(f"server: thiếu {island_dir.relative_to(server)}/{rel}")

    # 7. SHXT 2005 entrance scripts on map 175
    target_dirs = [server / rel for rel in ENTRANCE_SCRIPT_DIRS if (server / rel).parent.is_dir()]
    if not target_dirs:
        target_dirs = [server / ENTRANCE_SCRIPT_DIRS[0]]
    for d in target_dirs:
        for fname, content in (
            ("npc_buxingrenshi.lua", NPC_BUXINGRENSHI_LUA),
            ("npc_xishanxiaoer.lua", NPC_XISHANXIAOER_LUA),
        ):
            fp = d / fname
            if not fp.is_file():
                if apply:
                    d.mkdir(parents=True, exist_ok=True)
                    fp.write_text(content, encoding="utf-8", newline="\n")
                    updated.append(str(fp.relative_to(server)))
                else:
                    issues.append(f"server: thiếu {fp.relative_to(server)}")
            else:
                cur = fp.read_text(encoding="utf-8", errors="replace")
                bad = [m for m in BANNED_MARKERS if m in cur]
                if bad or cur != content:
                    if apply:
                        fp.write_text(content, encoding="utf-8", newline="\n")
                        updated.append(f"{fp.relative_to(server)} (khôi phục SHXT 2005 Uworld1064)")
                    else:
                        detail = f"còn {bad}" if bad else "khác bản chuẩn SHXT 2005"
                        issues.append(f"server: {fp.relative_to(server)} {detail}")

    print(
        f"Map 342 (Tây Sơn đảo): client _region_c.dat={cli_cnt}, "
        f"server _region_s.dat={srv_cnt} (nguồn server 6.0)"
    )
    print(
        "Nguồn server 6.0 đang dùng cho map 342: "
        "748 file *_region_s.dat, script/江南区/金山岛/*, "
        f"{GOLDEN_DROPRATE_REL} (đã tắt 6,1,1672)."
    )
    for item in updated:
        print(f"  [ĐÃ GHI] {item}")
    return issues


def main() -> int:
    parser = argparse.ArgumentParser(description="Đồng bộ/kiểm tra Tây Sơn đảo (342) (#380).")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--check", action="store_true", help="Chỉ kiểm tra, không ghi file")
    mode.add_argument("--apply", action="store_true", help="Ghi các bản vá SHXT cho map 342")
    parser.add_argument("--data-root", type=Path, default=ROOT / "data", help="Thư mục data/")
    args = parser.parse_args()

    issues = check_or_apply(args.data_root, apply=args.apply)
    if issues:
        for msg in issues:
            print(f"  [LỖI] {msg}", file=sys.stderr)
        return 1
    print("OK: Tây Sơn đảo (342) đạt chuẩn SHXT 2005 (#380).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
