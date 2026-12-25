//! `nodia add`: añade un módulo completo a un proyecto existente.

use std::{fs, path::Path};

use anyhow::{Context, Result, ensure};
use minijinja::{Environment, UndefinedBehavior, context, syntax::SyntaxConfig, value::Serde};

use crate::{
    campos::{self, Campo, Tipo},
    manifiesto::{ARCHIVO, Manifiesto, Recurso},
    nombres::{identificador, pascal, permitido, plural, visible},
    plan::Plan,
    proyecto::formatear,
};

/// Plantilla, destino (`{m}` es el módulo) y si aplica solo a `web` o `api`.
const ARCHIVOS: &[(&str, &str, &str, &str)] = &[
    (
        "mod.rs",
        include_str!("../plantillas/recurso/mod.rs.j2"),
        "src/modules/{m}/mod.rs",
        "",
    ),
    (
        "model.rs",
        include_str!("../plantillas/recurso/model.rs.j2"),
        "src/modules/{m}/model.rs",
        "",
    ),
    (
        "repository.rs",
        include_str!("../plantillas/recurso/repository.rs.j2"),
        "src/modules/{m}/repository.rs",
        "",
    ),
    (
        "web.rs",
        include_str!("../plantillas/recurso/web.rs.j2"),
        "src/modules/{m}/web.rs",
        "web",
    ),
    (
        "api.rs",
        include_str!("../plantillas/recurso/api.rs.j2"),
        "src/modules/{m}/api.rs",
        "api",
    ),
    (
        "index.html",
        include_str!("../plantillas/recurso/index.html.j2"),
        "templates/{m}/index.html",
        "web",
    ),
    (
        "rows.html",
        include_str!("../plantillas/recurso/rows.html.j2"),
        "templates/{m}/rows.html",
        "web",
    ),
    (
        "show.html",
        include_str!("../plantillas/recurso/show.html.j2"),
        "templates/{m}/show.html",
        "web",
    ),
    (
        "form.html",
        include_str!("../plantillas/recurso/form.html.j2"),
        "templates/{m}/form.html",
        "web",
    ),
    (
        "tests.rs",
        include_str!("../plantillas/recurso/tests.rs.j2"),
        "tests/app/{m}.rs",
        "",
    ),
];
/// Sección que se añade al detalle del recurso al que apunta una referencia.
const RELACIONADO: &str = include_str!("../plantillas/recurso/related.html.j2");
const MIGRACION: &str = include_str!("../plantillas/recurso/migration.sql.j2");

pub struct Opciones<'a> {
    pub nombre: &'a str,
    pub plural: Option<&'a str>,
    pub campos: &'a [String],
    pub compartido: bool,
    pub simular: bool,
}

