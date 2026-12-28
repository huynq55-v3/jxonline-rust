fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // Compile the vendored Lua 5.4, so that no program needs liblua5.4 at run time.
    lua_src::Build::new()
        .build(lua_src::Lua54)
        .print_cargo_metadata();
}
