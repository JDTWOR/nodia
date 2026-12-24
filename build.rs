// `include_dir!` no avisa a Cargo cuando cambia una plantilla.
fn main() {
    println!("cargo:rerun-if-changed=plantillas");
}
