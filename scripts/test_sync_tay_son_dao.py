"""Kiểm thử đơn vị cho scripts/sync_tay_son_dao.py (#380)."""

from __future__ import annotations

from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sync_tay_son_dao as sync  # noqa: E402


class SyncTaySonDaoTests(unittest.TestCase):
    def test_patch_golden_droprate_zeroes_only_post_shxt_1672(self) -> None:
        raw = (
            "[Main]\r\nCount=2\r\n"
            "[60]\r\nGenre=6\r\nDetail=1\r\nParticular=196\r\nRandRate=100000\r\n"
            "[144]\r\nGenre=6\r\nDetail=1\r\nParticular=1672\r\nRandRate=500\r\n"
        )
        patched, changed = sync.patch_golden_droprate_post_shxt(raw)
        self.assertTrue(changed)
        self.assertIn("Particular=196\r\nRandRate=100000\r\n", patched)
        self.assertIn("Particular=1672\r\nRandRate=0\r\n", patched)
        patched2, changed2 = sync.patch_golden_droprate_post_shxt(patched)
        self.assertFalse(changed2)
        self.assertEqual(patched2, patched)

    def test_entrance_scripts_have_no_pgaming_or_post_shxt_markers(self) -> None:
        for text in (sync.NPC_BUXINGRENSHI_LUA, sync.NPC_XISHANXIAOER_LUA):
            for banned in sync.BANNED_MARKERS:
                self.assertNotIn(banned, text)
        self.assertIn("Uworld1064", sync.NPC_BUXINGRENSHI_LUA)
        self.assertIn("GetItemStackCount", sync.NPC_BUXINGRENSHI_LUA)
        self.assertIn("NewWorld(342, 1177, 2410)", sync.NPC_XISHANXIAOER_LUA)
        self.assertIn("DisabledUseTownP(1)", sync.NPC_XISHANXIAOER_LUA)
        self.assertIn("SetRevPos(175, 1)", sync.NPC_XISHANXIAOER_LUA)

    def test_apply_is_idempotent_on_temp_data_root(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            cli_reg = root / "client/maps/江南区/西山屿/v_001"
            srv_reg = root / "server/maps/江南区/西山屿/v_001"
            cli_reg.mkdir(parents=True)
            srv_reg.mkdir(parents=True)
            (cli_reg / "001_region_c.dat").write_bytes(b"c")
            (srv_reg / "001_region_s.dat").write_bytes(b"s")

            (root / "server/maps/WorldSet.ini").write_text(
                "[Init]\nCount=1\n[World]\nWorld00=175\n",
                encoding="utf-8",
            )
            (root / "server/settings").mkdir(parents=True)
            (root / "server/settings/MapList.ini").write_text(
                "[List]\n"
                "342_NpcAutoLevelFlag=1\n"
                "342_NpcAutoLevelMin=95\n"
                "342_NpcAutoLevelMax=95\n"
                "342_NormalDropRate=\\settings\\droprate\\npcdroprate90.ini\n"
                "342_GoldenDropRate=\\settings\\droprate\\goldennpc\\goldendroprate_jinshandao.ini\n",
                encoding="utf-8",
            )
            (root / "server/settings/RevivePos.ini").write_text(
                "[175]\nregion=1,1\n1=53440, 101440\n",
                encoding="utf-8",
            )
            gold_dir = root / "server/settings/droprate/goldennpc"
            gold_dir.mkdir(parents=True)
            (root / "server/settings/droprate/npcdroprate90.ini").write_text("[Main]\n", encoding="utf-8")
            (gold_dir / "goldendroprate_jinshandao.ini").write_text(
                "[144]\nGenre=6\nDetail=1\nParticular=1672\nRandRate=500\n",
                encoding="utf-8",
            )
            island = root / "server/script/江南区/金山岛"
            for rel in sync.REQUIRED_ISLAND_SCRIPTS:
                fp = island / rel
                fp.parent.mkdir(parents=True, exist_ok=True)
                fp.write_text("-- ok\n", encoding="utf-8")
            (root / "server/script/江南区/西山村/npc").mkdir(parents=True)

            self.assertTrue(sync.check_or_apply(root, apply=False))
            self.assertEqual(sync.check_or_apply(root, apply=True), [])
            self.assertEqual(sync.check_or_apply(root, apply=False), [])
            self.assertIn("=342", (root / "server/maps/WorldSet.ini").read_text(encoding="utf-8"))

    def test_case_insensitive_ini_names_on_linux(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            cli_reg = root / "client/maps/江南区/西山屿/v_001"
            srv_reg = root / "server/maps/江南区/西山屿/v_001"
            cli_reg.mkdir(parents=True)
            srv_reg.mkdir(parents=True)
            (cli_reg / "001_region_c.dat").write_bytes(b"c")
            (srv_reg / "001_region_s.dat").write_bytes(b"s")

            (root / "server/maps/worldset.ini").write_text(
                "[Init]\nCount=1\n[World]\nWorld00=342\n",
                encoding="utf-8",
            )
            (root / "server/settings").mkdir(parents=True)
            (root / "server/settings/maplist.ini").write_text(
                "[List]\n"
                "342_NpcAutoLevelFlag=1\n"
                "342_NpcAutoLevelMin=95\n"
                "342_NpcAutoLevelMax=95\n"
                "342_NormalDropRate=\\settings\\droprate\\npcdroprate90.ini\n"
                "342_GoldenDropRate=\\settings\\droprate\\goldennpc\\goldendroprate_jinshandao.ini\n",
                encoding="utf-8",
            )
            (root / "server/settings/revivepos.ini").write_text(
                "[175]\nregion=1,1\n1=53440, 101440\n",
                encoding="utf-8",
            )
            gold_dir = root / "server/settings/droprate/goldennpc"
            gold_dir.mkdir(parents=True)
            (root / "server/settings/droprate/npcdroprate90.ini").write_text("[Main]\n", encoding="utf-8")
            (gold_dir / "goldendroprate_jinshandao.ini").write_text(
                "[144]\nGenre=6\nDetail=1\nParticular=1672\nRandRate=0\n",
                encoding="utf-8",
            )
            island = root / "server/script/江南区/金山岛"
            for rel in sync.REQUIRED_ISLAND_SCRIPTS:
                fp = island / rel
                fp.parent.mkdir(parents=True, exist_ok=True)
                fp.write_text("-- ok\n", encoding="utf-8")
            self.assertEqual(sync.check_or_apply(root, apply=True), [])
            self.assertEqual(sync.check_or_apply(root, apply=False), [])


if __name__ == "__main__":
    unittest.main()
