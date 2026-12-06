use fixed_decimal::{Decimal, Sign};
use icu_decimal::DecimalFormatter;
use icu_experimental::dimension::currency::CurrencyType;
use icu_experimental::dimension::currency::formatter::CurrencyFormatter;
use icu_locale::{LanguageIdentifier, Locale};
use writeable::Writeable;

use super::number::{Number, Value, number_with_in};

/// An amount of money in the current locale, with the currency's symbol where the locale's
/// CLDR pattern puts it and the currency's own number of fraction digits, rounding halves away
/// from zero: `currency(1234.5, "EUR")` is `"€1,234.50"` in `en` and `"1234,50 €"` in `et`, and
/// `currency(1234.5, "JPY")` is `"¥1,235"` in `en`.
///
/// `code` is an ISO 4217 code: three ASCII letters, in either case (`"eur"` is `"EUR"`). A
/// well-formed code CLDR has no data for shows as itself, uppercased, in the symbol's place with
/// two fraction digits (`"XYZ 1,234.50"` in `en`); any other `code` follows the number with two
/// fraction digits after a no-break space (`"1,234.50 euro"`). `NaN` and infinities take the
/// number's place (`"€NaN"`, `"-€∞"`), and an amount that rounds to zero shows without a sign.
#[must_use]
pub fn currency(amount: impl Number, code: &str) -> String {
    currency_in(&crate::locale(), amount, code)
}

/// [`currency`] in `locale`.
#[must_use]
pub fn currency_in(locale: &str, amount: impl Number, code: &str) -> String {
    let Some(currency) = iso_code(code) else {
        return plain(locale, amount, code);
    };
    let language = super::icu_language(locale);
    let formatters = super::cached(&FORMATTERS, (language.clone(), currency), || {
        Formatters::new(&language, currency)
    });
    let Some(formatters) = formatters.as_ref() else {
        return plain(locale, amount, code);
    };
    match Value::of(amount) {
        Value::Finite(decimal) => formatters.write(&decimal),
        Value::NotANumber => formatters.write_symbol(Sign::None, "NaN"),
        Value::Infinite(sign) => formatters.write_symbol(sign, "∞"),
    }
}

fn iso_code(code: &str) -> Option<CurrencyType> {
    let well_formed = code.len() == 3 && code.bytes().all(|byte| byte.is_ascii_alphabetic());
    well_formed
        .then(|| CurrencyType::try_from_str(&code.to_ascii_uppercase()).ok())
        .flatten()
}

fn plain(locale: &str, amount: impl Number, code: &str) -> String {
    let number = number_with_in(locale, amount, 2);
    if code.is_empty() {
        number
    } else {
        format!("{number}\u{a0}{code}")
    }
}

/// The formatters of one language and currency: with the symbol, and the bare amount, which
/// has the same digits and separators. Construction only fails without data, which compiled
/// data always has.
struct Formatters {
    symbol: CurrencyFormatter<DecimalFormatter>,
    amount: CurrencyFormatter<DecimalFormatter>,
}

thread_local! {
    // Keyed by language and currency; any well-formed code is accepted, so the cache starts
    // over at `FORMATTERS_LIMIT` entries.
    static FORMATTERS: super::Formatters<(LanguageIdentifier, CurrencyType), Option<Formatters>> =
        Default::default();
}

impl Formatters {
    fn new(language: &LanguageIdentifier, currency: CurrencyType) -> Option<Self> {
        let locale = Locale::from(language.clone());
        let symbol = CurrencyFormatter::try_new_symbol((&locale).into(), currency, Default::default()).ok()?;
        let amount = CurrencyFormatter::try_new_no_currency((&locale).into(), currency, Default::default()).ok()?;
        Some(Self { symbol, amount })
    }

    fn write(&self, value: &Decimal) -> String {
        // ICU keeps the sign of an amount that rounds to zero: -0.001 would be "-€0.00".
        let zero = Decimal::from(0);
        let mut absolute = value.clone();
        absolute.sign = Sign::None;
        let rounds_to_zero = text(&self.amount, &absolute) == text(&self.amount, &zero);
        text(&self.symbol, if rounds_to_zero { &zero } else { value })
    }

    /// `symbol` in place of the amount `1` with `sign`, keeping the locale's sign and pattern.
    fn write_symbol(&self, sign: Sign, symbol: &str) -> String {
        let mut one = Decimal::from(1);
        let digits = text(&self.amount, &one);
        one.sign = sign;
        text(&self.symbol, &one).replacen(&digits, symbol, 1)
    }
}

