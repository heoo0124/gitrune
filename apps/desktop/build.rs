fn main() {
    // `version()` reads GITRUNE_VERSION via option_env!, so rebuild this crate when it changes.
    println!("cargo::rerun-if-env-changed=GITRUNE_VERSION");
}
