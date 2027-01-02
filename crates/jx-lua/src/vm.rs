//! Minimal safe wrapper around the statically linked Lua 5.4 VM with Lua 4 compatibility.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr;

use crate::compat::{lua4_compat_source, LUA4_PRELUDE};

pub const LUA_TNUMBER: c_int = 3;
pub const LUA_TSTRING: c_int = 4;
pub const LUA_TFUNCTION: c_int = 6;

extern "C" {
    fn luaL_newstate() -> *mut c_void;
    fn luaL_openlibs(l: *mut c_void);
    fn lua_close(l: *mut c_void);
    fn luaL_loadbufferx(
        l: *mut c_void,
        buff: *const c_char,
        sz: usize,
        name: *const c_char,
        mode: *const c_char,
    ) -> c_int;
    fn lua_pcallk(
        l: *mut c_void,
        nargs: c_int,
        nresults: c_int,
        errfunc: c_int,
        ctx: isize,
        k: *const c_void,
    ) -> c_int;
    fn lua_getglobal(l: *mut c_void, name: *const c_char) -> c_int;
    fn lua_pushlstring(l: *mut c_void, s: *const c_char, len: usize) -> *const c_char;
    fn lua_pushinteger(l: *mut c_void, n: i64);
    fn lua_pushnumber(l: *mut c_void, n: f64);
    fn lua_type(l: *mut c_void, idx: c_int) -> c_int;
    fn lua_tointegerx(l: *mut c_void, idx: c_int, isnum: *mut c_int) -> i64;
    fn lua_tonumberx(l: *mut c_void, idx: c_int, isnum: *mut c_int) -> f64;
    fn lua_tolstring(l: *mut c_void, idx: c_int, len: *mut usize) -> *const c_char;
    fn lua_settop(l: *mut c_void, idx: c_int);
}

/// Strips dangerous standard library functions and globals so untrusted `.lua` scripts
/// cannot execute OS commands, access the filesystem or env vars, load native libraries,
/// or inspect/mutate VM internals.
const LUA_SANDBOX: &str = r#"
if type(os) == "table" then
    local _os_date, _os_time, _os_clock, _os_difftime = os.date, os.time, os.clock, os.difftime
    os = { date = _os_date, time = _os_time, clock = _os_clock, difftime = _os_difftime }
else
    os = {}
end
if type(string) == "table" then
    string.dump = nil
end
io = nil
package = nil
require = nil
debug = nil
dofile = nil
loadfile = nil
load = nil
loadstring = nil
module = nil
collectgarbage = nil
newproxy = nil
coroutine = nil
jit = nil
ffi = nil
"#;

/// One isolated Lua 5.4 state preloaded with [`LUA_SANDBOX`] and [`LUA4_PRELUDE`].
pub struct MiniLua(*mut c_void);

impl MiniLua {
    /// Creates a new sandboxed Lua state with safe standard libraries and the Lua 4 compatibility prelude.
    pub fn new() -> Option<Self> {
        let ptr = unsafe { luaL_newstate() };
        if ptr.is_null() {
            return None;
        }
        unsafe { luaL_openlibs(ptr) };
        let st = Self(ptr);
        st.exec_raw("jx_sandbox", LUA_SANDBOX).ok()?;
        st.exec_raw("jx_prelude", LUA4_PRELUDE).ok()?;
        Some(st)
    }

    /// Executes already-compatible Lua 5.4 text source code (precompiled bytecode is rejected).
    pub fn exec_raw(&self, name: &str, code: &str) -> Result<(), ()> {
        let cname = CString::new(format!("@{name}")).map_err(|_| ())?;
        unsafe {
            let rc = luaL_loadbufferx(
                self.0,
                code.as_ptr() as *const c_char,
                code.len(),
                cname.as_ptr(),
                c"t".as_ptr(),
            );
            if rc != 0 {
                lua_settop(self.0, -2);
                return Err(());
            }
            if lua_pcallk(self.0, 0, 0, 0, 0, ptr::null()) != 0 {
                lua_settop(self.0, -2);
                return Err(());
            }
        }
        Ok(())
    }

    /// Rewrites Lua 4 syntax with [`lua4_compat_source`] and executes it.
    pub fn exec_chunk(&self, name: &str, code: &str) -> Result<(), ()> {
        let rewritten = lua4_compat_source(code);
        self.exec_raw(name, &rewritten)
    }

    /// Pushes global `name` onto the stack and returns true if it is a function.
    pub fn push_global_fn(&self, name: &CStr) -> bool {
        unsafe {
            let ty = lua_getglobal(self.0, name.as_ptr());
            if ty != LUA_TFUNCTION {
                lua_settop(self.0, -2);
                return false;
            }
            true
        }
    }

