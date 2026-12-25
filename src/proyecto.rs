//! `nodia new`: crea un proyecto a partir de `plantillas/base`.

use std::{net::TcpListener, path::Path, process::Command};

use anyhow::{Context, Result, ensure};
use include_dir::{Dir, DirEntry, include_dir};

use crate::{
    manifiesto::{ARCHIVO, Manifiesto},
    marcas,
    nombres::visible,
    plan::Plan,
};

static BASE: Dir = include_dir!("$CARGO_MANIFEST_DIR/plantillas/base");

/// Archivos que solo existen con ciertas opciones. Gana la primera ruta que coincide.
const CONDICIONES: &[(&str, &str)] = &[
    ("src/modules/accounts/web.rs", "web y cuentas"),
    ("src/modules/accounts/api.rs", "api y cuentas"),
    ("src/modules/accounts/", "cuentas"),
    ("src/platform/mail.rs", "cuentas"),
    ("src/platform/rate_limit.rs", "cuentas"),
    ("src/platform/web.rs", "web"),
    ("src/platform/assets.rs", "web"),
    ("migrations/0001_accounts.sql", "cuentas"),
    ("tests/app/accounts.rs", "cuentas"),
    ("tests/app/smtp.rs", "cuentas"),
    ("templates/accounts/register.html", "web y registro"),
    ("templates/accounts/", "web y cuentas"),
    ("templates/", "web"),
    ("static/", "web"),
];

/// Restos de desarrollar la propia plantilla.
const NUNCA: &[&str] = &[".cargo/", ".env", "target/"];

/// Comprueba el nombre y que la carpeta esté libre.
pub fn validar(padre: &Path, nombre: &str) -> Result<()> {
    validar_nombre(nombre)?;
    let raiz = padre.join(nombre);
    let libre = match raiz.read_dir() {
        Ok(mut entradas) => entradas.next().is_none(),
        Err(_) => !raiz.exists(),
    };
    ensure!(libre, "{} already exists and is not empty", raiz.display());
    Ok(())
}

pub fn validar_nombre(nombre: &str) -> Result<()> {
    let valido = nombre.starts_with(|letra: char| letra.is_ascii_lowercase())
        && !nombre.ends_with('-')
        && !nombre.contains("--")
        && nombre
            .chars()
            .all(|letra| letra.is_ascii_lowercase() || letra.is_ascii_digit() || letra == '-');
    ensure!(
        valido,
        "'{nombre}' is not a valid name: use lowercase letters, numbers and hyphens, e.g. my-shop"
    );
    // Un crate con estos nombres choca con una dependencia o con la biblioteca estándar.
    ensure!(
        ![
            "api", "app", "axum", "core", "redis", "std", "test", "time", "tokio", "tower", "uuid"
        ]
        .contains(&nombre),
        "'{nombre}' clashes with a Rust library; choose another name"
    );
    Ok(())
}

pub fn crear(padre: &Path, nombre: &str, manifiesto: &Manifiesto, simular: bool) -> Result<()> {
    validar(padre, nombre)?;
    let raiz = padre.join(nombre);
    let puertos = Puertos {
        app: puerto_libre(3000),
        postgres: puerto_libre(5440),
        redis: puerto_libre(6390),
        smtp: puerto_libre(1025),
        correo: puerto_libre(8025),
    };
    let plan = planear(nombre, manifiesto, &puertos)?;
    if simular {
        print!("{}", plan.resumen());
        return Ok(());
    }
    plan.aplicar(&raiz)?;
    terminar(&raiz);

    let carpeta = raiz.strip_prefix(".").unwrap_or(&raiz).display();
    println!("Created {carpeta}\n\nNext steps:\n  cd {carpeta}");
    println!("  nodia add Producto nombre:text precio:money activo:bool");
    if manifiesto.con_cuentas() && !manifiesto.registro_abierto() {
        println!("  make account email=you@example.com   # sign-up is closed");
    }
    println!(
        "  make dev                             # http://127.0.0.1:{}",
        puertos.app
    );
    avisar_si_falta("Docker Compose", "docker", &["compose", "version"]);
    avisar_si_falta("make", "make", &["--version"]);
    Ok(())
}

