// As migrações são embutidas por `sqlx::migrate!` na compilação; sem isto, uma migração nova não
// recompila o crate e o binário sairia com o esquema antigo.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
