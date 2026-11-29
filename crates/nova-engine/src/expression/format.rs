//! Formatação de valores usada pelas expressões e pela propriedade `format`.
//!
//! O idioma de formatação é o do relatório (`meta.locale`: pt-BR, en-US ou es-ES; padrão
//! pt-BR). Ele vale para a thread do render: [`set_locale`] é chamado no início de cada
//! processamento (o layout roda inteiro numa thread), e as funções leem [`locale`].

use std::cell::Cell;

use chrono::{NaiveDate, NaiveDateTime};

/// Idiomas de formatação suportados.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Locale {
    #[default]
    PtBr,
    EnUs,
    EsEs,
}

impl Locale {
    /// `pt-BR`, `en-US`, `es-ES` (sem distinguir maiúsculas; `pt`, `en`, `es` também valem).
    pub fn parse(tag: &str) -> Option<Self> {
        match tag.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "pt-br" | "pt" => Some(Self::PtBr),
            "en-us" | "en" => Some(Self::EnUs),
            "es-es" | "es" => Some(Self::EsEs),
            _ => None,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::PtBr => "pt-BR",
            Self::EnUs => "en-US",
            Self::EsEs => "es-ES",
        }
    }

    /// (milhar, decimal)
    fn separators(self) -> (char, char) {
        match self {
            Self::EnUs => (',', '.'),
            Self::PtBr | Self::EsEs => ('.', ','),
        }
    }

    fn default_date(self) -> &'static str {
        match self {
            Self::EnUs => "%m/%d/%Y",
            Self::PtBr | Self::EsEs => "%d/%m/%Y",
        }
    }

    fn months(self) -> [&'static str; 12] {
        match self {
            Self::PtBr => ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro", "outubro", "novembro", "dezembro"],
            Self::EnUs => ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
            Self::EsEs => ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
        }
    }

    fn weekdays(self) -> [&'static str; 7] {
        // segunda-feira primeiro (chrono: `weekday().num_days_from_monday()`)
        match self {
            Self::PtBr => ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"],
            Self::EnUs => ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
            Self::EsEs => ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"],
        }
    }
}

thread_local! {
    static CURRENT: Cell<Locale> = const { Cell::new(Locale::PtBr) };
}

/// Define o idioma de formatação da thread atual (início de cada render).
pub fn set_locale(l: Locale) {
    CURRENT.with(|c| c.set(l));
}

/// Idioma de formatação da thread atual.
pub fn locale() -> Locale {
    CURRENT.with(Cell::get)
}

