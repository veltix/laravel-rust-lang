use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Display;
use std::rc::Rc;

use fixed_decimal::{Decimal, Sign, SignedRoundingMode, UnsignedRoundingMode};
use icu_decimal::DecimalFormatter;
use icu_experimental::dimension::percent::formatter::PercentFormatter;
use icu_locale::{LanguageIdentifier, Locale};
use writeable::Writeable;

/// A Rust number the formatting functions accept: any integer or float.
pub trait Number: Copy + Display + private::Sealed {}

mod private {
    pub trait Sealed {}
}

macro_rules! numbers {
    ($($ty:ty),*) => {$(
        impl private::Sealed for $ty {}
        impl Number for $ty {}
    )*};
}

numbers!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);

/// A number in the current locale, with at most three fraction digits: `1234.5` is
/// `"1,234.5"` in `en` and `"1234,5"` in `et`.
#[must_use]
pub fn number(value: impl Number) -> String {
    number_in(&crate::locale(), value)
}

/// [`number`] in `locale`.
#[must_use]
pub fn number_in(locale: &str, value: impl Number) -> String {
    format(locale, value, Style::Number, Fraction::AtMost(3))
}

/// A number in the current locale with exactly `fraction_digits` fraction digits, rounding
/// halves away from zero.
#[must_use]
pub fn number_with(value: impl Number, fraction_digits: u8) -> String {
    number_with_in(&crate::locale(), value, fraction_digits)
}

/// [`number_with`] in `locale`.
#[must_use]
pub fn number_with_in(locale: &str, value: impl Number, fraction_digits: u8) -> String {
    format(locale, value, Style::Number, Fraction::Exactly(fraction_digits))
}

/// A ratio as a whole percentage in the current locale: `0.256` is `"26%"`.
#[must_use]
pub fn percent(ratio: impl Number) -> String {
    percent_in(&crate::locale(), ratio)
}

/// [`percent`] in `locale`.
#[must_use]
pub fn percent_in(locale: &str, ratio: impl Number) -> String {
    format(locale, ratio, Style::Percent, Fraction::AtMost(0))
}

/// A byte count in 1024-based units (B, KB, MB, GB, TB) in the current locale, with one
/// fraction digit below 10 and a no-break space before the unit: `"1.2 MB"` in `en`, `"1,2 MB"`
/// in `et`.
#[must_use]
pub fn file_size(bytes: u64) -> String {
    file_size_in(&crate::locale(), bytes)
}

/// [`file_size`] in `locale`.
#[must_use]
pub fn file_size_in(locale: &str, bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];

    if bytes < 1024 {
        return format!("{}\u{a0}B", number_in(locale, bytes));
    }
    #[allow(clippy::cast_precision_loss)]
    let mut size = bytes as f64;
    let mut unit = 0;
    while size >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    // Rounding can reach the next unit: 1023.99 KB shows as 1.0 MB, not 1024 KB.
    if size.round() >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    let digits = if (size * 10.0).round() < 100.0 { 1 } else { 0 };
    format!("{}\u{a0}{}", number_with_in(locale, size, digits), UNITS[unit])
}

#[derive(Clone, Copy)]
enum Style {
    Number,
    Percent,
}

#[derive(Clone, Copy)]
enum Fraction {
    AtMost(u8),
    Exactly(u8),
}

pub(super) enum Value {
    Finite(Decimal),
    NotANumber,
    Infinite(Sign),
}

impl Value {
    pub(super) fn of(number: impl Number) -> Self {
        // Rust prints every integer and float in full, without an exponent.
        match number.to_string().as_str() {
            "NaN" => Self::NotANumber,
            "inf" => Self::Infinite(Sign::None),
            "-inf" => Self::Infinite(Sign::Negative),
            text => Decimal::try_from_str(text).map_or(Self::NotANumber, Self::Finite),
        }
    }
}

/// The formatters of one language. Construction only fails without data, which compiled data
/// always has; a missing formatter falls back to plain digits.
struct Formatters {
    decimal: Option<DecimalFormatter>,
    percent: Option<PercentFormatter<DecimalFormatter>>,
}

/// How many languages each thread keeps formatters for before starting over.
const FORMATTERS_LIMIT: usize = 256;

thread_local! {
    // ICU4X formatters hold `Rc` data and are neither `Send` nor `Sync`, so the cache is per
    // thread. It is keyed by language, script and region; any well-formed script or region is
    // accepted, so the cache starts over at `FORMATTERS_LIMIT` entries.
    static FORMATTERS: RefCell<HashMap<LanguageIdentifier, Rc<Formatters>>> = RefCell::default();
}

impl Formatters {
    fn of(language: LanguageIdentifier) -> Rc<Self> {
        if let Some(cached) = FORMATTERS.with_borrow(|cache| cache.get(&language).cloned()) {
            return cached;
        }
        let formatters = Rc::new(Self::new(&Locale::from(language.clone())));
        FORMATTERS.with_borrow_mut(|cache| {
            if cache.len() >= FORMATTERS_LIMIT {
                cache.clear();
            }
            cache.insert(language, Rc::clone(&formatters));
        });
        formatters
    }

