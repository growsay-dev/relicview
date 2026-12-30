use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    // The database migrations are built into the program (`sqlx::migrate!`). Rebuild when
    // one is added or changed, which Cargo wouldn't otherwise notice.
    println!("cargo:rerun-if-changed=migrations");

    // When this version was built, to tell whether Warframe has been patched since (see
    // `WorldState::patched_since_build`). Version bumps change Cargo.toml.
    println!("cargo:rerun-if-changed=../../Cargo.toml");
    let built = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is set after 1970")
        .as_secs();
    println!("cargo:rustc-env=RELICVIEW_BUILT_AT={built}");
}
