mod campos;
mod manifiesto;
mod marcas;
mod nombres;
mod plan;
mod proyecto;
mod recurso;

use std::{io::IsTerminal, path::PathBuf};

use anyhow::{Result, ensure};
use clap::{Parser, Subcommand, ValueEnum};

use manifiesto::{Cuentas, Manifiesto, Registro, Tipo};

/// Crea proyectos web en Rust con Axum, SQLx y PostgreSQL.
#[derive(Parser)]
#[command(version, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
    /// Crea un proyecto
    Nuevo {
        /// En minúsculas y con guiones, p. ej. mi-tienda
        nombre: String,
        /// Si se omite, pregunta
        #[arg(long, value_enum)]
        tipo: Option<Tipo>,
        /// Si se omite, pregunta
        #[arg(long, value_enum)]
        cuentas: Option<Cuentas>,
        /// Quién puede crear cuentas. Si se omite, pregunta
        #[arg(long, value_enum)]
        registro: Option<Registro>,
        /// Carpeta donde crearlo
        #[arg(long, default_value = ".")]
        en: PathBuf,
        /// Muestra lo que haría sin escribir nada
        #[arg(long)]
        simular: bool,
    },
    /// Añade un recurso: tabla, SQL, pantallas, API y pruebas
    #[command(after_help = campos::AYUDA)]
    Recurso {
        /// En singular, p. ej. Producto
        nombre: String,
        /// nombre:tipo, separados por espacios
        campos: Vec<String>,
        /// Plural, si el automático no acierta
        #[arg(long)]
        plural: Option<String>,
        /// Lo ven y editan todas las cuentas, en vez de solo quien lo creó
        #[arg(long)]
        compartido: bool,
        /// Muestra lo que haría sin escribir nada
        #[arg(long)]
        simular: bool,
    },
}

fn main() -> Result<()> {
    match Cli::parse().comando {
        Comando::Nuevo {
            nombre,
            tipo,
            cuentas,
            registro,
            en,
            simular,
        } => {
            let tipo = elegir(tipo, "Tipo de proyecto", Tipo::Web)?;
            let cuentas = elegir(cuentas, "Cuentas", Cuentas::Usuarios)?;
            let registro = if cuentas == Cuentas::No {
                ensure!(
                    registro.is_none(),
                    "--registro solo sirve con --cuentas usuarios"
                );
                Registro::default()
            } else {
                elegir(registro, "Registro", Registro::Abierto)?
            };
            let manifiesto = Manifiesto {
                version: env!("CARGO_PKG_VERSION").into(),
                tipo,
                cuentas,
                registro,
                recursos: Vec::new(),
            };
            proyecto::crear(&en, &nombre, &manifiesto, simular)
        }
        Comando::Recurso {
            nombre,
            campos,
            plural,
            compartido,
            simular,
        } => recurso::crear(
            &PathBuf::from("."),
            &recurso::Opciones {
                nombre: &nombre,
                plural: plural.as_deref(),
                campos: &campos,
                compartido,
                simular,
            },
        ),
    }
}

/// Pregunta solo en una terminal; en un script usa el valor por defecto.
fn elegir<T: ValueEnum + PartialEq>(dado: Option<T>, pregunta: &str, defecto: T) -> Result<T> {
    if let Some(valor) = dado {
        return Ok(valor);
    }
    if !std::io::stdin().is_terminal() {
        return Ok(defecto);
    }
    let textos: Vec<String> = T::value_variants()
        .iter()
        .filter_map(|valor| {
            let valor = valor.to_possible_value()?;
            Some(match valor.get_help() {
                Some(ayuda) => format!("{}: {ayuda}", valor.get_name()),
                None => valor.get_name().to_owned(),
            })
        })
        .collect();
    let inicial = T::value_variants()
        .iter()
        .position(|valor| *valor == defecto);
    let elegido = dialoguer::Select::new()
        .with_prompt(pregunta)
        .items(&textos)
        .default(inicial.unwrap_or(0))
        .interact()?;
    Ok(T::value_variants()[elegido].clone())
}