/// Float sem zeros à direita (até 6 casas), sem separador de milhar.
pub fn plain_float(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        return format!("{}", v as i64);
    }
    let s = format!("{v:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Número com separadores (`thousands`, `decimal`) e `decimals` casas.
pub fn number_with(v: f64, decimals: usize, thousands: char, decimal: char) -> String {
    let s = format!("{:.*}", decimals, v.abs());
    let (int_part, frac_part) = s.split_once('.').unwrap_or((&s, ""));
    let mut grouped = String::new();
    for (i, ch) in int_part.chars().enumerate() {
        if i > 0 && (int_part.len() - i) % 3 == 0 {
            grouped.push(thousands);
        }
        grouped.push(ch);
    }
    let sign = if v < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0') { "-" } else { "" };
    if frac_part.is_empty() {
        format!("{sign}{grouped}")
    } else {
        format!("{sign}{grouped}{decimal}{frac_part}")
    }
}

/// Número com os separadores do idioma do relatório.
pub fn number_loc(v: f64, decimals: usize) -> String {
    let (t, d) = locale().separators();
    number_with(v, decimals, t, d)
}

/// Mantido por compatibilidade: separadores do idioma do relatório (pt-BR por padrão).
pub fn number_br(v: f64, decimals: usize) -> String {
    number_loc(v, decimals)
}

/// Moeda: símbolo pela moeda; separadores e posição pelo idioma do relatório.
/// pt-BR mantém exatamente o formato anterior (`R$ 1.500,00`, `US$ 99.90`).
pub fn currency(v: f64, code: &str) -> String {
    let code = code.to_uppercase();
    match locale() {
        Locale::PtBr => match code.as_str() {
            "BRL" => format!("R$ {}", number_with(v, 2, '.', ',')),
            "USD" => format!("US$ {}", number_with(v, 2, ',', '.')),
            "EUR" => format!("€ {}", number_with(v, 2, '.', ',')),
            "GBP" => format!("£ {}", number_with(v, 2, ',', '.')),
            other => format!("{other} {}", number_with(v, 2, '.', ',')),
        },
        Locale::EnUs => {
            let n = number_with(v.abs(), 2, ',', '.');
            let sign = if v < 0.0 && n.chars().any(|c| c.is_ascii_digit() && c != '0') { "-" } else { "" };
            match code.as_str() {
                "USD" => format!("{sign}${n}"),
                "BRL" => format!("{sign}R${n}"),
                "EUR" => format!("{sign}€{n}"),
                "GBP" => format!("{sign}£{n}"),
                other => format!("{sign}{other} {n}"),
            }
        }
        Locale::EsEs => {
            let n = number_with(v, 2, '.', ',');
            match code.as_str() {
                "EUR" => format!("{n} €"),
                "USD" => format!("{n} US$"),
                "BRL" => format!("{n} R$"),
                "GBP" => format!("{n} £"),
                other => format!("{n} {other}"),
            }
        }
    }
}

pub fn percent(v: f64, decimals: usize) -> String {
    match locale() {
        Locale::EsEs => format!("{} %", number_loc(v * 100.0, decimals)),
        _ => format!("{}%", number_loc(v * 100.0, decimals)),
    }
}

/// `strftime` com nomes de mês e dia da semana no idioma do relatório (`%B`, `%b`, `%A`, `%a`).
fn format_localized<T: chrono::Datelike>(d: &T, pattern: &str, render: impl Fn(&str) -> String) -> String {
    let l = locale();
    let month = l.months()[d.month0() as usize];
    let day = l.weekdays()[d.weekday().num_days_from_monday() as usize];
    let short = |s: &str| s.chars().take(3).collect::<String>();
    // substitui os nomes antes do chrono, protegendo `%%`
    let p = pattern
        .replace("%%", "\u{1}")
        .replace("%B", month)
        .replace("%b", &short(month))
        .replace("%h", &short(month))
        .replace("%A", day)
        .replace("%a", &short(day));
    render(&p).replace('\u{1}', "%")
}

/// Formata texto ISO (`AAAA-MM-DD` ou `AAAA-MM-DD HH:MM:SS`) com padrão strftime.
pub fn date(value: &str, pattern: &str) -> String {
    let v = value.trim();
    let pattern = if pattern.trim().is_empty() { locale().default_date() } else { pattern };
    if let Ok(dt) = NaiveDateTime::parse_from_str(v, "%Y-%m-%d %H:%M:%S")
        .or_else(|_| NaiveDateTime::parse_from_str(v, "%Y-%m-%dT%H:%M:%S"))
    {
        return format_localized(&dt, pattern, |p| dt.format(p).to_string());
    }
    if let Ok(d) = NaiveDate::parse_from_str(v.get(..10).unwrap_or(v), "%Y-%m-%d") {
        return format_localized(&d, pattern, |p| d.format(p).to_string());
    }
    value.to_string()
}

/// Aplica uma especificação de formato do elemento (`currency:BRL`, `number:2`,
/// `percent:1`, `date:%d/%m/%Y`, `upper`, `lower`).
pub fn apply_spec(text: &str, numeric: Option<f64>, spec: &str) -> String {
    let (kind, arg) = spec.split_once(':').map_or((spec, ""), |(k, a)| (k, a));
    let decimals = |default: usize| arg.trim().parse().unwrap_or(default);
    match (kind.trim(), numeric) {
        ("currency", Some(n)) => currency(n, if arg.is_empty() { "BRL" } else { arg }),
        ("number", Some(n)) => number_loc(n, decimals(2)),
        ("number_en", Some(n)) => number_with(n, decimals(2), ',', '.'),
        ("percent", Some(n)) => percent(n, decimals(0)),
        ("integer", Some(n)) => number_loc(n.round(), 0),
        ("date" | "datetime", _) => date(text, arg),
        ("upper", _) => text.to_uppercase(),
        ("lower", _) => text.to_lowercase(),
        _ => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brazilian_number_formatting() {
        assert_eq!(number_br(1234567.891, 2), "1.234.567,89");
        assert_eq!(number_br(-12.5, 2), "-12,50");
        assert_eq!(number_br(-0.001, 2), "0,00");
        assert_eq!(currency(1500.0, "BRL"), "R$ 1.500,00");
        assert_eq!(percent(0.256, 1), "25,6%");
        assert_eq!(plain_float(10.50), "10.5");
    }

    #[test]
    fn report_locale_changes_separators_currency_and_dates() {
        set_locale(Locale::EnUs);
        assert_eq!(number_loc(1234567.891, 2), "1,234,567.89");
        assert_eq!(currency(1500.0, "USD"), "$1,500.00");
        assert_eq!(currency(-2.5, "BRL"), "-R$2.50");
        assert_eq!(percent(0.256, 1), "25.6%");
        assert_eq!(date("2024-03-05", ""), "03/05/2024");
        assert_eq!(date("2024-03-05", "%A, %B %d"), "Tuesday, March 05");
        set_locale(Locale::EsEs);
        assert_eq!(currency(1500.0, "EUR"), "1.500,00 €");
        assert_eq!(percent(0.256, 1), "25,6 %");
        assert_eq!(date("2024-03-05 10:00:00", "%d de %B de %Y (%a)"), "05 de marzo de 2024 (mar)");
        set_locale(Locale::PtBr);
        assert_eq!(date("2024-03-05", "%d %b %Y · %%"), "05 mar 2024 · %");
        assert_eq!(Locale::parse("EN_us"), Some(Locale::EnUs));
        assert_eq!(Locale::parse("fr-FR"), None);
    }

    #[test]
    fn spec_application() {
        assert_eq!(apply_spec("2024-03-05", None, "date:%d/%m/%Y"), "05/03/2024");
        assert_eq!(apply_spec("", Some(99.9), "currency:USD"), "US$ 99.90");
    }
}
