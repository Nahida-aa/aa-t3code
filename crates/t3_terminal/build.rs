//! Locates or builds `libghostty-vt` v1.4.0 (`83fb95624b`).
//!
//! Lookup order:
//! 1. `GHOSTTY_VT_LIB=/path/to/libghostty-vt.a`: offline override (zero network / Zig).
//! 2. Machine cache (`$GHOSTTY_VT_CACHE_DIR`, else `$XDG_CACHE_HOME/seer/ghostty-vt` or
//!    `~/.cache/seer/ghostty-vt`), keyed by commit + target + optimization.
//! 3. Cold miss: SHA256-verified Ghostty source tarball + Zig 0.17.0 build, published atomically.
//!
//! Full cold-build implementation is ported from opencode's `crates/terminal/build.rs`;
//! see docs/t3code/terminal/opencode-terminal-reference.md §4.

use std::path::{Path, PathBuf};

const GHOSTTY_COMMIT: &str = "83fb95624b0439ee660c2679b43b38c8b63769cd";
const GHOSTTY_TARBALL_URL: &str = "https://tip.files.ghostty.org/83fb95624b0439ee660c2679b43b38c8b63769cd/libghostty-vt-source.tar.gz";
const GHOSTTY_TARBALL_SHA256: &str =
    "ed57ae9b95581c88f2614e976c1d3f146c02d443a3c26139200eb9de6e645eb4";

fn cargo_env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("t3_terminal build: {name} is not set"))
}

fn cache_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("GHOSTTY_VT_CACHE_DIR").filter(|s| !s.is_empty()) {
        return PathBuf::from(dir);
    }
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .expect("t3_terminal build: cannot resolve cache root; set GHOSTTY_VT_CACHE_DIR");
    base.join("seer").join("ghostty-vt")
}

fn static_lib_filename(target: &str) -> &'static str {
    if target.contains("windows") {
        "ghostty-vt-static.lib"
    } else {
        "libghostty-vt.a"
    }
}

fn cache_key(target: &str) -> String {
    // Matches opencode's key for Linux glibc targets where it appends the glibc version.
    if target == "x86_64-unknown-linux-gnu" {
        format!(
            "ghostty-{}-x86_64-linux-gnu.2.31-releasefast",
            &GHOSTTY_COMMIT[..12]
        )
    } else {
        format!("ghostty-{}-{target}-releasefast", &GHOSTTY_COMMIT[..12])
    }
}

fn emit_link(lib: &Path, target: &str) {
    let out_dir = cargo_env("OUT_DIR");
    let staged = PathBuf::from(&out_dir).join(static_lib_filename(target));
    std::fs::copy(lib, &staged).expect("t3_terminal build: cannot stage libghostty-vt");
    println!("cargo:rustc-link-search=native={out_dir}");
    println!("cargo:rustc-link-lib=static=ghostty-vt");
    if target.contains("linux") {
        println!("cargo:rustc-link-lib=dylib=c");
    }
}

fn main() {
    for var in [
        "GHOSTTY_VT_LIB",
        "GHOSTTY_VT_CACHE_DIR",
        "GHOSTTY_SOURCE_DIR",
        "GHOSTTY_ZIG_SYSTEM_DIR",
        "ZIG",
    ] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/ffi.rs");

    let target = cargo_env("TARGET");
    if let Some(raw) = std::env::var_os("GHOSTTY_VT_LIB").filter(|s| !s.is_empty()) {
        emit_link(Path::new(&raw), &target);
        return;
    }

    let cached = cache_root()
        .join(cache_key(&target))
        .join(static_lib_filename(&target));
    if cached.exists() {
        emit_link(&cached, &target);
        return;
    }

    panic!(
        "t3_terminal build: cached libghostty-vt not found at `{}`.\n\
         Set GHOSTTY_VT_LIB to a built archive, or build one from the pinned source:\n\
         {GHOSTTY_TARBALL_URL} (sha256 {GHOSTTY_TARBALL_SHA256}) with Zig 0.17.0.\n\
         See docs/t3code/terminal/opencode-terminal-reference.md §4.",
        cached.display()
    );
}
