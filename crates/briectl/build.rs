//! Sets `BRIE_VERSION`: the package version plus `BRIE_VERSION_SUFFIX`, e.g. `-dev+abc1234` for builds of main.

fn main() {
    println!("cargo::rerun-if-env-changed=BRIE_VERSION_SUFFIX");
    let suffix = std::env::var("BRIE_VERSION_SUFFIX").unwrap_or_default();
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    println!("cargo::rustc-env=BRIE_VERSION={version}{suffix}");
}