    pub fn push_str(&self, s: &str) {
        unsafe {
            lua_pushlstring(self.0, s.as_ptr() as *const c_char, s.len());
        }
    }

    pub fn push_int(&self, n: i64) {
        unsafe { lua_pushinteger(self.0, n) };
    }

    pub fn push_num(&self, n: f64) {
        unsafe { lua_pushnumber(self.0, n) };
    }

    /// Calls a function with `nargs` expecting 1 result. Returns false on error (error popped).
    pub fn call_one(&self, nargs: c_int) -> bool {
        unsafe {
            if lua_pcallk(self.0, nargs, 1, 0, 0, ptr::null()) != 0 {
                lua_settop(self.0, -2);
                return false;
            }
            true
        }
    }

    pub fn top_type(&self) -> c_int {
        unsafe { lua_type(self.0, -1) }
    }

    pub fn pop_int(&self) -> Option<i64> {
        unsafe {
            let mut ok: c_int = 0;
            let v = lua_tointegerx(self.0, -1, &mut ok);
            lua_settop(self.0, -2);
            (ok != 0).then_some(v)
        }
    }

    pub fn pop_num(&self) -> Option<f64> {
        unsafe {
            let mut ok: c_int = 0;
            let v = lua_tonumberx(self.0, -1, &mut ok);
            lua_settop(self.0, -2);
            (ok != 0).then_some(v)
        }
    }

    pub fn pop_str(&self) -> Option<String> {
        unsafe {
            let mut len: usize = 0;
            let p = lua_tolstring(self.0, -1, &mut len);
            let out = if p.is_null() {
                None
            } else {
                let bytes = std::slice::from_raw_parts(p as *const u8, len);
                std::str::from_utf8(bytes).ok().map(str::to_string)
            };
            lua_settop(self.0, -2);
            out
        }
    }

    pub fn pop_one(&self) {
        unsafe { lua_settop(self.0, -2) };
    }
}

impl Drop for MiniLua {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { lua_close(self.0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MiniLua;

    #[test]
    fn sandbox_strips_dangerous_globals() {
        let lua = MiniLua::new().expect("MiniLua::new");
        lua.exec_chunk(
            "test_sandbox_globals",
            r#"
            local stripped_globals = {
                "io", "package", "require", "debug",
                "dofile", "loadfile", "load", "loadstring",
                "module", "collectgarbage", "newproxy",
                "coroutine", "jit", "ffi",
            }
            for _, name in ipairs(stripped_globals) do
                assert(_G[name] == nil, name .. " should be nil")
            end

            assert(type(os) == "table", "os should remain a table")
            local stripped_os = {
                "execute", "remove", "rename", "tmpname",
                "getenv", "setlocale", "exit",
            }
            for _, name in ipairs(stripped_os) do
                assert(os[name] == nil, "os." .. name .. " should be nil")
            end

            assert(string.dump == nil, "string.dump should be nil")
            "#,
        )
        .expect("dangerous globals must be stripped");
    }

    #[test]
    fn sandbox_preserves_safe_stdlib_and_prelude() {
        let lua = MiniLua::new().expect("MiniLua::new");
        lua.exec_chunk(
            "test_safe_stdlib",
            r#"
            assert(type(os.time()) == "number" and os.time() > 0)
            assert(type(os.date("%Y")) == "string" and #os.date("%Y") == 4)
            assert(type(os.clock()) == "number")
            assert(os.difftime(10, 4) == 6)

            assert(math.floor(3.7) == 3)
            assert(string.sub("hello", 2, 4) == "ell")
            assert(table.concat({"a", "b"}, "-") == "a-b")

            -- LUA4_PRELUDE helpers relying on os/string/math
            assert(type(date("%Y")) == "string")
            assert(FormatTime2Date() > 20000101)
            assert(strfind("jxonline", "on") == 3)
            assert(floor(9.9) == 9)
            "#,
        )
        .expect("safe stdlib and prelude helpers must work");
    }

    #[test]
    fn rejects_precompiled_bytecode() {
        let lua = MiniLua::new().expect("MiniLua::new");
        let fake_bytecode = "\x1bLua\x54\x00";
        assert!(
            lua.exec_raw("bin_raw", fake_bytecode).is_err(),
            "exec_raw must reject Lua bytecode"
        );
        assert!(
            lua.exec_chunk("bin_chunk", fake_bytecode).is_err(),
            "exec_chunk must reject Lua bytecode"
        );
    }
}
