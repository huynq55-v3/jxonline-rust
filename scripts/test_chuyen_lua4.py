import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from chuyen_lua4 import check, convert


class ChuyenLua4Test(unittest.TestCase):
    def test_chuoi_chu_thich_va_phep_chia_du(self):
        source = '''local s = "/* %x */" -- %x strfind(a)
local n = a % b
/* ]]=] ghi chú */
return %value
'''
        result = convert(source)
        self.assertIn('"/* %x */" -- %x strfind(a)', result)
        self.assertIn("a % b", result)
        self.assertIn("--[==[ ]]=] ghi chú ]==]", result)
        self.assertIn("return value", result)
        self.assertEqual(convert(result), result)

    def test_vong_lap_va_iterator(self):
        source = """for k,v in tbl do print(k,v) end
for k,v in pairs(tbl) do end
for k,v in ipairs(tbl) do end
for k,v in next, tbl do end
for k,v in factory() do end
"""
        result = convert(source)
        self.assertIn("in pairs(tbl) do", result)
        self.assertEqual(result.count("in pairs(tbl) do"), 2)
        self.assertIn("in ipairs(tbl) do", result)
        self.assertIn("in next, tbl do", result)
        self.assertIn("in factory() do", result)
        self.assertEqual(convert(result), result)

    def test_pham_vi_ten_va_truong(self):
        source = """local strfind = function(a) return a end
strfind("a")
do local strlen = function(x) return x end; strlen("x") end
strlen("x")
obj.strsub("a"); obj:format("x")
"""
        result = convert(source)
        self.assertIn('strfind("a")', result)
        self.assertIn('strlen("x") end', result)
        self.assertIn('string.len("x")', result)
        self.assertIn('obj.strsub("a"); obj:format("x")', result)
        self.assertEqual(convert(result), result)

    def test_vararg_long_nhau(self):
        source = """function f(...)
  local function g(...) return arg.n end
  return arg.n, g(...)
end
function h(arg) return arg.n end
"""
        result = convert(source)
        self.assertEqual(result.count("local arg = {...}"), 2)
        self.assertIn("function h(arg) return arg.n end", result)
        self.assertEqual(convert(result), result)

    def test_thu_vien(self):
        result = convert("return strsub(s,1,2), floor(x), getglobal(n), call(f,a), getn(t)")
        for expected in ("string.sub", "math.floor", "_G[n]", "table.unpack", "t.n or #t"):
            self.assertIn(expected, result)
        self.assertEqual(convert(result), result)

    def test_vong_lap_duong_dan_bang_va_upvalue(self):
        source = """for k, v in %tbl do end
for k, v in self.tb[k] do end
for k, v in self.tb do end
for k, v in self.iter() do end
for k, v in a, b do end
for k, v in pairs(self.tb) do end
"""
        result = convert(source)
        for expected in ("pairs(tbl)", "pairs(self.tb[k])", "pairs(self.tb)",
                         "in self.iter()", "in a, b", "in pairs(self.tb)"):
            self.assertIn(expected, result)
        self.assertEqual(convert(result), result)

    @unittest.skipUnless(shutil.which("lua5.4"), "cần lua5.4")
    def test_chay_helper_sau_lenh_va_gia_tri_nil(self):
        source = """local t = {}
tinsert(t, 3)
call(function(x) tinsert(t, x) end, {4})
local old = t[1]
call(function() end, nil)
local function argc(...) return select("#", ...) end
assert(old == 3 and t[2] == 4)
assert(getn(nil) == 0 and getn({1, 2}) == 2)
assert(call(argc, nil) == 0)
assert(call(argc, {1, nil, n = 2}) == 2)
assert(getglobal("_VERSION") == "Lua 5.4")
"""
        result = convert(source)
        self.assertEqual(convert(result), result)
        run = subprocess.run(["lua5.4", "-"], input=result, text=True, capture_output=True)
        self.assertEqual(run.returncode, 0, run.stderr)

    def test_ten_helper_khong_trung(self):
        result = convert("local __jx_lua4_getn = 1; return getn(nil)")
        self.assertIn("local __jx_lua4_getn_ = function", result)
        self.assertEqual(convert(result), result)

    @unittest.skipUnless(shutil.which("luac5.4"), "cần luac5.4")
    def test_bom_truoc_helper(self):
        bom = bytes.fromhex("efbbbf").decode("latin1")
        result = convert(bom + "return getn(nil)")
        self.assertTrue(result.startswith(bom + "local "))
        self.assertIsNone(check(result, "luac5.4"))
        self.assertEqual(convert(result), result)

    def test_ngoac_va_modulo(self):
        source = 'function f() %x() end\nlocal n = t[%idx]\nlocal m = a % b\n'
        result = convert(source)
        self.assertIn("function f() x() end", result)
        self.assertIn("t[idx]", result)
        self.assertIn("a % b", result)
        self.assertEqual(convert(result), result)

    def test_duong_dan_escape(self):
        source = 'local p = "' + chr(92) + 'BingoMachine' + chr(92) + 'Config"'
        expected = 'local p = "' + chr(92) * 2 + 'BingoMachine' + chr(92) * 2 + 'Config"'
        result = convert(source)
        self.assertEqual(result, expected)
        self.assertEqual(convert(result), result)

    @unittest.skipUnless(shutil.which("luac5.4"), "cần luac5.4")
    def test_che_do_kiem_tra_va_ghi(self):
        script = Path(__file__).with_name("chuyen_lua4.py")
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "test.lua"
            original = b"return strsub('abc', 1, 2)\n"
            path.write_bytes(original)
            command = [sys.executable, str(script)]
            subprocess.run(command + ["--kiem-tra", str(path)], check=True, capture_output=True)
            self.assertEqual(path.read_bytes(), original)
            subprocess.run(command + ["--ghi", str(path)], check=True, capture_output=True)
            self.assertIn(b"string.sub", path.read_bytes())
            bad = b"function ("
            path.write_bytes(bad)
            self.assertNotEqual(subprocess.run(command + ["--ghi", str(path)], capture_output=True).returncode, 0)
            self.assertEqual(path.read_bytes(), bad)

    @unittest.skipUnless(shutil.which("luac5.4"), "cần luac5.4")
    def test_kiem_tra_parser(self):
        result = convert("function f(...) for k,v in tbl do print(%x, arg.n) end end")
        self.assertIsNone(check(result, "luac5.4"))
        self.assertIsNotNone(check("function (", "luac5.4"))


if __name__ == "__main__":
    unittest.main()
