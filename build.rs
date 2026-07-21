use std::env;
use std::path::PathBuf;

fn main() {
    let ecl_home = env::var("ECL_HOME").expect("ECL_HOME must be set (use the dev shell)");

    println!("cargo:rustc-link-search={ecl_home}/lib");
    println!("cargo:rustc-link-lib=ecl");

    let bindings = bindgen::Builder::default()
        .header(format!("{ecl_home}/include/ecl/ecl.h"))
        .clang_arg(format!("-I{ecl_home}/include"))
        // Only generate bindings for the ECL public API
        .allowlist_function("cl_boot")
        .allowlist_function("cl_shutdown")
        .allowlist_function("cl_eval")
        .allowlist_function("cl_read_from_string")
        .allowlist_function("ecl_make_simple_base_string")
        .allowlist_function("ecl_base_string_pointer_safe")
        .allowlist_function("cl_print")
        .allowlist_function("cl_funcall")
        .allowlist_function("cl_symbol_function")
        .allowlist_function("ecl_make_single_float")
        .allowlist_function("ecl_to_float")
        .allowlist_type("cl_object")
        .allowlist_type("cl_env_ptr")
        .layout_tests(false)
        .generate()
        .expect("failed to generate ECL bindings");

    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    bindings.write_to_file(out.join("ecl_bindings.rs")).unwrap();
}
