//! Lenguaje de campos: `nombre:tipo[:argumento][:optional][:unique]`.

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

use crate::{
    manifiesto::Recurso,
    nombres::{identificador, permitido, visible},
};

pub const AYUDA: &str = "\
Fields: name:type[:optional][:unique]

  text                up to 200 characters
  longtext            up to 5000 characters
  integer             whole number
  money               stored in cents
  bool                yes or no
  date                day, without time
  choice:a,b,c        one of the list
  ref:clientes        belongs to another resource, already created

Example:
  nodia add Pedido cliente:ref:clientes total:money estado:choice:abierto,pagado nota:longtext:optional";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    Texto,
    Parrafo,
    Entero,
    Dinero,
    Bool,
    Fecha,
    Opciones,
    Ref,
}

#[derive(Debug, Serialize)]
pub struct Campo {
    /// Columna y campo de Rust: `cliente_id`, `precio`.
    pub nombre: String,
    pub etiqueta: String,
    pub tipo: Tipo,
    pub rust: &'static str,
    pub sql: &'static str,
    /// Límite de caracteres de los textos.
    pub max: usize,
    pub opcional: bool,
    pub unico: bool,
    pub opciones: Vec<Opcion>,
    pub destino: Option<Recurso>,
}

#[derive(Debug, Serialize)]
pub struct Opcion {
    pub valor: String,
    pub etiqueta: String,
}

impl Campo {
    /// Tiene pocos valores posibles: se elige en un desplegable sobre la lista.
    pub fn filtrable(&self) -> bool {
        matches!(self.tipo, Tipo::Opciones | Tipo::Bool | Tipo::Ref)
    }
}

pub fn leer(definicion: &str, recursos: &[Recurso]) -> Result<Campo> {
    let mut partes = definicion.split(':');
    let original = partes.next().unwrap_or_default();
    let mut nombre = identificador(original)?;
    permitido(&nombre)?;
    let tipo = partes
        .next()
        .with_context(|| format!("missing type in '{definicion}'.\n\n{AYUDA}"))?;
    let (tipo, rust, sql, max) = match tipo {
        "text" => (Tipo::Texto, "String", "TEXT", 200),
        "longtext" => (Tipo::Parrafo, "String", "TEXT", 5000),
        "integer" => (Tipo::Entero, "i64", "BIGINT", 0),
        "money" => (Tipo::Dinero, "i64", "BIGINT", 0),
        "bool" => (Tipo::Bool, "bool", "BOOLEAN", 0),
        "date" => (Tipo::Fecha, "Date", "DATE", 0),
        "choice" => (Tipo::Opciones, "String", "TEXT", 0),
        "ref" => (Tipo::Ref, "Uuid", "UUID", 0),
        otro => bail!("unknown type '{otro}'.\n\n{AYUDA}"),
    };

    let mut opciones = Vec::new();
    let mut destino = None;
    if tipo == Tipo::Opciones {
        let lista = partes.next().unwrap_or_default();
        for texto in lista.split(',') {
            let valor = identificador(texto)
                .with_context(|| format!("check the choices in '{definicion}'"))?;
            ensure!(
                opciones.iter().all(|opcion: &Opcion| opcion.valor != valor),
                "choice '{valor}' is repeated"
            );
            opciones.push(Opcion {
                valor,
                etiqueta: visible(texto),
            });
        }
    }
    if tipo == Tipo::Ref {
        let modulo = identificador(partes.next().unwrap_or_default())
            .with_context(|| format!("'{definicion}' needs a resource, e.g. ref:clientes"))?;
        let recurso = recursos.iter().find(|recurso| recurso.modulo == modulo);
        destino = Some(recurso.cloned().with_context(|| {
            let creados: Vec<_> = recursos.iter().map(|r| r.modulo.as_str()).collect();
            let creados = if creados.is_empty() {
                "Create it first with `nodia add`".to_owned()
            } else {
                format!("Available: {}", creados.join(", "))
            };
            format!("resource '{modulo}' does not exist. {creados}")
        })?);
        nombre.push_str("_id");
    }

    let (mut opcional, mut unico) = (false, false);
    for marca in partes {
        match marca {
            "optional" => opcional = true,
            "unique" => unico = true,
            otra => bail!("unexpected '{otra}' in '{definicion}'.\n\n{AYUDA}"),
        }
    }
    ensure!(
        !(opcional && tipo == Tipo::Bool),
        "'{nombre}' is a bool: it always has a value, so it cannot be optional"
    );
    ensure!(
        !unico || matches!(tipo, Tipo::Texto | Tipo::Entero),
        "only text and integer fields can be unique ('{nombre}')"
    );
    Ok(Campo {
        nombre,
        etiqueta: visible(original),
        tipo,
        rust,
        sql,
        max,
        opcional,
        unico,
        opciones,
        destino,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lee_campos() {
        let clientes = Recurso {
            modulo: "clientes".into(),
            propio: true,
        };
        let recursos = [clientes];
        let campo = leer("teléfono:text:optional:unique", &recursos).unwrap();
        assert_eq!(
            (campo.nombre.as_str(), campo.etiqueta.as_str()),
            ("telefono", "Teléfono")
        );
        assert!(campo.opcional && campo.unico);
        let campo = leer("estado:choice:En proceso,pagado", &recursos).unwrap();
        assert_eq!(campo.opciones[0].valor, "en_proceso");
        assert_eq!(
            leer("cliente:ref:clientes", &recursos).unwrap().nombre,
            "cliente_id"
        );
        for malo in [
            "nombre",
            "nombre:nada",
            "id:text",
            "x:choice",
            "x:choice:a,a",
            "x:ref:otros",
            "x:bool:optional",
            "x:date:unique",
            "x:text:raro",
            "x:texto",
        ] {
            assert!(leer(malo, &recursos).is_err(), "{malo}");
        }
    }
}
