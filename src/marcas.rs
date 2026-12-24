//! Recorta la plantilla base según las opciones.
//!
//! La base es un proyecto real que compila con todo activado. Los comentarios
//! `nodia:si <condición>` … `nodia:fin` delimitan lo que depende de una opción. Lo que solo
//! existe cuando algo falta (`si no api`) va comentado con `//~ ` para que la base compile.

use anyhow::{Context, Result, bail, ensure};

use crate::manifiesto::Manifiesto;

pub fn aplicar(texto: &str, proyecto: &Manifiesto) -> Result<String> {
    let mut salida = String::with_capacity(texto.len());
    let mut pila: Vec<bool> = Vec::new();
    let mut vacia = true;
    for (numero, linea) in texto.lines().enumerate() {
        let marca = comentario(linea);
        if let Some(condicion) = marca.and_then(|marca| marca.strip_prefix("nodia:si ")) {
            let cumple = evaluar(condicion, proyecto)
                .with_context(|| format!("marca en la línea {}", numero + 1))?;
            pila.push(cumple);
            continue;
        }
        if marca == Some("nodia:fin") {
            ensure!(
                pila.pop().is_some(),
                "nodia:fin sobra en la línea {}",
                numero + 1
            );
            continue;
        }
        if pila.contains(&false) {
            continue;
        }
        // Al quitar bloques quedan huecos: nunca más de una línea vacía seguida.
        if linea.trim().is_empty() {
            if !vacia {
                salida.push('\n');
            }
            vacia = true;
            continue;
        }
        vacia = false;
        salida.push_str(&linea.replacen("//~ ", "", 1));
        salida.push('\n');
    }
    ensure!(pila.is_empty(), "falta un nodia:fin");
    Ok(salida)
}

/// Contenido de una línea que es solo un comentario de Rust, TOML, YAML, HTML o Askama.
fn comentario(linea: &str) -> Option<&str> {
    let linea = linea.trim();
    for (inicio, fin) in [("//", ""), ("{#", "#}"), ("<!--", "-->"), ("#", "")] {
        if let Some(resto) = linea.strip_prefix(inicio) {
            return resto.strip_suffix(fin).map(str::trim);
        }
    }
    None
}

/// `a o b y no c`, sin paréntesis: `y` liga más fuerte que `o`.
pub fn evaluar(condicion: &str, proyecto: &Manifiesto) -> Result<bool> {
    let mut alguna = false;
    for grupo in condicion.split(" o ") {
        let mut todas = true;
        for termino in grupo.split(" y ") {
            let termino = termino.trim();
            let (nombre, esperado) = match termino.strip_prefix("no ") {
                Some(nombre) => (nombre, false),
                None => (termino, true),
            };
            let valor = match nombre {
                "web" => proyecto.web(),
                "api" => proyecto.api(),
                "cuentas" => proyecto.con_cuentas(),
                "registro" => proyecto.registro_abierto(),
                otro => bail!("condición desconocida: «{otro}»"),
            };
            todas &= valor == esperado;
        }
        alguna |= todas;
    }
    Ok(alguna)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifiesto::{Cuentas, Registro, Tipo};

    fn proyecto(tipo: Tipo, cuentas: Cuentas) -> Manifiesto {
        Manifiesto {
            version: String::new(),
            tipo,
            cuentas,
            registro: Registro::Abierto,
            recursos: Vec::new(),
        }
    }

    #[test]
    fn condiciones() {
        let api = proyecto(Tipo::Api, Cuentas::No);
        for (condicion, esperado) in [
            ("api", true),
            ("web", false),
            ("no web", true),
            ("web o api", true),
            ("api y cuentas", false),
            ("web y cuentas o api", true),
        ] {
            assert_eq!(evaluar(condicion, &api).unwrap(), esperado, "{condicion}");
        }
        assert!(evaluar("wbe", &api).is_err());

        let mut cuentas = proyecto(Tipo::Web, Cuentas::Usuarios);
        assert!(evaluar("registro", &cuentas).unwrap());
        cuentas.registro = Registro::Cerrado;
        assert!(!evaluar("registro", &cuentas).unwrap());
        assert!(!evaluar("registro", &api).unwrap());
    }

    #[test]
    fn recorta_y_descomenta() {
        let web = proyecto(Tipo::Web, Cuentas::No);
        let texto = "a\n\n// nodia:si api\nb\n// nodia:fin\n\n  // nodia:si no api\n  //~ c\n  // nodia:fin\n// nodia:web\n";
        assert_eq!(aplicar(texto, &web).unwrap(), "a\n\n  c\n// nodia:web\n");
        assert!(aplicar("# nodia:si web\n", &web).is_err());
        assert!(aplicar("{# nodia:fin #}\n", &web).is_err());
    }
}
