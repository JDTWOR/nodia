//! Validación común a la API y a los formularios.

use std::collections::BTreeMap;

use time::{Date, format_description::BorrowedFormatItem, macros::format_description};
use uuid::Uuid;

const DATE: &[BorrowedFormatItem<'static>] = format_description!("[year]-[month]-[day]");

/// Pares de valor guardado y texto visible.
pub type Options = &'static [(&'static str, &'static str)];

/// Un mensaje por campo. El primero que se añade gana.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FieldErrors(BTreeMap<&'static str, String>);

impl FieldErrors {
    pub fn add(&mut self, field: &'static str, message: impl Into<String>) {
        self.0.entry(field).or_insert_with(|| message.into());
    }

    pub fn get(&self, field: &str) -> Option<&str> {
        self.0.get(field).map(String::as_str)
    }

    pub fn first(&self) -> Option<&str> {
        self.0.values().next().map(String::as_str)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn into_inner(self) -> BTreeMap<&'static str, String> {
        self.0
    }

    /// Recorta espacios y exige entre 1 y `max` caracteres.
    pub fn text(&mut self, field: &'static str, value: &mut String, max: usize) {
        *value = value.trim().to_owned();
        if value.is_empty() {
            self.add(field, "Este campo es obligatorio.");
        }
        self.limits(field, value, max);
    }

    /// Como `text`, pero vacío equivale a no tener valor.
    pub fn optional_text(&mut self, field: &'static str, value: &mut Option<String>, max: usize) {
        *value = value
            .take()
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty());
        if let Some(text) = value {
            self.limits(field, text, max);
        }
    }

    fn limits(&mut self, field: &'static str, value: &str, max: usize) {
        if value.chars().count() > max {
            self.add(field, format!("No puede pasar de {max} caracteres."));
        }
        // PostgreSQL no admite el carácter nulo en TEXT.
        if value.contains('\0') {
            self.add(field, "Contiene caracteres no válidos.");
        }
    }

    pub fn one_of(&mut self, field: &'static str, value: &str, options: Options) {
        if !options.iter().any(|(option, _)| *option == value) {
            self.add(field, "Elige una de las opciones.");
        }
    }

    /// Convierte el texto de un formulario. Si falla, anota el error y devuelve `fallback`
    /// para poder seguir revisando los demás campos.
    pub fn parse<T>(
        &mut self,
        field: &'static str,
        raw: &str,
        parse: fn(&str) -> Result<T, &'static str>,
        fallback: T,
    ) -> T {
        if raw.trim().is_empty() {
            self.add(field, "Este campo es obligatorio.");
            return fallback;
        }
        self.parse_optional(field, raw, parse).unwrap_or(fallback)
    }

    pub fn parse_optional<T>(
        &mut self,
        field: &'static str,
        raw: &str,
        parse: fn(&str) -> Result<T, &'static str>,
    ) -> Option<T> {
        let raw = raw.trim();
        if raw.is_empty() {
            return None;
        }
        parse(raw).map_err(|message| self.add(field, message)).ok()
    }
}

pub fn integer(raw: &str) -> Result<i64, &'static str> {
    raw.parse().map_err(|_| "Escribe un número entero.")
}

pub fn date(raw: &str) -> Result<Date, &'static str> {
    Date::parse(raw, DATE).map_err(|_| "Escribe una fecha válida.")
}

pub fn uuid(raw: &str) -> Result<Uuid, &'static str> {
    raw.parse().map_err(|_| "Elige una de las opciones.")
}

/// De «1250.50» o «1250,50» a centavos. Rechaza separadores de miles: «1.250» es ambiguo.
pub fn money(raw: &str) -> Result<i64, &'static str> {
    const ERROR: &str = "Escribe un monto sin separador de miles, como 1250.50.";
    let (negative, digits) = match raw.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, raw),
    };
    let (whole, cents) = digits.split_once(['.', ',']).unwrap_or((digits, "0"));
    let valid = |text: &str, max: usize| {
        (1..=max).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
    };
    if !valid(whole, 15) || !valid(cents, 2) {
        return Err(ERROR);
    }
    let whole: i64 = whole.parse().map_err(|_| ERROR)?;
    // «,5» son 50 centavos, no 5.
    let cents: i64 = format!("{cents:0<2}").parse().map_err(|_| ERROR)?;
    let total = whole * 100 + cents;
    Ok(if negative { -total } else { total })
}

/// Texto visible de una opción; si no se reconoce, el valor tal cual.
pub fn option_label(options: Options, value: &str) -> String {
    options
        .iter()
        .find(|(option, _)| *option == value)
        .map_or(value, |(_, label)| *label)
        .to_owned()
}

pub fn date_text(date: Date) -> String {
    format!(
        "{:02}/{:02}/{}",
        date.day(),
        u8::from(date.month()),
        date.year()
    )
}

pub fn money_text(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let cents = cents.unsigned_abs();
    format!("{sign}{}.{:02}", cents / 100, cents % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dinero() {
        for (raw, cents) in [
            ("1250.50", 125050),
            ("1250,5", 125050),
            ("7", 700),
            ("-0.05", -5),
        ] {
            assert_eq!(money(raw), Ok(cents), "{raw}");
        }
        for raw in [
            "1.250",
            "1.250,00",
            "",
            "-",
            ".5",
            "1e3",
            "9999999999999999",
        ] {
            assert!(money(raw).is_err(), "{raw}");
        }
        assert_eq!(money_text(-5), "-0.05");
        assert_eq!(money_text(125050), "1250.50");
    }

    #[test]
    fn texto_por_caracteres() {
        let mut errors = FieldErrors::default();
        let mut value = format!("  {} ", "ñ".repeat(5));
        errors.text("a", &mut value, 5);
        assert!(errors.is_empty() && value == "ñññññ");
        errors.text("b", &mut "  ".to_owned(), 5);
        errors.text("c", &mut "ñ".repeat(6), 5);
        assert!(errors.get("b").is_some() && errors.get("c").is_some());
    }
}
