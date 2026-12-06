use laravel::time::{Timestamp, ZonedDateTime, civil};
use laravel_rust_lang::fmt::{self, Style};

// The `_in` variants take the locale first; without it, the current locale is used.
fn formats_in_a_locale() {
    let posted: ZonedDateTime = "2026-12-06T14:05:09[Europe/Tallinn]".parse().unwrap();

    assert_eq!(fmt::date_in("en", &posted, Style::Long), "December 6, 2026");
    assert_eq!(fmt::date_in("et", &posted, Style::Medium), "6. dets 2026");
    assert_eq!(fmt::time_in("et", &posted, Style::Short), "14:05");
    assert_eq!(fmt::datetime_in("et", &posted, Style::Short), "06.12.26, 14:05");
    assert_eq!(fmt::date_in("en", civil::date(2026, 12, 6), Style::Short), "12/6/26");

    assert_eq!(fmt::number_in("en", 1234.5), "1,234.5");
    assert_eq!(fmt::number_in("et", 1234.5), "1234,5");
    assert_eq!(fmt::number_with_in("en", 1.23456, 2), "1.23");
    assert_eq!(fmt::percent_in("en", 0.256), "26%");
    assert_eq!(fmt::file_size_in("en", 1_258_291), "1.2\u{a0}MB");
    assert_eq!(fmt::currency_in("en", 1234.5, "EUR"), "€1,234.50");
    assert_eq!(fmt::currency_in("et", 1234.5, "EUR"), "1234,50\u{a0}€");
    assert_eq!(fmt::currency_in("en", 1234.5, "jpy"), "¥1,235");
}

// In a handler, the locale is the request's and `LANG_TIMEZONE` places timestamps.
fn formats_in_the_current_locale(created_at: Timestamp, total: f64) -> (String, String, String) {
    (
        fmt::datetime(created_at, Style::Medium),
        fmt::for_humans(created_at),
        fmt::currency(total, "EUR"),
    )
}
