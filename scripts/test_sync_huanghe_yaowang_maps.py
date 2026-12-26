"""Unit test (không cần data/) cho scripts/sync_huanghe_yaowang_maps.py (#365)."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sync_huanghe_yaowang_maps as hh


class HuangheYaowangSyncTests(unittest.TestCase):
    def test_sync_registers_worlds_converts_lua_and_is_idempotent(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            data = Path(tmp) / "data"
            shxt = Path(tmp) / "shxt"
            srv = Path(tmp) / "srv"
            (data / "server/maps").mkdir(parents=True)
            (data / "server/settings").mkdir(parents=True)
            (data / "client/maps").mkdir(parents=True)

            (data / "server/maps/worldset.ini").write_text(
                "[Init]\nCount=1\n[World]\nWorld00=122\n",
                encoding="utf-8",
            )
            ml = ["[List]"]
            for mid, lvl in hh.EXPECTED_LEVELS.items():
                ml.append(f"{mid}={hh.MAP_PATHS[mid].replace('/', chr(92))}")
                ml.append(f"{mid}_NpcAutoLevelFlag=1")
                ml.append(f"{mid}_NpcAutoLevelMin={lvl}")
                ml.append(f"{mid}_NpcAutoLevelMax={lvl}")
            (data / "server/settings/maplist.ini").write_text("\n".join(ml) + "\n", encoding="utf-8")

            for rel in hh.MAP_PATHS.values():
                cw = shxt / f"maps/{rel}.wor"
                cw.parent.mkdir(parents=True, exist_ok=True)
                cw.write_text("[MAIN]\nrect=1,1,2,2\n", encoding="utf-8")
                cr = shxt / f"maps/{rel}/v_001/001_region_c.dat"
                cr.parent.mkdir(parents=True, exist_ok=True)
                cr.write_bytes(b"regc")

                sw = srv / f"maps/{rel}.wor"
                sw.parent.mkdir(parents=True, exist_ok=True)
                sw.write_text("[MAIN]\nrect=1,1,2,2\n", encoding="utf-8")
                sr = srv / f"maps/{rel}/v_001/001_region_s.dat"
                sr.parent.mkdir(parents=True, exist_ok=True)
                sr.write_bytes(b"regs")

            lua_src = srv / "script/西北北区/黄河源头/test.lua"
            lua_src.parent.mkdir(parents=True, exist_ok=True)
            lua_src.write_bytes("-- 黄河测试\nfunction main() end\n".encode("gbk"))
            (srv / "script/西北北区/药王谷").mkdir(parents=True, exist_ok=True)

            first = hh.sync(data, shxt_dir=shxt, server_dir=srv)
            self.assertEqual(first["registered"], hh.MAPS)
            self.assertEqual(first["copied_lua"], 1)
            self.assertEqual(first["missing_ws"], [])
            self.assertEqual(first["post_shxt"], [])
            lua_dst = data / "server/script/西北北区/黄河源头/test.lua"
            self.assertTrue(lua_dst.read_bytes().startswith(hh.BOM))
            self.assertIn("黄河测试", lua_dst.read_bytes().decode("utf-8-sig"))

            second = hh.sync(data, shxt_dir=shxt, server_dir=srv)
            self.assertEqual(second["registered"], [])
            self.assertEqual(second["copied_map_c"], 0)
            self.assertEqual(second["copied_map_s"], 0)
            self.assertEqual(second["copied_lua"], 0)
            self.assertEqual(second["kept_lua"], 1)

            count, entries = hh.parse_worldset((data / "server/maps/worldset.ini").read_bytes())
            self.assertEqual(count, 1 + len(hh.MAPS))
            self.assertEqual(len(entries), 1 + len(hh.MAPS))

    def test_missing_sources_leave_worldset_unchanged_and_mixed_case_regions_detected(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            data = Path(tmp) / "data"
            shxt = Path(tmp) / "shxt"
            srv = Path(tmp) / "srv"
            (data / "server/maps").mkdir(parents=True)
            (data / "server/settings").mkdir(parents=True)
            (data / "client/maps").mkdir(parents=True)

            ws_path = data / "server/maps/worldset.ini"
            orig_ws = "[Init]\nCount=1\n[World]\nWorld0=122\n"
            ws_path.write_text(orig_ws, encoding="utf-8")
            ml = ["[List]"]
            for mid, lvl in hh.EXPECTED_LEVELS.items():
                ml.append(f"{mid}={hh.MAP_PATHS[mid].replace('/', chr(92))}")
                ml.append(f"{mid}_NpcAutoLevelFlag=1")
                ml.append(f"{mid}_NpcAutoLevelMin={lvl}")
                ml.append(f"{mid}_NpcAutoLevelMax={lvl}")
            (data / "server/settings/maplist.ini").write_text("\n".join(ml) + "\n", encoding="utf-8")

            # Missing regions: sync returns missing lists and does NOT touch WorldSet.ini.
            res = hh.sync(data)
            self.assertEqual(len(res["missing_s"]), len(hh.MAPS))
            self.assertEqual(len(res["missing_c"]), len(hh.MAPS))
            self.assertEqual(res["registered"], [])
            self.assertEqual(ws_path.read_text(encoding="utf-8"), orig_ws)

            # Missing script dir in server_dir raises SyncError without touching WorldSet.ini.
            srv.mkdir()
            with self.assertRaises(hh.SyncError):
                hh.sync(data, shxt_dir=shxt, server_dir=srv)
            self.assertEqual(ws_path.read_text(encoding="utf-8"), orig_ws)

            # Mixed-case _Region_C.dat / _Region_S.dat are detected properly.
            for rel_dir in hh.SCRIPT_DIRS:
                (srv / rel_dir).mkdir(parents=True, exist_ok=True)
            for rel in hh.MAP_PATHS.values():
                cr = shxt / f"maps/{rel}/v_001/001_Region_C.dat"
                cr.parent.mkdir(parents=True, exist_ok=True)
                cr.write_bytes(b"regc")
                sr = srv / f"maps/{rel}/v_001/001_Region_S.dat"
                sr.parent.mkdir(parents=True, exist_ok=True)
                sr.write_bytes(b"regs")
            res_ok = hh.sync(data, shxt_dir=shxt, server_dir=srv)
            self.assertEqual(res_ok["missing_s"], [])
            self.assertEqual(res_ok["missing_c"], [])
            self.assertEqual(res_ok["registered"], hh.MAPS)
            ws_text = ws_path.read_text(encoding="utf-8")
            self.assertIn("World1=123", ws_text)


if __name__ == "__main__":
    unittest.main()