    fn new(locale: &Locale) -> Self {
        let decimal = DecimalFormatter::try_new(locale.into(), Default::default()).ok();
        let percent = decimal.clone().and_then(|decimal| {
            PercentFormatter::try_new_with_decimal_formatter(locale.into(), decimal, Default::default()).ok()
        });
        Self { decimal, percent }
    }

    fn write(&self, style: Style, value: &Decimal) -> String {
        match (style, &self.decimal, &self.percent) {
            (Style::Number, Some(decimal), _) => decimal.format(value).write_to_string().into_owned(),
            (Style::Percent, _, Some(percent)) => percent.format(value).write_to_string().into_owned(),
            (Style::Number, None, _) => value.to_string(),
            (Style::Percent, _, None) => format!("{value}%"),
        }
    }

    /// `symbol` in place of the number `1` with `sign`, keeping the locale's sign and pattern.
    fn write_symbol(&self, style: Style, sign: Sign, symbol: &str) -> String {
        let mut one = Decimal::from(1);
        one.sign = sign;
        let digit = self.write(Style::Number, &Decimal::from(1));
        self.write(style, &one).replacen(&digit, symbol, 1)
    }
}

fn format(locale: &str, number: impl Number, style: Style, fraction: Fraction) -> String {
    let formatters = Formatters::of(super::icu_language(locale));
    match Value::of(number) {
        Value::Finite(mut decimal) => {
            if matches!(style, Style::Percent) {
                decimal.multiply_pow10(2);
            }
            formatters.write(style, &rounded(decimal, fraction))
        }
        Value::NotANumber => formatters.write_symbol(style, Sign::None, "NaN"),
        Value::Infinite(sign) => formatters.write_symbol(style, sign, "∞"),
    }
}

fn rounded(mut decimal: Decimal, fraction: Fraction) -> Decimal {
    let (Fraction::AtMost(digits) | Fraction::Exactly(digits)) = fraction;
    let position = -i16::from(digits);
    decimal.round_with_mode(position, SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfExpand));
    match fraction {
        Fraction::AtMost(_) => decimal.absolute.trim_end(),
        Fraction::Exactly(_) => decimal.absolute.pad_end(position),
    }
    // Scaling a ratio keeps its leading zeros: 0.25 becomes 025.
    decimal.absolute.trim_start();
    if decimal.absolute.is_zero() {
        decimal.sign = Sign::None;
    }
    decimal
}

#[cfg(test)]
mod tests {
    use super::*;

    // CLDR characters: et groups with U+00A0 (no-break space) and signs with U+2212 (minus);
    // fr groups with U+202F (narrow no-break space).
    const NBSP: char = '\u{a0}';
    const MINUS: char = '\u{2212}';

    #[test]
    fn estonian_and_english_numbers() {
        // Estonian needs two digits before the first group (CLDR minimumGroupingDigits = 2).
        assert_eq!(number_in("et", 1234.5), "1234,5");
        assert_eq!(number_in("et", 12345.5), format!("12{NBSP}345,5"));
        assert_eq!(number_in("et", 1_234_567), format!("1{NBSP}234{NBSP}567"));
        assert_eq!(number_in("et", -12345), format!("{MINUS}12{NBSP}345"));
        assert_eq!(number_in("en", 1234.5), "1,234.5");
        assert_eq!(number_in("en", -1234.5), "-1,234.5");
        assert_eq!(number_in("fr", 1234.5), "1\u{202f}234,5");
    }

    #[test]
    fn number_keeps_at_most_three_fraction_digits() {
        assert_eq!(number_in("en", 1.23456), "1.235");
        assert_eq!(number_in("en", 0.0005), "0.001");
        assert_eq!(number_in("en", 2.5), "2.5");
        assert_eq!(number_in("en", 2.0), "2");
        assert_eq!(number_in("en", 0.1_f32), "0.1");
    }

    #[test]
    fn number_with_pads_and_rounds_half_away_from_zero() {
        assert_eq!(number_with_in("en", 1234.5, 2), "1,234.50");
        assert_eq!(number_with_in("et", 1234.5, 2), "1234,50");
        assert_eq!(number_with_in("en", 2.5, 0), "3");
        assert_eq!(number_with_in("en", -2.5, 0), "-3");
        assert_eq!(number_with_in("en", 0.125, 2), "0.13");
        assert_eq!(number_with_in("en", 7, 1), "7.0");
    }

