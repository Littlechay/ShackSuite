fn main() {
    // sqlx::migrate! embeds the migration files at compile time, so rebuild when they change.
    println!("cargo:rerun-if-changed=migrations");
}
