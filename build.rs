//! With `gizlet-os`, raylib-sys links a raylib built elsewhere: Gizlet
//! runtime 1's libraylib.so, in the directory GIZLET_RAYLIB_LIB names.

fn main() {
    println!("cargo:rerun-if-env-changed=GIZLET_RAYLIB_LIB");
    println!("cargo:rerun-if-changed=content");
    println!("cargo:rerun-if-changed=data");
    if let Ok(target) = std::env::var("TARGET") {
        println!("cargo:rustc-env=LW_TARGET={target}");
    }
    if std::env::var_os("CARGO_FEATURE_GIZLET_OS").is_none() {
        return;
    }
    if let Some(dir) = std::env::var_os("GIZLET_RAYLIB_LIB") {
        println!("cargo:rustc-link-search=native={}", dir.to_string_lossy());
    }
}
