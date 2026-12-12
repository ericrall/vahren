fn main() {
    println!("cargo:rerun-if-changed=src/vahren_dp_keychain.m");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "macos" {
        return;
    }

    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR not set");
    let obj_path = format!("{out_dir}/vahren_dp_keychain.o");
    let lib_path = format!("{out_dir}/libvahren_dp_keychain.a");

    let status = std::process::Command::new("clang")
        .args([
            "-c",
            "-fobjc-arc",
            "-O2",
            "-Wall",
            "-Wextra",
            "-Werror",
            "src/vahren_dp_keychain.m",
            "-o",
            &obj_path,
        ])
        .status()
        .expect("failed to launch clang for vahren-macos-keychain");
    assert!(status.success(), "clang failed compiling vahren_dp_keychain.m");

    let ar_status = std::process::Command::new("ar")
        .args(["rcs", &lib_path, &obj_path])
        .status()
        .expect("failed to launch ar for vahren-macos-keychain");
    assert!(ar_status.success(), "ar failed archiving libvahren_dp_keychain.a");

    println!("cargo:rustc-link-search=native={out_dir}");
    println!("cargo:rustc-link-lib=static=vahren_dp_keychain");
    println!("cargo:rustc-link-lib=framework=Foundation");
    println!("cargo:rustc-link-lib=framework=Security");
    println!("cargo:rustc-link-lib=framework=LocalAuthentication");
}
