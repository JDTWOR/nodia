// sqlx::migrate! no detecta migraciones nuevas por si solo.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
