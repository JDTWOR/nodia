//! `nodia.toml`: con qué opciones se creó el proyecto y qué recursos tiene. Es un registro
//! para el generador, no la fuente de verdad: el código se edita con libertad.
//!
//! Se escribe en inglés. Los `alias` leen los proyectos creados hasta la versión 0.3.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

pub const ARCHIVO: &str = "nodia.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    /// JSON API with OpenAPI
    Api,
    /// Pages with Askama and HTMX
    Web,
    /// Pages and API over the same logic
    #[value(name = "full")]
    #[serde(rename = "full", alias = "completo")]
    Completo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Cuentas {
    /// No sign-in and no Redis
    #[value(name = "none")]
    #[serde(rename = "none", alias = "no")]
    No,
    /// Sign-in, password recovery and data per user
    #[value(name = "users")]
    #[serde(rename = "users", alias = "usuarios")]
    Usuarios,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Registro {
    /// Anyone can create an account
    #[value(name = "open")]
    #[serde(rename = "open", alias = "abierto")]
    #[default]
    Abierto,
    /// Accounts are created with a command
    #[value(name = "closed")]
    #[serde(rename = "closed", alias = "cerrado")]
    Cerrado,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recurso {
    #[serde(rename = "module", alias = "modulo")]
    pub modulo: String,
    /// Cada fila pertenece a un usuario.
    #[serde(rename = "owned", alias = "propio")]
    pub propio: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifiesto {
    /// Versión de Nodia que creó el proyecto.
    pub version: String,
    #[serde(rename = "type", alias = "tipo")]
    pub tipo: Tipo,
    #[serde(rename = "accounts", alias = "cuentas")]
    pub cuentas: Cuentas,
    /// Solo cuenta si hay cuentas.
    #[serde(default, rename = "signup", alias = "registro")]
    pub registro: Registro,
    #[serde(
        default,
        rename = "resource",
        alias = "recurso",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub recursos: Vec<Recurso>,
}

/// La carpeta del proyecto, aunque se ejecute desde una de dentro.
pub fn raiz(desde: &Path) -> Result<PathBuf> {
    desde
        .ancestors()
        .find(|carpeta| carpeta.join(ARCHIVO).is_file())
        .map(Path::to_owned)
        .context("nodia.toml not found: run this inside a project created with `nodia new`")
}

impl Manifiesto {
    pub fn leer(raiz: &Path) -> Result<Self> {
        let texto = fs::read_to_string(raiz.join(ARCHIVO))
            .with_context(|| format!("could not read {ARCHIVO}"))?;
        toml::from_str(&texto).context("nodia.toml is not valid")
    }

    pub fn texto(&self) -> Result<String> {
        let cuerpo = toml::to_string(self)?;
        Ok(format!(
            "# Used by the generator. No need to edit it.\n{cuerpo}"
        ))
    }

    pub fn web(&self) -> bool {
        self.tipo != Tipo::Api
    }

    pub fn api(&self) -> bool {
        self.tipo != Tipo::Web
    }

    pub fn con_cuentas(&self) -> bool {
        self.cuentas != Cuentas::No
    }

    pub fn registro_abierto(&self) -> bool {
        self.con_cuentas() && self.registro == Registro::Abierto
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_los_proyectos_en_espanol() {
        let antiguo = "version = \"0.3.0\"\ntipo = \"completo\"\ncuentas = \"usuarios\"\nregistro = \"cerrado\"\n\n[[recurso]]\nmodulo = \"clientes\"\npropio = true\n";
        let manifiesto: Manifiesto = toml::from_str(antiguo).unwrap();
        assert_eq!(manifiesto.tipo, Tipo::Completo);
        assert!(manifiesto.con_cuentas() && !manifiesto.registro_abierto());
        assert!(manifiesto.recursos[0].propio);
        let texto = manifiesto.texto().unwrap();
        assert!(texto.contains("type = \"full\"") && texto.contains("[[resource]]"));
        assert_eq!(toml::from_str::<Manifiesto>(&texto).unwrap(), manifiesto);
    }

    #[test]
    fn encuentra_la_raiz() {
        let carpeta = tempfile::tempdir().unwrap();
        let dentro = carpeta.path().join("src/modules");
        fs::create_dir_all(&dentro).unwrap();
        assert!(raiz(&dentro).is_err());
        fs::write(carpeta.path().join(ARCHIVO), "").unwrap();
        assert_eq!(raiz(&dentro).unwrap(), carpeta.path());
    }
}