    #[test]
    fn percent_rounds_to_whole_percents() {
        assert_eq!(percent_in("en", 0.256), "26%");
        assert_eq!(percent_in("et", 0.256), "26%");
        assert_eq!(percent_in("en", 0.125), "13%");
        assert_eq!(percent_in("en", 0.07), "7%");
        assert_eq!(percent_in("en", 1), "100%");
        assert_eq!(percent_in("en", 12.345), "1,235%");
        assert_eq!(percent_in("et", -0.256), format!("{MINUS}26%"));
        assert_eq!(percent_in("de", 0.256), format!("26{NBSP}%"));
    }

    #[test]
    fn file_sizes() {
        let cases: [(u64, &str, &str); 12] = [
            (0, "0 B", "0 B"),
            (512, "512 B", "512 B"),
            (1000, "1,000 B", "1000 B"),
            (1023, "1,023 B", "1023 B"),
            (1024, "1.0 KB", "1,0 KB"),
            (1536, "1.5 KB", "1,5 KB"),
            (10 * 1024 - 1, "10 KB", "10 KB"),
            (10 * 1024, "10 KB", "10 KB"),
            (1_258_291, "1.2 MB", "1,2 MB"),
            (1024 * 1024 - 1, "1.0 MB", "1,0 MB"),
            (5 * 1024_u64.pow(3), "5.0 GB", "5,0 GB"),
            (2048 * 1024_u64.pow(4), "2,048 TB", "2048 TB"),
        ];
        for (bytes, en, et) in cases {
            assert_eq!(file_size_in("en", bytes), en.replace(' ', "\u{a0}"), "{bytes} en");
            assert_eq!(file_size_in("et", bytes), et.replace(' ', "\u{a0}"), "{bytes} et");
        }
        assert_eq!(file_size_in("en", u64::MAX), "16,777,216\u{a0}TB");
    }

    #[test]
    fn special_values_never_panic() {
        assert_eq!(number_in("en", f64::NAN), "NaN");
        assert_eq!(number_in("en", f64::INFINITY), "∞");
        assert_eq!(number_in("en", f64::NEG_INFINITY), "-∞");
        assert_eq!(number_in("et", f64::NEG_INFINITY), format!("{MINUS}∞"));
        assert_eq!(number_with_in("et", f64::NAN, 2), "NaN");
        assert_eq!(percent_in("en", f64::INFINITY), "∞%");
        assert_eq!(percent_in("et", f64::NAN), "NaN%");
        assert_eq!(number_in("en", -0.0), "0");
        assert_eq!(number_in("et", -0.0001), "0");
        assert_eq!(number_with_in("en", -0.001, 2), "0.00");
        assert_eq!(percent_in("en", -0.001), "0%");
    }

    #[test]
    fn extreme_values_format_in_full() {
        assert_eq!(number_in("en", i64::MIN), "-9,223,372,036,854,775,808");
        assert_eq!(
            number_in("en", u128::MAX),
            "340,282,366,920,938,463,463,374,607,431,768,211,455"
        );
        let huge = number_in("en", f64::MAX);
        assert!(huge.starts_with("179,769,313,486,231,570,000,"), "{huge}");
        assert_eq!(huge.len(), 309 + 102);
        assert_eq!(number_in("en", 1e-300), "0");
        assert_eq!(number_with_in("en", 1.5, u8::MAX).len(), 2 + 255);
    }

    #[test]
    fn locales_icu_does_not_know_format_with_the_root_locale() {
        // Outside an application there is no configured fallback, so ICU's root locale applies.
        for unknown in ["tlh", "xx", "not a locale!", "", "und"] {
            assert_eq!(number_in(unknown, 12345.5), "12,345.5", "{unknown:?}");
            assert_eq!(percent_in(unknown, 0.5), "50%", "{unknown:?}");
        }
        assert_eq!(number_in("et-EE", 12345.5), format!("12{NBSP}345,5"));
    }

    #[test]
    fn requested_tags_do_not_grow_the_caches() {
        for i in 0..500 {
            assert_eq!(number_in(&format!("en-u-va-x{i:04}"), 12345.5), "12,345.5");
        }
        assert_eq!(FORMATTERS.with_borrow(HashMap::len), 1);

        let letters = || b'A'..=b'Z';
        let regions = letters().flat_map(|a| letters().map(move |b| format!("en-{}{}", a as char, b as char)));
        let scripts = letters().map(|c| format!("en-Lat{}", (c as char).to_ascii_lowercase()));
        for tag in regions.chain(scripts) {
            // Regions have their own data (`en-AT` is "12.345,5"), so only the size is checked.
            assert!(!number_in(&tag, 12345.5).is_empty(), "{tag}");
            assert!(FORMATTERS.with_borrow(HashMap::len) <= FORMATTERS_LIMIT, "{tag}");
            assert!(super::super::known_tags() <= super::super::KNOWN_TAGS_LIMIT, "{tag}");
        }
    }

    #[test]
    fn unicode_extensions_are_ignored() {
        assert_eq!(number_in("en-u-nu-thai", 12), "12");
        assert_eq!(number_in("et-EE-u-nu-latn", 12345.5), format!("12{NBSP}345,5"));
    }
}
