//! De nombres en español («Categoría») a identificadores de Rust y SQL («categorias»).

use anyhow::{Result, ensure};

/// Palabras que rompen Rust o PostgreSQL, o que la plantilla ya usa.
const RESERVADAS: &[&str] = &[
    "accounts",
    "all",
    "analyze",
    "and",
    "any",
    "api",
    "array",
    "as",
    "asc",
    "assets",
    "async",
    "await",
    "base",
    "before",
    "break",
    "case",
    "cast",
    "check",
    "client",
    "collate",
    "column",
    "const",
    "constraint",
    "continue",
    "crate",
    "create",
    "created_at",
    "default",
    "desc",
    "distinct",
    "do",
    "dyn",
    "else",
    "end",
    "enum",
    "errors",
    "except",
    "extern",
    "false",
    "fetch",
    "fn",
    "for",
    "foreign",
    "form",
    "from",
    "gen",
    "grant",
    "group",
    "having",
    "health",
    "id",
    "if",
    "impl",
    "in",
    "input",
    "intersect",
    "into",
    "label",
    "leading",
    "let",
    "limit",
    "loop",
    "main",
    "match",
    "mod",
    "move",
    "mut",
    "name",
    "not",
    "null",
    "offset",
    "on",
    "only",
    "or",
    "order",
    "override",
    "page",
    "params",
    "primary",
    "pub",
    "q",
    "query",
    "ref",
    "references",
    "return",
    "returning",
    "row",
    "rows",
    "select",
    "self",
    "smtp",
    "some",
    "state",
    "static",
    "struct",
    "super",
    "table",
    "then",
    "to",
    "trailing",
    "trait",
    "true",
    "try",
    "type",
    "union",
    "unique",
    "unsafe",
    "updated_at",
    "use",
    "user",
    "user_id",
    "users",
    "using",
    "value",
    "when",
    "where",
    "while",
    "window",
    "with",
    "yield",
];

/// «FechaEntrega», «fecha entrega» o «fecha_entrega» → `fecha_entrega`.
pub fn identificador(texto: &str) -> Result<String> {
    let mut salida = String::new();
    let mut previa_minuscula = false;
    for letra in texto.trim().chars() {
        if letra.is_uppercase() && previa_minuscula {
            salida.push('_');
        }
        previa_minuscula = letra.is_lowercase() || letra.is_ascii_digit();
        for letra in letra.to_lowercase() {
            salida.push(match letra {
                'á' => 'a',
                'é' => 'e',
                'í' => 'i',
                'ó' => 'o',
                'ú' | 'ü' => 'u',
                'ñ' => 'n',
                ' ' | '-' => '_',
                otra => otra,
            });
        }
    }
    ensure!(
        salida.starts_with(|letra: char| letra.is_ascii_lowercase())
            && salida
                .chars()
                .all(|letra| letra.is_ascii_lowercase() || letra.is_ascii_digit() || letra == '_')
            && !salida.ends_with('_')
            && !salida.contains("__"),
        "'{texto}' is not a valid name: use letters, numbers and underscores"
    );
    // PostgreSQL corta a 63 caracteres, y los nombres de constraints suman tabla y campo.
    ensure!(
        salida.len() <= 25,
        "'{texto}' is too long (25 characters at most)"
    );
    Ok(salida)
}

pub fn permitido(nombre: &str) -> Result<()> {
    ensure!(
        !RESERVADAS.contains(&nombre),
        "'{nombre}' is reserved; use another name"
    );
    Ok(())
}

/// Plural español de la última palabra.
pub fn plural(palabra: &str) -> String {
    let sin_tilde = [
        ("ón", "ones"),
        ("án", "anes"),
        ("ín", "ines"),
        ("és", "eses"),
    ];
    for (final_, cambio) in sin_tilde {
        if let Some(raiz) = palabra.strip_suffix(final_) {
            return format!("{raiz}{cambio}");
        }
    }
    if let Some(raiz) = palabra.strip_suffix('z') {
        return format!("{raiz}ces");
    }
    match palabra.chars().last() {
        Some('a' | 'e' | 'i' | 'o' | 'u' | 'á' | 'é' | 'ó') => format!("{palabra}s"),
        Some('s' | 'x') => palabra.to_owned(),
        _ => format!("{palabra}es"),
    }
}

/// `fecha_entrega` → `FechaEntrega`.
pub fn pascal(identificador: &str) -> String {
    identificador.split('_').map(mayuscula).collect()
}

/// «fecha_entrega» o «FechaEntrega» → «Fecha entrega». Conserva las tildes.
pub fn visible(texto: &str) -> String {
    let mut salida = String::new();
    let mut previa_minuscula = false;
    for letra in texto.trim().chars() {
        if letra.is_uppercase() && previa_minuscula {
            salida.push(' ');
        }
        previa_minuscula = letra.is_lowercase();
        match letra {
            '_' | '-' => salida.push(' '),
            otra => salida.extend(otra.to_lowercase()),
        }
    }
    mayuscula(&salida)
}

fn mayuscula(texto: &str) -> String {
    let mut letras = texto.chars();
    match letras.next() {
        Some(primera) => primera.to_uppercase().chain(letras).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convierte_nombres() {
        assert_eq!(identificador("Categoría").unwrap(), "categoria");
        assert_eq!(identificador("FechaEntrega").unwrap(), "fecha_entrega");
        assert_eq!(identificador("año").unwrap(), "ano");
        assert_eq!(pascal("orden_compra"), "OrdenCompra");
        assert_eq!(visible("OrdenCompra"), "Orden compra");
        assert_eq!(visible("teléfono"), "Teléfono");
        for malo in ["", "1a", "a-", "a;b", "a.b", "a\"b", "x__y"] {
            assert!(identificador(malo).is_err(), "{malo}");
        }
        assert!(permitido("order").is_err());
    }

    #[test]
    fn plurales() {
        for (uno, varios) in [
            ("producto", "productos"),
            ("orden", "ordenes"),
            ("cotización", "cotizaciones"),
            ("lápiz", "lápices"),
            ("café", "cafés"),
            ("mes", "mes"),
        ] {
            assert_eq!(plural(uno), varios);
        }
    }
}
