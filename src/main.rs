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

// Todo lo que muestra el CLI va en inglés; la interfaz de los proyectos generados, en español.

/// Create Rust web projects with Axum, SQLx and PostgreSQL
#[derive(Parser)]
#[command(version, arg_required_else_help = true, after_help = EJEMPLO)]
struct Cli {
    #[command(subcommand)]
    comando: Comando,
}

const EJEMPLO: &str = "\
Example:
  nodia new my-shop --type full --accounts users --signup open
  cd my-shop
  nodia add Producto nombre:text precio:money activo:bool
  make dev";

#[derive(Subcommand)]
enum Comando {
    /// Create a project
    New {
        /// Lowercase with hyphens, e.g. my-shop. Asks if omitted
        #[arg(value_name = "NAME")]
        nombre: Option<String>,
        /// What to generate. Asks if omitted
        #[arg(long = "type", value_name = "TYPE", value_enum)]
        tipo: Option<Tipo>,
        /// Whether people sign in. Asks if omitted
        #[arg(long = "accounts", value_name = "ACCOUNTS", value_enum)]
        cuentas: Option<Cuentas>,
        /// Who can create accounts. Asks if omitted
        #[arg(long = "signup", value_name = "SIGNUP", value_enum)]
        registro: Option<Registro>,
        /// Parent folder for the project
        #[arg(long = "path", value_name = "DIR", default_value = ".")]
        en: PathBuf,
        /// Show what would be created without writing anything
        #[arg(long = "dry-run")]
        simular: bool,
    },
    /// Add a resource: table, SQL, pages, API and tests
    #[command(after_help = campos::AYUDA)]
    Add {
        /// Singular, e.g. Producto
        #[arg(value_name = "NAME")]
        nombre: String,
        /// name:type, separated by spaces
        #[arg(value_name = "FIELDS", required = true)]
        campos: Vec<String>,
        /// Plural form. The automatic one follows Spanish rules
        #[arg(long, value_name = "NAME")]
        plural: Option<String>,
        /// Every account can see and edit it, not only its creator
        #[arg(long = "shared")]
        compartido: bool,
        /// Show what would change without writing anything
        #[arg(long = "dry-run")]
        simular: bool,
    },
}

fn main() -> Result<()> {
    match Cli::parse().comando {
        Comando::New {
            nombre,
            tipo,
            cuentas,
            registro,
            en,
            simular,
        } => {
            // Antes de preguntar nada.
            ensure!(
                registro.is_none() || cuentas != Some(Cuentas::No),
                SIN_CUENTAS
            );
            let nombre = match nombre {
                Some(nombre) => nombre,
                None => preguntar_nombre()?,
            };
            proyecto::validar(&en, &nombre)?;
            let tipo = elegir(tipo, "Project type", Tipo::Web)?;
            let cuentas = elegir(cuentas, "Accounts", Cuentas::Usuarios)?;
            let registro = if cuentas == Cuentas::No {
                ensure!(registro.is_none(), SIN_CUENTAS);
                Registro::default()
            } else {
                elegir(registro, "Sign-up", Registro::Abierto)?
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
        Comando::Add {
            nombre,
            campos,
            plural,
            compartido,
            simular,
        } => recurso::crear(
            &manifiesto::raiz(&std::env::current_dir()?)?,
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

const SIN_CUENTAS: &str = "--signup only works with --accounts users";

fn preguntar_nombre() -> Result<String> {
    ensure!(
        std::io::stdin().is_terminal(),
        "missing project name, e.g. nodia new my-shop"
    );
    Ok(dialoguer::Input::new()
        .with_prompt("Project name")
        .validate_with(|nombre: &String| proyecto::validar_nombre(nombre))
        .interact_text()?)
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
