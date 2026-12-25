//! Todo cambio se calcula en memoria, se comprueba y luego se escribe. Si algo falla a
//! mitad, se deshace: el proyecto nunca queda a medias.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

#[derive(Default)]
pub struct Plan {
    crear: Vec<(PathBuf, String)>,
    cambiar: Vec<(PathBuf, String)>,
}

impl Plan {
    pub fn crear(&mut self, ruta: impl Into<PathBuf>, contenido: String) {
        self.crear.push((ruta.into(), contenido));
    }

    /// Inserta `texto` antes de la línea que contiene `marca`.
    pub fn insertar(&mut self, raiz: &Path, ruta: &str, marca: &str, texto: &str) -> Result<()> {
        let indice = self
            .cambiar
            .iter()
            .position(|(otra, _)| otra == Path::new(ruta));
        let actual = match indice {
            Some(indice) => self.cambiar.remove(indice).1,
            None => fs::read_to_string(raiz.join(ruta))
                .with_context(|| format!("could not read {ruta}"))?,
        };
        let posicion = actual.find(marca).with_context(|| {
            format!("marker '{marca}' is missing in {ruta}; put it back where it was: '{texto}' goes there")
        })?;
        let inicio = actual[..posicion].rfind('\n').map_or(0, |salto| salto + 1);
        let nuevo = format!("{}{texto}\n{}", &actual[..inicio], &actual[inicio..]);
        self.cambiar.push((ruta.into(), nuevo));
        Ok(())
    }

    pub fn reemplazar(&mut self, ruta: &str, contenido: String) {
        self.cambiar.push((ruta.into(), contenido));
    }

    pub fn resumen(&self) -> String {
        let crear = self.crear.iter().map(|(ruta, _)| ("create", ruta));
        let cambiar = self.cambiar.iter().map(|(ruta, _)| ("change", ruta));
        crear
            .chain(cambiar)
            .map(|(accion, ruta)| format!("  {accion}  {}\n", ruta.display()))
            .collect()
    }

    pub fn aplicar(&self, raiz: &Path) -> Result<()> {
        for (ruta, _) in &self.crear {
            ensure!(
                !raiz.join(ruta).exists(),
                "{} already exists; nothing was changed",
                ruta.display()
            );
        }
        let mut originales = Vec::new();
        for (ruta, _) in &self.cambiar {
            originales.push((ruta, fs::read(raiz.join(ruta))?));
        }

        let mut creados = Vec::new();
        let resultado = self.escribir(raiz, &mut creados);
        if resultado.is_err() {
            for ruta in creados {
                let _ = fs::remove_file(ruta);
            }
            for (ruta, contenido) in originales {
                let _ = fs::write(raiz.join(ruta), contenido);
            }
        }
        resultado
    }

    fn escribir(&self, raiz: &Path, creados: &mut Vec<PathBuf>) -> Result<()> {
        for (ruta, contenido) in &self.crear {
            let destino = raiz.join(ruta);
            if let Some(carpeta) = destino.parent() {
                fs::create_dir_all(carpeta)
                    .with_context(|| format!("could not create {}", carpeta.display()))?;
            }
            creados.push(destino.clone());
            fs::write(&destino, contenido)
                .with_context(|| format!("could not create {}", ruta.display()))?;
        }
        for (ruta, contenido) in &self.cambiar {
            fs::write(raiz.join(ruta), contenido)
                .with_context(|| format!("could not change {}", ruta.display()))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deshace_si_falla() {
        let carpeta = tempfile::tempdir().unwrap();
        let raiz = carpeta.path();
        fs::write(raiz.join("mod.rs"), "a\n    // marca\n").unwrap();
        fs::write(raiz.join("archivo"), "").unwrap();
        let mut plan = Plan::default();
        plan.crear("nuevo.rs", "x".into());
        // `archivo` no es una carpeta: esta escritura falla.
        plan.crear("archivo/dentro.rs", "x".into());
        plan.insertar(raiz, "mod.rs", "// marca", "b").unwrap();
        assert!(plan.aplicar(raiz).is_err());
        assert!(!raiz.join("nuevo.rs").exists());
        assert_eq!(
            fs::read_to_string(raiz.join("mod.rs")).unwrap(),
            "a\n    // marca\n"
        );
    }

    #[test]
    fn inserta_y_no_pisa() {
        let carpeta = tempfile::tempdir().unwrap();
        let raiz = carpeta.path();
        fs::write(raiz.join("mod.rs"), "a\n    // marca\n").unwrap();
        let mut plan = Plan::default();
        plan.insertar(raiz, "mod.rs", "// marca", "b").unwrap();
        plan.insertar(raiz, "mod.rs", "// marca", "c").unwrap();
        plan.aplicar(raiz).unwrap();
        assert_eq!(
            fs::read_to_string(raiz.join("mod.rs")).unwrap(),
            "a\nb\nc\n    // marca\n"
        );

        let mut plan = Plan::default();
        plan.crear("mod.rs", String::new());
        assert!(plan.aplicar(raiz).is_err());
        assert!(plan.insertar(raiz, "mod.rs", "otra", "d").is_err());
    }
}
