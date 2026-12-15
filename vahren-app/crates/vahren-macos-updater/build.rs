fn main() {
    println!("cargo:rerun-if-changed=src/vahren_sparkle.m");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "macos" {
        return;
    }

    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
    let obj_path = format!("{out_dir}/vahren_sparkle.o");
    let lib_path = format!("{out_dir}/libvahren_sparkle.a");

    let status = std::process::Command::new("clang")
        .args([
            "-c",
            "-fobjc-arc",
            "-O2",
            "-Wall",
            "-Wextra",
            "-Werror",
            "src/vahren_sparkle.m",
            "-o",
            &obj_path,
        ])
        .status()
        .expect("failed to launch clang for vahren-macos-updater");
    assert!(status.success(), "clang failed compiling vahren_sparkle.m");

    let ar_status = std::process::Command::new("ar")
        .args(["rcs", &lib_path, &obj_path])
        .status()
        .expect("failed to launch ar for vahren-macos-updater");
    assert!(ar_status.success(), "ar failed archiving libvahren_sparkle.a");

    println!("cargo:rustc-link-search=native={out_dir}");
    println!("cargo:rustc-link-lib=static=vahren_sparkle");
    println!("cargo:rustc-link-lib=framework=Foundation");
    println!("cargo:rustc-link-lib=framework=AppKit");
}
