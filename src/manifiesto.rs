//! `nodia.toml`: con qué opciones se creó el proyecto y qué recursos tiene. Es un registro
//! para el generador, no la fuente de verdad: el código se edita con libertad.

use std::{fs, path::Path};

use anyhow::{Context, Result};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

pub const ARCHIVO: &str = "nodia.toml";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    /// API JSON con OpenAPI
    Api,
    /// Páginas con Askama y HTMX
    Web,
    /// Páginas y API sobre la misma lógica
    Completo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Cuentas {
    /// Sin inicio de sesión ni Redis
    No,
    /// Registro, inicio de sesión y datos por usuario
    Usuarios,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Registro {
    /// Cualquiera crea su cuenta
    #[default]
    Abierto,
    /// Las cuentas se crean con un comando
    Cerrado,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recurso {
    pub modulo: String,
    /// Cada fila pertenece a un usuario.
    pub propio: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifiesto {
    /// Versión de Nodia que creó el proyecto.
    pub version: String,
    pub tipo: Tipo,
    pub cuentas: Cuentas,
    /// Solo cuenta si hay cuentas.
    #[serde(default)]
    pub registro: Registro,
    #[serde(default, rename = "recurso", skip_serializing_if = "Vec::is_empty")]
    pub recursos: Vec<Recurso>,
}

impl Manifiesto {
    pub fn leer(raiz: &Path) -> Result<Self> {
        let texto = fs::read_to_string(raiz.join(ARCHIVO))
            .context("no encuentro nodia.toml: ejecuta esto en la raíz de un proyecto de Nodia")?;
        toml::from_str(&texto).context("nodia.toml no es válido")
    }

    pub fn texto(&self) -> Result<String> {
        let cuerpo = toml::to_string(self)?;
        Ok(format!(
            "# Lo usa el generador. No hace falta editarlo.\n{cuerpo}"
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
