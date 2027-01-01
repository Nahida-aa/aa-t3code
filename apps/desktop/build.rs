fn main() {
    println!("cargo::rustc-check-cfg=cfg(has_libsecret)");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux")
        && pkg_config::probe_library("libsecret-1").is_ok()
    {
        println!("cargo:rustc-cfg=has_libsecret");
    }
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
}
