"""Unit test (không cần data/) cho manifest và đồng bộ nền Côn Lôn (#560)."""
import json
from pathlib import Path
import struct
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sync_kunlun
import sync_quest_data as sync

MANIFEST_PATH = Path(__file__).with_name("kunlun_data_manifest.json")
OUT_OF_SCOPE_MAPS = {"123", "124", "133", "134", "142", "143", "144", "146", "147", "148", "149", "150", "151", "152"}


class KunlunManifestTests(unittest.TestCase):
    def test_departure_patches_are_narrow_and_repeatable(self) -> None:
        source = (
            'function main()\n\told_main()\nend\n'
            'function oldentence()\n'
            '\tlocal tbDes = {"Đái nghệ đầu sư/#daiyitoushi_main(9)", "Khác/common_talk"}\n'
            '\tSay("Hỏi", getn(tbDes), tbDes);\nend\n'
            'function check_skill()\n\tSay("Hỏi",2,"Đi /goff_yes","Không /no")\nend\n'
            'function common_talk()\n\tSay("Giữ nguyên",2,"Đi /goff_yes","Không /no")\nend\n'
        ).encode()
        patched = sync_kunlun.patch_xuanjizi_bytes(source)
        self.assertNotIn(b"daiyitoushi_main", patched)
        self.assertIn(b'function oldentence()\n\tcommon_talk()', patched)
        self.assertEqual(patched.count(b"/goff_yes"), 1)
        self.assertEqual(sync_kunlun.patch_xuanjizi_bytes(patched), patched)
        chest = 'Talk("Không có 5 chiếc chìa khóa kia, bạn không thể mở được rương để lấy đá ")'.encode()
        fixed = sync_kunlun.patch_l60_chest(chest)
        self.assertIn(b'Talk(1,"",', fixed)
        self.assertEqual(sync_kunlun.patch_l60_chest(fixed), fixed)
        with self.assertRaises(sync.SyncError):
            sync_kunlun.patch_l60_chest(b"function main() end")

    def _run_main(self, client: Path, server: Path, out: Path, *extra: str) -> int:
        args = ["sync_kunlun", str(client), str(server), "--output", str(out), *extra]
        with patch("sys.argv", args):
            return sync.main(MANIFEST_PATH)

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

    def test_manifest_scope_excludes_rooms_and_issue_365(self) -> None:
        manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
        maps = manifest["maps"]
        scripts = manifest["scripts"]

        self.assertEqual(len(scripts), len(set(scripts)))
        self.assertTrue(set(maps).isdisjoint(OUT_OF_SCOPE_MAPS))
        for required in ("122", "125", "126", "127", "128", "129", "130", "131", "132", "135", "136", "137", "138", "139", "140", "141", "145", "228"):
            self.assertIn(required, maps)
        for name in (
            "昆仑接引弟子.lua",
            "战斗_kll10_动物.lua",
            "战斗_kll20_土匪.lua",
            "战斗_kll30_雪豹.lua",
            "路人_kll60_老者.lua",
            "战斗_kll60_中原山贼首领.lua",
            "战斗_kll60_西南山贼首领.lua",
            "战斗_kll60_江南山贼首领.lua",
            "战斗_kll60_西北山贼首领.lua",
            "战斗_kll60_山贼首领.lua",
            "捡拾_kll60_宝箱.lua",
        ):
            self.assertTrue(any(p.endswith("/" + name) for p in scripts), name)
        self.assertFalse(any(p.startswith("script/task/150skilltask/") for p in scripts))

    def test_sync_idempotent_and_preserves_other_schools(self) -> None:
        manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
        with tempfile.TemporaryDirectory() as tmp:
            client, server, out = (Path(tmp) / p for p in ("client", "server", "out"))

            for rel in manifest["scripts"]:
                self._put(server, rel, b"function main() end\n")
            for folder in manifest["maps"].values():
                self._put(client, f"maps/{folder}.wor", b"[MAIN]\nrect=1,2,3,4\n")
                self._put(client, f"maps/{folder}/v_001/002_region_c.dat", struct.pack("<III", 1, 0, 0))
                self._put(server, f"maps/{folder}/v_001/002_region_s.dat", struct.pack("<III", 1, 0, 0))
            registry = self._init_ini(out, manifest)
            other = self._put(out, "server/script/other_school.lua", b"keep me")
            shared = self._put(out, "server/script/global/skills_table.lua", b"function add_kl() end\n")

            self.assertEqual(self._run_main(client, server, out), 0)
            self.assertEqual(other.read_bytes(), b"keep me")
            self.assertEqual(shared.read_bytes(), b"function add_kl() end\n")
            self.assertEqual(
                sync.check_worldset(registry.read_bytes(), [9] + [int(m) for m in manifest["maps"]]),
                [],
            )
            snapshot = {p.relative_to(out): p.read_bytes() for p in out.rglob("*") if p.is_file()}
            # Lần 2 không ghi thêm thay đổi.
            self.assertEqual(self._run_main(client, server, out), 0)
            self.assertEqual(snapshot, {p.relative_to(out): p.read_bytes() for p in out.rglob("*") if p.is_file()})

    def test_missing_source_fails_without_partial_write(self) -> None:
        manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
        with tempfile.TemporaryDirectory() as tmp:
            client, server, out = (Path(tmp) / p for p in ("client", "server", "out"))
            registry = self._init_ini(out, manifest)
            before = registry.read_bytes()
            self.assertEqual(self._run_main(client, server, out), 1)
            self.assertEqual(registry.read_bytes(), before)
            self.assertFalse((out / "server/script").exists())

    def test_patch_recruiter_and_add_kl_shxt_only_touches_kunlun(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            srv = Path(tmp)
            rec = self._put(
                srv,
                sync_kunlun.RECRUITER,
                (
                    "\ufefffunction go()\r\n\tadd_kl(GetLevel())\r\nend;\r\n"
                    "function kl_check_yes()\r\n\tif (GetSeries() ~= 2) then end\r\nend;\r\n"
                ).encode("utf-8"),
            )
            st = self._put(
                srv,
                sync_kunlun.SKILLS_TABLE,
                (
                    "\ufefftbAllSkill = {\r\n"
                    "\ttianwang = {\r\n\t\t[9] = {322,323,325,708},\r\n\t},\r\n"
                    "\tkunlun = {\r\n\t\t[7] = {182,275,630},\r\n\t\t[9] = {372,375,394,717},\r\n\t},\r\n"
                    "}\r\n"
                    "function add_tw(lvl)\r\n"
                    "\tif (HaveMagic(708) <= 0) then AddMagic(708,20) end\r\n"
                    "end\r\n"
                    "function add_kl(lvl)\r\n"
                    "\tif (lvl >= 70) then\r\n\t\tif (HaveMagic(630) == -1) then AddMagic(630); end\r\n\tend\r\n"
                    "\tif (lvl >= 90) then\r\n"
                    "\t\tif (HaveMagic(372) <= 0) then AddMagic(372,20) end\r\n"
                    "\t\tif (HaveMagic(375) <= 0) then AddMagic(375,20) end\r\n"
                    "\t\tif (HaveMagic(394) <= 0) then AddMagic(394) end\r\n"
                    "\t\tif (HaveMagic(717) <= 0) then AddMagic(717,20) end\r\n"
                    "\t\tif (HaveMagic(1080) <= 0) then AddMagic(1080,20) end\r\n"
                    "\t\tif (HaveMagic(1081) <= 0) then AddMagic(1081,20) end\r\n"
                    "\tend\r\n"
                    "end\r\n"
                ).encode("utf-8"),
            )
            self._put(srv, sync_kunlun.TONG_XIYAN, b"function main()\n\t-- SHXT #564: di thang vao old_main().\n\told_main()\nend\nfunction old_main()\nend\n")
            self._put(srv, sync_kunlun.XUANJIZI, b"function main()\n\t-- SHXT #564: di thang vao common_talk().\n\tcommon_talk()\nend\nfunction common_talk()\nend\nfunction check_skill()\nend\n")
            self._put(srv, sync_kunlun.L60_CHEST, 'Talk(1,"","Không có 5 chiếc chìa khóa kia, bạn không thể mở được rương để lấy đá ")'.encode())
            self._put(srv, sync_kunlun.SNOW_LEOPARD, b"if (GetItemCount(111) < 3) then end\n")
            self.assertEqual(len(sync_kunlun.apply_local_patches(srv)), 3)
            rec_text = rec.read_bytes().decode("utf-8-sig")
            self.assertIn("add_kl(10)", rec_text)
            self.assertNotIn("add_kl(GetLevel())", rec_text)
            self.assertNotIn("GetSeries() ~= 2", rec_text)
            self.assertTrue(rec.read_bytes().startswith(b"\xef\xbb\xbf"))

            st_text = st.read_bytes().decode("utf-8-sig")
            self.assertIn("AddMagic(630)", st_text)
            for post in ("717", "1080", "1081"):
                self.assertNotIn(post, st_text)
            # Không chạm Thiên Vương
            self.assertIn("{322,323,325,708}", st_text)
            self.assertIn("AddMagic(708,20)", st_text)
            # Chạy lại idempotent
            self.assertEqual(sync_kunlun.apply_local_patches(srv), [])

    def test_patch_tong_xiyan_and_xuanjizi_remove_post_shxt_hooks(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            srv = Path(tmp)
            self._put(srv, sync_kunlun.RECRUITER, b"function go()\n\tadd_kl(10)\nend;\nfunction kl_check_yes()\n\t-- SHXT #563: da vo hieu hoa ma sao chep sai tu Nga My.\nend;\n")
            self._put(srv, sync_kunlun.SKILLS_TABLE, b"function add_kl(lvl)\n\tAddMagic(630)\n\tAddMagic(372,20)\n\tAddMagic(375,20)\n\tAddMagic(394)\nend\n")
            self._put(srv, sync_kunlun.SNOW_LEOPARD, b"if (GetItemCount(111) < 3) then end\n")
            tx = self._put(
                srv,
                sync_kunlun.TONG_XIYAN,
                (
                    '\ufeffInclude("\\\\script\\\\misc\\\\eventsys\\\\eventsys.lua")\r\n'
                    'Include("\\\\script\\\\dailogsys\\\\dailog.lua")\r\n'
                    'function main()\r\n\tEventSys:GetType("AddNpcOption"):OnEvent()\r\nend\r\n'
                    'function old_main()\r\nend\r\n'
                ).encode("utf-8"),
            )
            xz = self._put(
                srv,
                sync_kunlun.XUANJIZI,
                (
                    '\ufeffInclude("\\\\script\\\\task\\\\lv120skill\\\\head.lua")\r\n'
                    'Include("\\\\script\\\\misc\\\\daiyitoushi\\\\toushi_function.lua")\r\n'
                    '-- [stripped] Include("\\\\script\\\\task\\\\150skilltask\\\\g_task.lua")\r\n'
                    'Include("\\\\script\\\\dailogsys\\\\g_dialog.lua")\r\n'
                    'function main()\r\n\tG_TASK:OnMessage("Côn Lôn", tbDailog, "DialogWithNpc")\r\nend\r\n'
                    'function common_talk()\r\nend\r\nfunction check_skill()\r\nend\r\n'
                ).encode("utf-8"),
            )
            self._put(srv, sync_kunlun.L60_CHEST, 'Talk(1,"","Không có 5 chiếc chìa khóa kia, bạn không thể mở được rương để lấy đá ")'.encode())
            self.assertEqual(len(sync_kunlun.apply_local_patches(srv)), 2)
            tx_text = tx.read_bytes().decode("utf-8-sig")
            self.assertNotIn("EventSys", tx_text)
            self.assertIn("old_main()", tx_text)
            xz_text = xz.read_bytes().decode("utf-8-sig")
            self.assertNotIn("G_TASK", xz_text)
            self.assertNotIn("lv120skill", xz_text)
            self.assertNotIn("daiyitoushi", xz_text)
            self.assertIn("common_talk()", xz_text)
            self.assertEqual(sync_kunlun.apply_local_patches(srv), [])


    def test_patch_snow_leopard_uses_numeric_item_id_111(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            srv = Path(tmp)
            self._put(srv, sync_kunlun.RECRUITER, b"function go()\n\tadd_kl(10)\nend;\nfunction kl_check_yes()\n\t-- SHXT #563: da vo hieu hoa ma sao chep sai tu Nga My.\nend;\n")
            self._put(srv, sync_kunlun.SKILLS_TABLE, b"function add_kl(lvl)\n\tAddMagic(630)\n\tAddMagic(372,20)\n\tAddMagic(375,20)\n\tAddMagic(394)\nend\n")
            self._put(srv, sync_kunlun.TONG_XIYAN, b"function main()\n\t-- SHXT #564: di thang vao old_main().\n\told_main()\nend\nfunction old_main()\nend\n")
            self._put(srv, sync_kunlun.XUANJIZI, b"function main()\n\t-- SHXT #564: di thang vao common_talk().\n\tcommon_talk()\nend\nfunction common_talk()\nend\nfunction check_skill()\nend\n")
            self._put(srv, sync_kunlun.L60_CHEST, 'Talk(1,"","Không có 5 chiếc chìa khóa kia, bạn không thể mở được rương để lấy đá ")'.encode())
            sl = self._put(
                srv,
                sync_kunlun.SNOW_LEOPARD,
                '\ufeffif (GetItemCount("Dạ Minh Châu") < 3) then\r\n\tAddEventItem(111)\r\nend\r\n'.encode("utf-8"),
            )
            self.assertEqual(sync_kunlun.apply_local_patches(srv, check=True), [sync_kunlun.XUANJIZI, sync_kunlun.SNOW_LEOPARD])
            self.assertEqual(sync_kunlun.apply_local_patches(srv), [sync_kunlun.XUANJIZI, sync_kunlun.SNOW_LEOPARD])
            self.assertTrue(sl.read_bytes().startswith(b"\xef\xbb\xbf"))
            self.assertIn(b"GetItemCount(111) < 3", sl.read_bytes())
            self.assertEqual(sync_kunlun.apply_local_patches(srv), [])


if __name__ == "__main__":
    unittest.main()
