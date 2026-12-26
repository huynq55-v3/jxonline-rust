"""Unit test (không cần data/) cho manifest và đồng bộ nền Thiên Nhẫn (#562)."""
import json
from pathlib import Path
import struct
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sync_quest_data as sync
import sync_tianren

MANIFEST_PATH = Path(__file__).with_name("tianren_data_manifest.json")


class TianrenManifestTests(unittest.TestCase):
    def test_trnpc08_strips_150_preserves_shared_branches_and_encoding(self) -> None:
        main = (
            b"function main()\n"
            b"\tif GetTask(1003) == 360 then task_level60_01(); return end\n"
            b"\tif GetTask(123) == 60 then Uworld123_step4a() end\n"
            b'\tSkill150Dialog("giu loi thoai")\nend\n'
        )
        reward = (
            b"function Uworld123_step4a()\n\tDelItem(377)\n"
            b"\tAddMagic(339,1)\n\tCheckIsCanGet150SkillTask()\n"
            b"\tSetTask(123,75)\nend\n"
        )
        content = (
            b'Include("\\\\script\\\\task\\\\150skilltask\\\\g_task.lua")\n'
            + main
            + b"function Skill150Dialog(szTitle)\n"
            b"\tif NpcName2Replace then\n\t\tszTitle = NpcName2Replace(szTitle)\n\tend\n"
            b'\tG_TASK:OnMessage("Thien Nhan", tbDailog, "DialogWithNpc")\nend\n'
            + reward
        )
        for newline in (b"\n", b"\r\n"):
            original = sync_tianren.BOM + content.replace(b"\n", newline)
            patched = sync_tianren.patch_trnpc08_bytes(original)
            self.assertTrue(patched.startswith(sync_tianren.BOM))
            self.assertIn(main.replace(b"\n", newline), patched)
            self.assertIn(reward.replace(b"\tCheckIsCanGet150SkillTask()\n", b"").replace(b"\n", newline), patched)
            self.assertIn(b'Talk(1, "", szTitle)', patched)
            self.assertNotIn(b"G_TASK", patched)
            self.assertNotIn(b"150skilltask", patched)
            self.assertNotIn(b"CheckIsCanGet150SkillTask", patched)
            self.assertEqual(patched, sync_tianren.patch_trnpc08_bytes(patched))
            if newline == b"\r\n":
                self.assertNotIn(b"\n", patched.replace(b"\r\n", b""))

    def test_trnpc08_rejects_unknown_hook_without_writing(self) -> None:
        for content in (
            b'function main() Skill150Dialog("x") end\n',
            b"function main() G_TASK:OtherMessage() end\n",
            b"function main() CheckIsCanGet150SkillTask(1) end\n",
            b"function Skill150Dialog(szTitle)\n\tG_TASK:OtherMessage()\nend\n",
            b"Include('\\\\script\\\\task\\\\150skilltask\\\\g_task.lua')\n",
        ):
            with self.assertRaises(sync.SyncError):
                sync_tianren.patch_trnpc08_bytes(content)

    def _put(self, root: Path, rel: str, content: bytes) -> Path:
        p = root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(content)
        return p

    def _init_ini(self, out: Path, manifest: dict) -> Path:
        registry = self._put(out, "server/maps/worldset.ini", b"[Init]\nCount=1\n[World]\nWorld00=9\n")
        rows = "[List]\n" + "\n".join(f"{mid}={folder}" for mid, folder in manifest["maps"].items())
        self._put(out, "server/settings/maplist.ini", rows.encode())
        return registry

    def test_manifest_scope_contains_required_maps_and_scripts(self) -> None:
        manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
        maps = manifest["maps"]
        scripts = manifest["scripts"]

        self.assertEqual(len(scripts), len(set(scripts)))
        for required in (
            "2", "3", "6", "7", "8",
            "37", "38", "39", "40", "43",
            "45", "46", "47", "48", "49", "50", "51", "52",
        ):
            self.assertIn(required, maps)
        for name in (
            "天忍接引弟子.lua",
            "trnpc01.lua",
            "trnpc02.lua",
            "trnpc03.lua",
            "trnpc04.lua",
            "trnpc05.lua",
            "trnpc06.lua",
            "trnpc07.lua",
            "trnpc08.lua",
            "trnpc09.lua",
            "trenemy01_1.lua",
            "trenemy01_2.lua",
            "trenemy02_1.lua",
            "trenemy02_7.lua",
            "trenemy03_1.lua",
            "trenemy03_3.lua",
            "trenemy04_1.lua",
            "trenemy04_2.lua",
            "trenemy05_1.lua",
            "trenemy05_2.lua",
            "trenemy05_3.lua",
            "trenemy06_1.lua",
            "trenemy06_5.lua",
            "trobj01.lua",
            "trobj02.lua",
            "trobj03.lua",
            "trobj04.lua",
            "trobj05.lua",
            "trobj06.lua",
            "战斗_uworld127_大雕.lua",
            "汴京_铁匠1对话.lua",
            "汴京_路人13张寡妇对话.lua",
            "汴京_路人12孙秀才对话.lua",
            "汴京_赌徒1对话.lua",
            "汴京_路人14冬梅对话.lua",
            "汴京_路人3小海对话.lua",
            "汴京_路人16乞丐对话.lua",
            "汴京_路人15刘员外对话.lua",
            "汴京to天忍教.lua",
        ):
            self.assertTrue(any(p.endswith("/" + name) for p in scripts), name)
        self.assertFalse(any(p.startswith("script/task/150skilltask/") for p in scripts))

    def test_sync_idempotent_coordinates_shxt_and_preserves_shared_branches(self) -> None:
        manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
        with tempfile.TemporaryDirectory() as tmp:
            client, server, out = (Path(tmp) / p for p in ("client", "server", "out"))

            for rel in manifest["scripts"]:
                if rel == sync_tianren.TRNPC01:
                    content = (
                        b"if (UTask_world30 == 10) then\n"
                        b"\tUtask_world30 = SetByte(GetTask(30),1,127)\n"
                        b"\tSetTask(30,Uworld30)\n"
                        b"end\n"
                    )
                elif rel == sync_tianren.TRNPC03:
                    content = b"elseif (GetTask(30) == 5) then\n"
                elif rel == sync_tianren.RECRUITER:
                    content = b"function yes() add_tr(GetLevel()) end\n"
                else:
                    content = b"function main() end\n"
                self._put(server, rel, content)
            for folder in manifest["maps"].values():
                self._put(client, f"maps/{folder}.wor", b"[MAIN]\nrect=1,2,3,4\n")
                self._put(client, f"maps/{folder}/v_001/002_region_c.dat", struct.pack("<III", 1, 0, 0))
                self._put(server, f"maps/{folder}/v_001/002_region_s.dat", struct.pack("<III", 1, 0, 0))
            registry = self._init_ini(out, manifest)
            shared_skills = self._put(
                out,
                "server/script/global/skills_table.lua",
                (
                    b"function add_tr(lvl)\n"
                    b"\tif HaveMagic(361) <= 0 then AddMagic(361, 20) end\n"
                    b"\tif HaveMagic(362) <= 0 then AddMagic(362, 20) end\n"
                    b"\tif HaveMagic(391) <= 0 then AddMagic(391) end\n"
                    b"\tif HaveMagic(715) <= 0 then AddMagic(715, 20) end\n"
                    b"\tif HaveMagic(1075) <= 0 then AddMagic(1075, 20) end\n"
                    b"\tif HaveMagic(1076) <= 0 then AddMagic(1076, 20) end\n"
                    b"end\n"
                    b"function add_gb(lvl)\n"
                    b"\tif HaveMagic(714) <= 0 then AddMagic(714, 20) end\n"
                    b"end\n"
                ),
            )
            trnpc08 = self._put(
                out,
                "server/script/中原北区/天忍教/天忍教室内3/npc/trnpc08/trnpc08.lua",
                b"-- keep 123, 1003, 51\nfunction main() end\n",
            )
            beggar = self._put(
                out,
                "server/script/中原北区/汴京/汴京/npc/汴京_路人16乞丐对话.lua",
                b"-- keep GetTask(38)\nfunction main() end\n",
            )
            liu = self._put(
                out,
                "server/script/中原北区/汴京/汴京/npc/汴京_路人15刘员外对话.lua",
                b"-- keep GetTask(30)\nfunction main() end\n",
            )

            self.assertEqual(sync_tianren.main([str(client), str(server), "--output", str(out)]), 0)
            skills_after = shared_skills.read_bytes()
            self.assertNotIn(b"715", skills_after)
            self.assertNotIn(b"1075", skills_after)
            self.assertNotIn(b"1076", skills_after)
            self.assertIn(b"AddMagic(361, 20)", skills_after)
            self.assertIn(b"AddMagic(714, 20)", skills_after)
            self.assertIn(b"function add_tr(lvl)", skills_after)
            self.assertIn(b"1003", trnpc08.read_bytes())
            self.assertIn(b"GetTask(38)", beggar.read_bytes())
            self.assertIn(b"GetTask(30)", liu.read_bytes())
            self.assertEqual(
                sync.check_worldset(registry.read_bytes(), [9] + [int(m) for m in manifest["maps"]]),
                [],
            )
            snapshot = {p.relative_to(out): p.read_bytes() for p in out.rglob("*") if p.is_file()}
            self.assertEqual(sync_tianren.main([str(client), str(server), "--output", str(out)]), 0)
            self.assertEqual(snapshot, {p.relative_to(out): p.read_bytes() for p in out.rglob("*") if p.is_file()})

    def test_missing_source_fails_without_partial_write(self) -> None:
        manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
        with tempfile.TemporaryDirectory() as tmp:
            client, server, out = (Path(tmp) / p for p in ("client", "server", "out"))
            registry = self._init_ini(out, manifest)
            before = registry.read_bytes()
            self.assertEqual(sync_tianren.main([str(client), str(server), "--output", str(out)]), 1)
            self.assertEqual(registry.read_bytes(), before)
            self.assertFalse((out / "server/script").exists())


    def test_patch_only_updates_recruiter_add_tr_trnpc01_and_trnpc03(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "server"
            recruiter = self._put(root, sync_tianren.RECRUITER, b"\xef\xbb\xbfadd_tr(GetLevel())\r\n")
            skills = self._put(
                root,
                sync_tianren.SKILLS_TABLE,
                (
                    b"\xef\xbb\xbf"
                    b"function add_tr(lvl)\r\n"
                    b"\tif (HaveMagic(361) <= 0) then AddMagic(361,20) end\r\n"
                    b"\tif (HaveMagic(362) <= 0) then AddMagic(362,20) end\r\n"
                    b"\tif (HaveMagic(391) <= 0) then AddMagic(391) end\r\n"
                    b"\tif (HaveMagic(715) <= 0) then AddMagic(715,20) end\r\n"
                    b"\tif (HaveMagic(1075) <= 0) then AddMagic(1075,20) end\r\n"
                    b"\tif (HaveMagic(1076) <= 0) then AddMagic(1076,20) end\r\n"
                    b"end\r\n"
                    b"function add_other(lvl)\r\n"
                    b"\tif (HaveMagic(1075) <= 0) then AddMagic(1075,20) end\r\n"
                    b"end\r\n"
                ),
            )
            tr01 = self._put(
                root,
                sync_tianren.TRNPC01,
                (
                    b"\xef\xbb\xbfelseif (UTask_world30 == 10) then\r\n"
                    b"\tUtask_world30 = SetByte(GetTask(30),1,127)\r\n"
                    b"\tSetTask(30,Uworld30)\r\n"
                ),
            )
            tr03 = self._put(
                root,
                sync_tianren.TRNPC03,
                b"\xef\xbb\xbfelseif (GetTask(30) == 5) then\r\n",
            )
            tr08 = self._put(root, sync_tianren.TRNPC08, b"function main() G_TASK:UnknownHook() end\n")
            before = {p: p.read_bytes() for p in root.rglob("*") if p.is_file()}
            self.assertEqual(sync_tianren.main(["--patch-only", str(root)]), 1)
            self.assertEqual(before, {p: p.read_bytes() for p in root.rglob("*") if p.is_file()})
            tr08.write_bytes(b"function main() end\n")
            self.assertEqual(sync_tianren.main(["--patch-only", "--check", str(root)]), 1)
            self.assertEqual(sync_tianren.main(["--patch-only", str(root)]), 0)
            self.assertEqual(recruiter.read_bytes(), b"\xef\xbb\xbfadd_tr(10)\r\n")
            text = skills.read_bytes()
            self.assertTrue(text.startswith(b"\xef\xbb\xbf"))
            self.assertIn(b"AddMagic(361,20)", text)
            tr_part, other_part = text.split(b"function add_other")
            self.assertNotIn(b"715", tr_part)
            self.assertNotIn(b"1075", tr_part)
            self.assertNotIn(b"1076", tr_part)
            self.assertIn(b"1075", other_part)
            self.assertEqual(
                tr01.read_bytes(),
                (
                    b"\xef\xbb\xbfelseif (UTask_world30 == 10) then\r\n"
                    b"\tUworld30 = SetByte(GetTask(30),1,127)\r\n"
                    b"\tSetTask(30,Uworld30)\r\n"
                ),
            )
            self.assertEqual(
                tr03.read_bytes(),
                b"\xef\xbb\xbfelseif (GetByte(GetTask(30),1) == 5) then\r\n",
            )
            self.assertEqual(sync_tianren.main(["--patch-only", "--check", str(root)]), 0)


if __name__ == "__main__":
    unittest.main()
