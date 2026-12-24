fn main() {
    // `version()` reads GITRUNE_VERSION via option_env!, so rebuild this crate when it changes.
    println!("cargo::rerun-if-env-changed=GITRUNE_VERSION");
    // Windows MSVC ships a 1 MiB main-thread stack (macOS: 8 MiB); rune's deeper paint/present
    // recursion overflows it (STATUS_STACK_OVERFLOW, lessons §4.1). Bake 16 MiB into the PE via
    // the linker — no editbin post-step.
    let windows = std::env::var_os("CARGO_CFG_WINDOWS").is_some();
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if windows && msvc {
        println!("cargo:rustc-link-arg=/STACK:16777216");
    }
}