pub fn crear(raiz: &Path, opciones: &Opciones) -> Result<()> {
    let mut manifiesto = Manifiesto::leer(raiz)?;
    let singular = identificador(opciones.nombre)?;
    let etiqueta_plural = match opciones.plural {
        Some(plural) => visible(plural),
        None => visible(&plural(opciones.nombre.trim())),
    };
    let modulo = identificador(&etiqueta_plural)?;
    permitido(&modulo)?;
    permitido(&singular)?;
    ensure!(
        manifiesto
            .recursos
            .iter()
            .all(|recurso| recurso.modulo != modulo),
        "resource '{modulo}' already exists"
    );
    ensure!(
        !opciones.campos.is_empty(),
        "add at least one field.\n\n{}",
        campos::AYUDA
    );

    let mut campos: Vec<Campo> = Vec::new();
    for definicion in opciones.campos {
        let campo = campos::leer(definicion, &manifiesto.recursos)?;
        ensure!(
            campos.iter().all(|otro| otro.nombre != campo.nombre),
            "field '{}' is repeated",
            campo.nombre
        );
        campos.push(campo);
    }
    let cuentas = manifiesto.con_cuentas();
    let propio = cuentas && !opciones.compartido;
    if !propio {
        for campo in &campos {
            ensure!(
                campo.destino.as_ref().is_none_or(|destino| !destino.propio),
                "'{}' points to a resource that is private to each account: sharing this one would expose it",
                campo.nombre
            );
        }
    }

    // $1 es el id y, si hay dueño, $2 es user_id.
    let primero = if propio { 3 } else { 2 };
    let titulo = campos
        .iter()
        .find(|campo| campo.tipo == Tipo::Texto && !campo.opcional)
        .map(|campo| campo.nombre.clone());
    // Un módulo al que apuntan dos campos se importa y se consulta una vez.
    let mut destinos: Vec<&Recurso> = Vec::new();
    for destino in campos.iter().filter_map(|campo| campo.destino.as_ref()) {
        if !destinos.contains(&destino) {
            destinos.push(destino);
        }
    }
    let filtros: Vec<&Campo> = campos.iter().filter(|campo| campo.filtrable()).collect();
    let alguno = |prueba: fn(&Campo) -> bool| campos.iter().any(prueba);
    let hay = context! {
        filtro => titulo.is_some() || !filtros.is_empty(),
        texto => alguno(|c| c.max > 0),
        opciones => alguno(|c| c.tipo == Tipo::Opciones),
        fecha => alguno(|c| c.tipo == Tipo::Fecha),
        conversion => alguno(|c| matches!(c.tipo, Tipo::Entero | Tipo::Dinero | Tipo::Fecha | Tipo::Ref)),
        restriccion => alguno(|c| c.unico || c.destino.is_some()),
        ref_propia => alguno(|c| c.destino.as_ref().is_some_and(|d| d.propio)),
        ref_requerida => alguno(|c| c.destino.is_some() && !c.opcional),
        unico_requerido => alguno(|c| c.unico && !c.opcional),
        requerido => alguno(|c| !c.opcional && c.tipo != Tipo::Bool),
    };
    let contexto = context! {
        web => manifiesto.web(),
        api => manifiesto.api(),
        cuentas,
        propio,
        modulo => &modulo,
        ruta => modulo.replace('_', "-"),
        estructura => pascal(&singular),
        etiqueta => visible(opciones.nombre),
        etiqueta_plural => &etiqueta_plural,
        titulo,
        primero,
        columnas => campos.iter().map(|campo| campo.nombre.as_str()).collect::<Vec<_>>().join(", "),
        valores => (0..campos.len()).map(|n| format!("${}", n + primero)).collect::<Vec<_>>().join(", "),
        campos => Serde(&campos),
        destinos => Serde(&destinos),
        filtros => Serde(&filtros),
        hay,
    };

    let entorno = entorno()?;
    let mut plan = Plan::default();
    let mut avisos = Vec::new();
    for (nombre, plantilla, destino, solo) in ARCHIVOS {
        if (*solo == "web" && !manifiesto.web()) || (*solo == "api" && !manifiesto.api()) {
            continue;
        }
        let texto = entorno.render_named_str(nombre, plantilla, &contexto)?;
        plan.crear(destino.replace("{m}", &modulo), texto);
    }
    let migracion = entorno.render_named_str("migration.sql", MIGRACION, &contexto)?;
    plan.crear(
        format!("migrations/{:04}_{modulo}.sql", siguiente_migracion(raiz)?),
        migracion,
    );

    let modulos = "src/modules/mod.rs";
    plan.insertar(
        raiz,
        modulos,
        "// nodia:modulos",
        &format!("pub mod {modulo};"),
    )?;
    if manifiesto.web() {
        plan.insertar(
            raiz,
            modulos,
            "// nodia:web",
            &format!("        .merge({modulo}::web::router())"),
        )?;
        let enlace = format!(
            "<a href=\"/{}\">{etiqueta_plural}</a>",
            modulo.replace('_', "-")
        );
        plan.insertar(raiz, "templates/nav.html", "{# nodia:nav #}", &enlace)?;
        for campo in &campos {
            let Some(destino) = &campo.destino else {
                continue;
            };
            let repetido = campos
                .iter()
                .filter(|otro| otro.destino.as_ref() == Some(destino))
                .count()
                > 1;
            let seccion = entorno.render_str(
                RELACIONADO,
                context! {
                    ruta => modulo.replace('_', "-"),
                    campo => &campo.nombre,
                    encabezado => if repetido {
                        format!("{etiqueta_plural} ({})", campo.etiqueta.to_lowercase())
                    } else {
                        etiqueta_plural.clone()
                    },
                },
            )?;
            // El detalle se puede haber rediseñado o borrado: no es motivo para fallar.
            let detalle = format!("templates/{}/show.html", destino.modulo);
            if plan
                .insertar(raiz, &detalle, "{# nodia:relacionados #}", &seccion)
                .is_err()
            {
                avisos.push(format!(
                    "{detalle} has no '{{# nodia:relacionados #}}' marker, so {modulo} will not be listed there."
                ));
            }
        }
    }
    if manifiesto.api() {
        plan.insertar(
            raiz,
            modulos,
            "// nodia:api",
            &format!("        .merge({modulo}::api::router())"),
        )?;
    }
    plan.insertar(
        raiz,
        "tests/app/main.rs",
        "// nodia:pruebas",
        &format!("mod {modulo};"),
    )?;
    manifiesto.recursos.push(Recurso {
        modulo: modulo.clone(),
        propio,
    });
    plan.reemplazar(ARCHIVO, manifiesto.texto()?);

    if opciones.simular {
        print!("{}", plan.resumen());
        return Ok(());
    }
    plan.aplicar(raiz)?;
    formatear(raiz);
    print!("{}", plan.resumen());
    println!("\nAdded '{modulo}'. `make dev` applies the migration on start.");
    for aviso in avisos {
        println!("\nwarning: {aviso}");
    }
    if opciones.compartido && manifiesto.registro_abierto() {
        println!(
            "\nwarning: sign-up is open, so anyone who creates an account can see and edit this data."
        );
    }
    Ok(())
}

/// Delimitadores `[[ ]]` y `[% %]`: `{{ }}` es de Askama y `{}` de Rust.
fn entorno() -> Result<Environment<'static>> {
    let mut entorno = Environment::new();
    entorno.set_syntax(
        SyntaxConfig::builder()
            .block_delimiters("[%", "%]")
            .variable_delimiters("[[", "]]")
            .comment_delimiters("[##", "##]")
            .trim_blocks(true)
            .lstrip_blocks(true)
            .keep_trailing_newline(true)
            .build()?,
    );
    entorno.set_undefined_behavior(UndefinedBehavior::Strict);
    entorno.set_auto_escape_callback(|_| minijinja::AutoEscape::None);
    Ok(entorno)
}

fn siguiente_migracion(raiz: &Path) -> Result<u64> {
    let mut mayor = 0;
    for entrada in
        fs::read_dir(raiz.join("migrations")).context("the migrations folder is missing")?
    {
        let nombre = entrada?.file_name();
        let nombre = nombre.to_string_lossy();
        if let Some(numero) = nombre
            .split('_')
            .next()
            .and_then(|numero| numero.parse().ok())
        {
            mayor = u64::max(mayor, numero);
        }
    }
    Ok(mayor + 1)
}