fn text(formatter: &CurrencyFormatter<DecimalFormatter>, value: &Decimal) -> String {
    formatter.format_fixed_decimal(value).write_to_string().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NBSP: char = '\u{a0}';
    const MINUS: char = '\u{2212}';

    #[test]
    fn estonian_and_english_money() {
        assert_eq!(currency_in("et", 1234.5, "EUR"), format!("1234,50{NBSP}€"));
        assert_eq!(currency_in("et", 12345.5, "EUR"), format!("12{NBSP}345,50{NBSP}€"));
        assert_eq!(currency_in("en", 1234.5, "EUR"), "€1,234.50");
        assert_eq!(currency_in("en", 1234.5, "USD"), "$1,234.50");
        assert_eq!(currency_in("et", 1234.5, "USD"), format!("1234,50{NBSP}$"));
        assert_eq!(currency_in("en", 1234.5, "GBP"), "£1,234.50");
    }

    #[test]
    fn fraction_digits_follow_the_currency() {
        assert_eq!(currency_in("en", 1234.5, "JPY"), "¥1,235");
        assert_eq!(currency_in("et", 1234.5, "JPY"), format!("1235{NBSP}¥"));
        assert_eq!(currency_in("en", 1.2345, "BHD"), format!("BHD{NBSP}1.235"));
        assert_eq!(currency_in("en", 0.125, "EUR"), "€0.13");
        assert_eq!(currency_in("en", 7, "EUR"), "€7.00");
    }

    #[test]
    fn negative_and_zero_amounts() {
        assert_eq!(currency_in("en", -1234.5, "EUR"), "-€1,234.50");
        assert_eq!(currency_in("et", -1234.5, "EUR"), format!("{MINUS}1234,50{NBSP}€"));
        assert_eq!(currency_in("en", 0, "EUR"), "€0.00");
        assert_eq!(currency_in("en", -0.0, "EUR"), "€0.00");
        assert_eq!(currency_in("en", -0.001, "EUR"), "€0.00");
        assert_eq!(currency_in("et", -0.4, "JPY"), format!("0{NBSP}¥"));
    }

    #[test]
    fn special_and_extreme_values_never_panic() {
        assert_eq!(currency_in("en", f64::NAN, "EUR"), "€NaN");
        assert_eq!(currency_in("en", f64::INFINITY, "EUR"), "€∞");
        assert_eq!(currency_in("en", f64::NEG_INFINITY, "EUR"), "-€∞");
        assert_eq!(currency_in("et", f64::NEG_INFINITY, "EUR"), format!("{MINUS}∞{NBSP}€"));
        assert_eq!(currency_in("et", f64::NAN, "JPY"), format!("NaN{NBSP}¥"));
        assert_eq!(currency_in("en", i64::MIN, "USD"), "-$9,223,372,036,854,775,808.00");
        let huge = currency_in("en", f64::MAX, "EUR");
        assert!(huge.starts_with("€179,769,313,486,231,570,000,"), "{huge}");
        assert!(huge.ends_with(".00"), "{huge}");
    }

    #[test]
    fn codes_are_case_insensitive() {
        assert_eq!(currency_in("et", 1234.5, "eur"), format!("1234,50{NBSP}€"));
        assert_eq!(currency_in("en", 1234.5, "Usd"), "$1,234.50");
        assert_eq!(currency_in("en", 1234.5, "xyz"), format!("XYZ{NBSP}1,234.50"));
    }

    #[test]
    fn codes_without_data_show_the_code() {
        assert_eq!(currency_in("en", 1234.5, "XYZ"), format!("XYZ{NBSP}1,234.50"));
        assert_eq!(currency_in("et", 1234.5, "XYZ"), format!("1234,50{NBSP}XYZ"));
    }

    #[test]
    fn malformed_codes_show_the_number_and_the_code() {
        assert_eq!(currency_in("en", 1234.5, "euro"), format!("1,234.50{NBSP}euro"));
        assert_eq!(currency_in("en", 1234.5, "E1R"), format!("1,234.50{NBSP}E1R"));
        assert_eq!(currency_in("en", 1234.5, "€"), format!("1,234.50{NBSP}€"));
        assert_eq!(currency_in("en", 1234.5, ""), "1,234.50");
        assert_eq!(currency_in("en", f64::NAN, "??"), format!("NaN{NBSP}??"));
    }

    #[test]
    fn locales_icu_does_not_know_format_with_the_root_locale() {
        assert_eq!(currency_in("tlh", 1234.5, "EUR"), format!("€{NBSP}1,234.50"));
    }

    #[test]
    fn requested_codes_do_not_grow_the_cache() {
        let letters = || b'A'..=b'Z';
        for code in letters().flat_map(|a| letters().map(move |b| format!("X{}{}", a as char, b as char))) {
            assert!(!currency_in("en", 1, &code).is_empty(), "{code}");
            assert!(FORMATTERS.with_borrow(std::collections::HashMap::len) <= super::super::FORMATTERS_LIMIT);
        }
    }
}