fn avisar_si_falta(nombre: &str, programa: &str, argumentos: &[&str]) {
    if !ejecutar(Path::new("."), programa, argumentos) {
        eprintln!("\nwarning: {nombre} was not found; `make dev` needs it");
    }
}

fn ejecutar(carpeta: &Path, programa: &str, argumentos: &[&str]) -> bool {
    Command::new(programa)
        .args(argumentos)
        .current_dir(carpeta)
        .output()
        .is_ok_and(|salida| salida.status.success())
}

struct Puertos {
    app: u16,
    postgres: u16,
    redis: u16,
    smtp: u16,
    correo: u16,
}

fn planear(nombre: &str, manifiesto: &Manifiesto, puertos: &Puertos) -> Result<Plan> {
    let titulo: Vec<_> = nombre.split('-').map(visible).collect();
    let titulo = titulo.join(" ");
    let mut plan = Plan::default();
    let mut archivos = Vec::new();
    recorrer(&BASE, &mut archivos);
    for archivo in archivos {
        let ruta = archivo.path().to_str().context("template path")?;
        if NUNCA
            .iter()
            .any(|resto| ruta == *resto || (resto.ends_with('/') && ruta.starts_with(resto)))
        {
            continue;
        }
        let condicion = CONDICIONES
            .iter()
            .find(|(prefijo, _)| ruta.starts_with(prefijo))
            .map(|(_, condicion)| *condicion);
        if let Some(condicion) = condicion
            && !marcas::evaluar(condicion, manifiesto)?
        {
            continue;
        }
        let texto = archivo
            .contents_utf8()
            .with_context(|| format!("{ruta} is not text"))?;
        if ruta.starts_with("static/htmx") || ruta.starts_with("static/HTMX") {
            plan.crear(ruta, texto.to_owned());
            continue;
        }
        let mut texto = marcas::aplicar(texto, manifiesto)
            .with_context(|| ruta.to_owned())?
            .replace("plantilla-app", nombre)
            .replace("plantilla_app", &nombre.replace('-', "_"))
            .replace("Plantilla App", &titulo);
        if ruta == ".env.example" {
            texto = texto
                .replace("5440", &puertos.postgres.to_string())
                .replace("6390", &puertos.redis.to_string())
                .replace("1025", &puertos.smtp.to_string())
                .replace("8025", &puertos.correo.to_string())
                .replace("3000", &puertos.app.to_string());
            plan.crear(".env", texto.clone());
        }
        plan.crear(ruta, texto);
    }
    plan.crear(ARCHIVO, manifiesto.texto()?);
    Ok(plan)
}

fn recorrer<'a>(carpeta: &'a Dir<'a>, archivos: &mut Vec<&'a include_dir::File<'a>>) {
    for entrada in carpeta.entries() {
        match entrada {
            DirEntry::Dir(carpeta) => recorrer(carpeta, archivos),
            DirEntry::File(archivo) => archivos.push(archivo),
        }
    }
}

fn puerto_libre(desde: u16) -> u16 {
    (desde..desde.saturating_add(500))
        .find(|puerto| TcpListener::bind(("127.0.0.1", *puerto)).is_ok())
        .unwrap_or(desde)
}

/// Ajusta `Cargo.lock` a las dependencias que quedaron, sin subir versiones, y crea el
/// repositorio de git como hace `cargo new`: salvo que ya esté dentro de uno.
fn terminar(raiz: &Path) {
    if !ejecutar(raiz, "cargo", &["update", "--workspace", "--offline"])
        && !ejecutar(raiz, "cargo", &["update", "--workspace"])
    {
        eprintln!("warning: could not adjust Cargo.lock; run `cargo update --workspace`");
    }
    formatear(raiz);
    if !ejecutar(raiz, "git", &["rev-parse", "--is-inside-work-tree"])
        && !ejecutar(raiz, "git", &["init", "--quiet", "--initial-branch=main"])
    {
        eprintln!("warning: could not create the git repository; run `git init`");
    }
}

pub fn formatear(raiz: &Path) {
    if !ejecutar(raiz, "cargo", &["fmt", "--all"]) {
        eprintln!("warning: could not format the code; run `cargo fmt`");
    }
}
