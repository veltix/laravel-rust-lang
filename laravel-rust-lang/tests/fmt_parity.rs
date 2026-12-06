//! The JS package (`js/`) runs the same fixture through its formatters.
#![cfg(feature = "fmt")]

mod support;

use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ZonedDateTime, civil};
use laravel_rust_lang::fmt::{
    Instant, Style, currency_in, date_in, datetime_in, file_size_in, for_humans_in, number_in, number_with_in,
    percent_in, time_in,
};
use serde_json::Value;

const FIXTURE: &str = include_str!("../tests-shared/formatting-intl.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn create() -> Application {
    support::configure()
        .with_env("LANG_TIMEZONE", fixture()["timezone"].as_str().unwrap())
        .create()
}

#[laravel::test(app = create)]
async fn matches_the_shared_intl_fixture(app: Application) {
    let fixture = fixture();
    app.travel_to(fixture["now"].as_str().unwrap().parse::<Timestamp>().unwrap());
    let cases = fixture["cases"].as_array().unwrap();
    assert!(cases.len() > 100);

    let mut mismatches = Vec::new();
    for case in cases {
        let args = case["args"].as_array().unwrap();
        for locale in ["et", "en"] {
            let actual = run(locale, case["fn"].as_str().unwrap(), args);
            if actual != case["expected"][locale].as_str().unwrap() {
                mismatches.push(format!("{locale} {case}: got {actual:?}"));
            }
        }
    }
    assert!(mismatches.is_empty(), "{}", mismatches.join("\n"));
}

fn run(locale: &str, function: &str, args: &[Value]) -> String {
    match function {
        "number" => match args.get(1) {
            Some(digits) => with_number(&args[0], |n| number_with_in(locale, n, digits.as_u64().unwrap() as u8)),
            None => with_number(&args[0], |n| number_in(locale, n)),
        },
        "percent" => with_number(&args[0], |n| percent_in(locale, n)),
        "file_size" => file_size_in(locale, args[0].as_u64().unwrap()),
        "currency" => with_number(&args[0], |n| currency_in(locale, n, args[1].as_str().unwrap())),
        "date" | "time" | "datetime" | "relative" => {
            let style = args.get(1).map_or(Style::Medium, |name| style(name.as_str().unwrap()));
            match moment(&args[0]) {
                Moment::Zoned(value) => format_moment(locale, function, &value, style),
                Moment::Timestamp(value) => format_moment(locale, function, value, style),
                Moment::DateTime(value) => format_moment(locale, function, value, style),
                Moment::Date(value) => format_moment(locale, function, value, style),
            }
        }
        other => panic!("unknown function {other}"),
    }
}

fn with_number(value: &Value, format: impl Fn(f64) -> String) -> String {
    let number = match value {
        Value::String(special) => match special.as_str() {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            other => panic!("unknown number {other}"),
        },
        Value::Number(number) if number.is_i64() => return format_integer(number.as_i64().unwrap(), format),
        Value::Number(number) => number.as_f64().unwrap(),
        other => panic!("not a number: {other}"),
    };
    format(number)
}

/// Integers in the fixture are small enough to be exact as `f64`.
fn format_integer(integer: i64, format: impl Fn(f64) -> String) -> String {
    #[allow(clippy::cast_precision_loss)]
    format(integer as f64)
}

fn style(name: &str) -> Style {
    match name {
        "short" => Style::Short,
        "medium" => Style::Medium,
        "long" => Style::Long,
        "full" => Style::Full,
        other => panic!("unknown style {other}"),
    }
}

/// The values the fixture writes as text, as Jiff serializes them.
enum Moment {
    Zoned(ZonedDateTime),
    Timestamp(Timestamp),
    DateTime(civil::DateTime),
    Date(civil::Date),
}

fn moment(value: &Value) -> Moment {
    let text = value.as_str().unwrap();
    if text.contains('[') {
        Moment::Zoned(text.parse().unwrap())
    } else if let Ok(timestamp) = text.parse() {
        Moment::Timestamp(timestamp)
    } else if text.contains('T') {
        Moment::DateTime(text.parse().unwrap())
    } else {
        Moment::Date(text.parse().unwrap())
    }
}

fn format_moment(locale: &str, function: &str, value: impl Instant + Copy, style: Style) -> String {
    match function {
        "date" => date_in(locale, value, style),
        "time" => time_in(locale, value, style),
        "datetime" => datetime_in(locale, value, style),
        _ => for_humans_in(locale, value),
    }
}
