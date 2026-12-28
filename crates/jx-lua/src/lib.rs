//! Lua 5.4 as a static library. A program may have only one copy of it, so every crate that
//! calls Lua links this one: `use jx_lua as _;`.

#[cfg(test)]
mod tests {
    use std::ffi::{c_char, c_int, c_void};

    extern "C" {
        fn luaL_newstate() -> *mut c_void;
        fn lua_close(l: *mut c_void);
        fn luaL_loadstring(l: *mut c_void, code: *const c_char) -> c_int;
        fn lua_callk(l: *mut c_void, args: c_int, results: c_int, ctx: isize, k: *const c_void);
        fn lua_tointegerx(l: *mut c_void, idx: c_int, isnum: *mut c_int) -> i64;
    }

    #[test]
    fn lua_runs() {
        unsafe {
            let l = luaL_newstate();
            assert!(!l.is_null());
            assert_eq!(luaL_loadstring(l, c"return 6 * 7".as_ptr()), 0);
            lua_callk(l, 0, 1, 0, std::ptr::null());
            assert_eq!(lua_tointegerx(l, -1, std::ptr::null_mut()), 42);
            lua_close(l);
        }
    }
}
