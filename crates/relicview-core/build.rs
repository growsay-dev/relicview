// The database migrations are built into the program (`sqlx::migrate!`). Rebuild when one
// is added or changed, which Cargo wouldn't otherwise notice.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
