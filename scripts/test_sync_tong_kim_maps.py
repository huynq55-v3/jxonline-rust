"""Unit tests (không cần data/) cho scripts/sync_tong_kim_maps.py."""
from pathlib import Path
import struct
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sync_tong_kim_maps as tk


def fake_region() -> bytes:
    return struct.pack("<III", 1, 0, 0)


class TongKimSyncTests(unittest.TestCase):
    def _seed_data(self, root: Path) -> None:
        (root / "server/settings").mkdir(parents=True)
        (root / "server/maps").mkdir(parents=True)
        (root / "client/maps").mkdir(parents=True)
        ml = ["[List]"]
        ws = ["[Init]", f"Count={len(tk.TONG_KIM_MAPS) - 3}", "[World]"]
        idx = 0
        for mid in tk.TONG_KIM_MAPS:
            if mid in tk.PINGYUAN_DUEL_MAPS:
                rel = tk.PINGYUAN_DUEL_REL
            elif mid in tk.MILIN_MAPS:
                rel = tk.MILIN_REL
            else:
                rel = f"特殊用地/test_{mid}"
            ml.append(f"{mid}={rel.replace('/', chr(92))}")
            ml.append(f"{mid}_name=Map {mid}")
            s_wor = root / "server/maps" / f"{rel}.wor"
            c_wor = root / "client/maps" / f"{rel}.wor"
            c_wor.parent.mkdir(parents=True, exist_ok=True)
            c_wor.write_text("[MAIN]\nrect=95,95,100,99\n", encoding="utf-8")
            c_reg = root / "client/maps" / rel / "v_095/095_region_c.dat"
            if mid not in tk.PINGYUAN_DUEL_MAPS:
                c_reg.parent.mkdir(parents=True, exist_ok=True)
                c_reg.write_bytes(fake_region())
            if mid not in tk.MILIN_MAPS:
                s_wor.parent.mkdir(parents=True, exist_ok=True)
                s_wor.write_text("[MAIN]\nrect=95,95,100,99\n", encoding="utf-8")
                s_reg = root / "server/maps" / rel / "v_095/095_region_s.dat"
                s_reg.parent.mkdir(parents=True, exist_ok=True)
                s_reg.write_bytes(fake_region())
                ws.append(f"World{idx:02d}={mid}")
                idx += 1
        (root / "server/settings/maplist.ini").write_text("\n".join(ml) + "\n", encoding="utf-8")
        (root / "server/maps/worldset.ini").write_text("\n".join(ws) + "\n", encoding="utf-8")

    def test_sync_copies_357_reports_381_blocker_and_is_idempotent(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            data = Path(tmp) / "data"
            cli = Path(tmp) / "client_src"
            self._seed_data(data)
            src_reg = cli / "maps" / tk.PINGYUAN_DUEL_REL / "v_097/099_region_c.dat"
            src_reg.parent.mkdir(parents=True)
            src_reg.write_bytes(fake_region())

            first = tk.sync(data, client_dir=cli)
            self.assertEqual(first["copied_client"], 1)
            self.assertEqual(first["registered"], [])
            self.assertEqual(len(first["blockers"]), 3)

            second = tk.sync(data, client_dir=cli)
            self.assertEqual(second["copied_client"], 0)
            self.assertEqual(second["copied_server"], 0)
            self.assertEqual(second["registered"], [])
            self.assertEqual(second["blockers"], first["blockers"])

    def test_register_milin_when_server_regions_exist(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            data = Path(tmp) / "data"
            srv = Path(tmp) / "server_src"
            self._seed_data(data)
            wor = srv / "maps" / f"{tk.MILIN_REL}.wor"
            wor.parent.mkdir(parents=True)
            wor.write_text("[MAIN]\nrect=97,78,132,102\n", encoding="utf-8")
            sreg = srv / "maps" / tk.MILIN_REL / "v_097/100_region_s.dat"
            sreg.parent.mkdir(parents=True)
            sreg.write_bytes(fake_region())

            first = tk.sync(data, server_dir=srv)
            self.assertEqual(first["copied_server"], 1)
            self.assertEqual(first["registered"], [381, 382, 383])

            second = tk.sync(data, server_dir=srv)
            self.assertEqual(second["copied_server"], 0)
            self.assertEqual(second["registered"], [])
            count, entries = tk.parse_worldset((data / "server/maps/worldset.ini").read_bytes())
            self.assertEqual(count, len(tk.TONG_KIM_MAPS))
            self.assertEqual(len(entries), len(tk.TONG_KIM_MAPS))

    def test_resumes_partial_357_fixes_reversed_wor_and_copies_missing_wor(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            data = Path(tmp) / "data"
            cli = Path(tmp) / "client_src"
            self._seed_data(data)

            # Client .wor reversed rect should be repaired from server .wor.
            c_wor = data / "client/maps" / f"{tk.PINGYUAN_DUEL_REL}.wor"
            c_wor.write_text("[MAIN]\nrect=95,94,100,80\n", encoding="utf-8")

            # Seed partial extraction (1 of 2 files already present).
            existing = data / "client/maps" / tk.PINGYUAN_DUEL_REL / "v_095/095_region_c.dat"
            existing.parent.mkdir(parents=True, exist_ok=True)
            existing.write_bytes(fake_region())
            for rel in ("v_095/095_region_c.dat", "v_097/099_region_c.dat"):
                p = cli / "maps" / tk.PINGYUAN_DUEL_REL / rel
                p.parent.mkdir(parents=True, exist_ok=True)
                p.write_bytes(fake_region())

            res = tk.sync(data, client_dir=cli)
            self.assertEqual(res["copied_client"], 1)
            self.assertEqual(tk.parse_wor_rect(c_wor.read_bytes()), (95, 95, 100, 99))

            # Missing client .wor entirely should be copied from server .wor.
            c_wor.unlink()
            res2 = tk.sync(data, client_dir=cli)
            self.assertEqual(res2["copied_client"], 0)
            self.assertTrue(c_wor.is_file())
            self.assertEqual(tk.parse_wor_rect(c_wor.read_bytes()), (95, 95, 100, 99))

    def test_check_exit_codes_for_other_maps_and_milin(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            data = Path(tmp) / "data"
            self._seed_data(data)
            # Missing 357-359 client regions -> exit 1.
            self.assertEqual(tk.main(["--data-root", str(data), "--check"]), 1)

            # Fill 357-359 client region -> all 51 registered maps OK -> exit 0 (381-383 blocker allowed).
            c_reg = data / "client/maps" / tk.PINGYUAN_DUEL_REL / "v_095/095_region_c.dat"
            c_reg.parent.mkdir(parents=True, exist_ok=True)
            c_reg.write_bytes(fake_region())
            self.assertEqual(tk.main(["--data-root", str(data), "--check"]), 0)

            # Removing a region from map 44 (one of the other 48 maps) -> exit 1.
            (data / "server/maps/特殊用地/test_44/v_095/095_region_s.dat").unlink()
            self.assertEqual(tk.main(["--data-root", str(data), "--check"]), 1)

            # Blocker wording should omit "chưa đăng ký WorldSet.ini" if in_worldset is True.
            ws = data / "server/maps/worldset.ini"
            updated_ws, _ = tk.add_worlds(ws.read_bytes(), [381])
            ws.write_bytes(updated_ws)
            res = tk.sync(data, check_only=True)
            b381 = next(b for b in res["blockers"] if b.startswith("Map 381 "))
            self.assertNotIn("chưa đăng ký WorldSet.ini", b381)


if __name__ == "__main__":
    unittest.main()
