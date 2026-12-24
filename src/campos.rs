//! Lenguaje de campos: `nombre:tipo[:argumento][:opcional][:unico]`.

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

use crate::{
    manifiesto::Recurso,
    nombres::{identificador, permitido, visible},
};

pub const AYUDA: &str = "\
Campos: nombre:tipo[:opcional][:unico]

  texto                    hasta 200 caracteres
  parrafo                  texto largo, hasta 5000
  entero                   número entero
  dinero                   se guarda en centavos
  bool                     sí o no
  fecha                    día, sin hora
  opciones:a,b,c           una de la lista
  ref:clientes             pertenece a otro recurso ya creado

Ejemplo:
  nodia recurso Pedido cliente:ref:clientes total:dinero estado:opciones:abierto,pagado nota:parrafo:opcional";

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
        .with_context(|| format!("falta el tipo en «{definicion}».\n\n{AYUDA}"))?;
    let (tipo, rust, sql, max) = match tipo {
        "texto" => (Tipo::Texto, "String", "TEXT", 200),
        "parrafo" | "párrafo" => (Tipo::Parrafo, "String", "TEXT", 5000),
        "entero" => (Tipo::Entero, "i64", "BIGINT", 0),
        "dinero" => (Tipo::Dinero, "i64", "BIGINT", 0),
        "bool" => (Tipo::Bool, "bool", "BOOLEAN", 0),
        "fecha" => (Tipo::Fecha, "Date", "DATE", 0),
        "opciones" => (Tipo::Opciones, "String", "TEXT", 0),
        "ref" => (Tipo::Ref, "Uuid", "UUID", 0),
        otro => bail!("no conozco el tipo «{otro}».\n\n{AYUDA}"),
    };

    let mut opciones = Vec::new();
    let mut destino = None;
    if tipo == Tipo::Opciones {
        let lista = partes.next().unwrap_or_default();
        for texto in lista.split(',') {
            let valor = identificador(texto)
                .with_context(|| format!("revisa las opciones de «{definicion}»"))?;
            ensure!(
                opciones.iter().all(|opcion: &Opcion| opcion.valor != valor),
                "la opción «{valor}» está repetida"
            );
            opciones.push(Opcion {
                valor,
                etiqueta: visible(texto),
            });
        }
    }
    if tipo == Tipo::Ref {
        let modulo = identificador(partes.next().unwrap_or_default())
            .with_context(|| format!("indica a qué apunta «{definicion}», p. ej. ref:clientes"))?;
        let recurso = recursos.iter().find(|recurso| recurso.modulo == modulo);
        destino = Some(recurso.cloned().with_context(|| {
            let creados: Vec<_> = recursos.iter().map(|r| r.modulo.as_str()).collect();
            format!("no existe el recurso «{modulo}». Creados: {creados:?}")
        })?);
        nombre.push_str("_id");
    }

    let (mut opcional, mut unico) = (false, false);
    for marca in partes {
        match marca {
            "opcional" => opcional = true,
            "unico" | "único" => unico = true,
            otra => bail!("no entiendo «{otra}» en «{definicion}».\n\n{AYUDA}"),
        }
    }
    ensure!(
        !(opcional && tipo == Tipo::Bool),
        "«{nombre}» es bool: ya tiene un valor por defecto, no puede ser opcional"
    );
    ensure!(
        !unico || matches!(tipo, Tipo::Texto | Tipo::Entero),
        "solo los campos texto y entero pueden ser únicos («{nombre}»)"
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
        let campo = leer("teléfono:texto:opcional:unico", &recursos).unwrap();
        assert_eq!(
            (campo.nombre.as_str(), campo.etiqueta.as_str()),
            ("telefono", "Teléfono")
        );
        assert!(campo.opcional && campo.unico);
        let campo = leer("estado:opciones:En proceso,pagado", &recursos).unwrap();
        assert_eq!(campo.opciones[0].valor, "en_proceso");
        assert_eq!(
            leer("cliente:ref:clientes", &recursos).unwrap().nombre,
            "cliente_id"
        );
        for malo in [
            "nombre",
            "nombre:nada",
            "id:texto",
            "x:opciones",
            "x:opciones:a,a",
            "x:ref:otros",
            "x:bool:opcional",
            "x:fecha:unico",
            "x:texto:raro",
        ] {
            assert!(leer(malo, &recursos).is_err(), "{malo}");
        }
    }
}
