#![cfg(feature = "fmt")]

mod support;

use laravel::testing::prelude::*;
use laravel::time::{Span, Timestamp, ToSpan, ZonedDateTime, civil};
use laravel_rust_lang::fmt::{Style, date, date_in, datetime, datetime_in, for_humans, for_humans_in, time, time_in};
use laravel_rust_lang::set_locale;

// CLDR spaces: en puts U+202F (narrow no-break space) before AM/PM.
const NNBSP: char = '\u{202f}';

fn sunday_afternoon() -> ZonedDateTime {
    "2026-12-06T14:05:09[Europe/Tallinn]".parse().unwrap()
}

#[test]
fn dates_in_every_style() {
    let value = sunday_afternoon();
    let cases = [
        (Style::Short, "06.12.26", "12/6/26"),
        (Style::Medium, "6. dets 2026", "Dec 6, 2026"),
        // CLDR's et long date pattern is "d. MMMM y", but ICU4X 2.4 builds the long year-month-day
        // field set from skeleton data, which has no dot after the day (V8 writes "6. detsember").
        (Style::Long, "6 detsember 2026", "December 6, 2026"),
        (Style::Full, "pühapäev, 6. detsember 2026", "Sunday, December 6, 2026"),
    ];
    for (style, et, en) in cases {
        assert_eq!(date_in("et", &value, style), et, "{style:?} et");
        assert_eq!(date_in("en", &value, style), en, "{style:?} en");
    }
}

#[test]
fn times_in_every_style() {
    let value = sunday_afternoon();
    let cases = [
        (Style::Short, "14:05", format!("2:05{NNBSP}PM")),
        (Style::Medium, "14:05:09", format!("2:05:09{NNBSP}PM")),
        (Style::Long, "14:05:09", format!("2:05:09{NNBSP}PM")),
        (Style::Full, "14:05:09", format!("2:05:09{NNBSP}PM")),
    ];
    for (style, et, en) in cases {
        assert_eq!(time_in("et", &value, style), et, "{style:?} et");
        assert_eq!(time_in("en", &value, style), en, "{style:?} en");
    }
}

#[test]
fn datetimes_in_every_style() {
    let value = sunday_afternoon();
    let cases = [
        (Style::Short, "06.12.26, 14:05", format!("12/6/26, 2:05{NNBSP}PM")),
        (
            Style::Medium,
            "6. dets 2026, 14:05:09",
            format!("Dec 6, 2026, 2:05:09{NNBSP}PM"),
        ),
        (
            Style::Long,
            "6 detsember 2026, kell 14:05:09",
            format!("December 6, 2026 at 2:05:09{NNBSP}PM"),
        ),
        (
            Style::Full,
            "pühapäev, 6. detsember 2026, kell 14:05:09",
            format!("Sunday, December 6, 2026 at 2:05:09{NNBSP}PM"),
        ),
    ];
    for (style, et, en) in cases {
        assert_eq!(datetime_in("et", &value, style), et, "{style:?} et");
        assert_eq!(datetime_in("en", &value, style), en, "{style:?} en");
    }
}

#[test]
fn zoned_values_keep_their_own_zone() {
    let tokyo: ZonedDateTime = "2026-12-07T07:30:00[Asia/Tokyo]".parse().unwrap();
    assert_eq!(
        datetime_in("en", &tokyo, Style::Short),
        format!("12/7/26, 7:30{NNBSP}AM")
    );
}

#[test]
fn civil_values_format_as_written() {
    let day = civil::date(2026, 12, 6);
    assert_eq!(date_in("et", day, Style::Long), "6 detsember 2026");
    // A date has no time of day: `time` is empty and `datetime` shows the date alone.
    assert_eq!(time_in("et", day, Style::Short), "");
    assert_eq!(datetime_in("et", day, Style::Long), "6 detsember 2026");

    let moment = civil::date(2026, 12, 6).at(9, 30, 0, 0);
    assert_eq!(
        datetime_in("en", moment, Style::Short),
        format!("12/6/26, 9:30{NNBSP}AM")
    );
}

#[test]
fn timestamps_outside_an_application_show_in_utc() {
    let late: Timestamp = "2026-12-06T22:30:00Z".parse().unwrap();
    assert_eq!(date_in("et", late, Style::Long), "6 detsember 2026");
    assert_eq!(time_in("et", late, Style::Short), "22:30");
}

#[test]
fn extreme_years_never_panic() {
    for value in [Timestamp::MIN, Timestamp::MAX] {
        for style in [Style::Short, Style::Medium, Style::Long, Style::Full] {
            assert!(!datetime_in("en", value, style).is_empty(), "{value} {style:?}");
        }
    }
    assert!(!date_in("et", civil::Date::MIN, Style::Full).is_empty());
}

fn in_tallinn() -> Application {
    support::configure()
        .with_env("LANG_TIMEZONE", "Europe/Tallinn")
        .create()
}

#[laravel::test(app = in_tallinn)]
async fn timestamps_show_in_the_configured_time_zone(_app: Application) {
    let late: Timestamp = "2026-12-06T22:30:00Z".parse().unwrap();
    assert_eq!(date(late, Style::Long), "7 detsember 2026");
    assert_eq!(date(late, Style::Medium), "7. dets 2026");
    assert_eq!(time(late, Style::Short), "00:30");
    // et's skeleton data writes hours, minutes and seconds as "H:mm:ss" but hours and minutes as
    // "HH:mm"; CLDR's medium time format, which V8's `timeStyle` uses, is "HH:mm:ss".
    assert_eq!(time(late, Style::Medium), "0:30:00");
    assert_eq!(datetime(late, Style::Medium), "7. dets 2026, 0:30:00");

    // Summer time: Tallinn is three hours ahead of UTC.
    let summer: Timestamp = "2026-07-01T21:30:00Z".parse().unwrap();
    assert_eq!(date(summer, Style::Long), "2 juuli 2026");
    assert_eq!(time(summer, Style::Medium), "0:30:00");

    set_locale("en").unwrap();
    assert_eq!(date(late, Style::Full), "Monday, December 7, 2026");
    assert_eq!(
        datetime(summer, Style::Medium),
        format!("Jul 2, 2026, 12:30:00{NNBSP}AM")
    );

    // A zoned value is not converted.
    let tokyo: ZonedDateTime = "2026-12-07T07:30:00[Asia/Tokyo]".parse().unwrap();
    assert_eq!(time(&tokyo, Style::Short), format!("7:30{NNBSP}AM"));
}

fn now_at_noon(app: &Application) -> Timestamp {
    let noon: Timestamp = "2026-12-06T12:00:00Z".parse().unwrap();
    app.travel_to(noon);
    noon
}

#[laravel::test(app = support::create)]
async fn for_humans_picks_the_unit_at_each_boundary(app: Application) {
    let start = now_at_noon(&app);
    let cases: [(Span, &str, &str); 12] = [
        (3.seconds(), "3 sekundi eest", "3 seconds ago"),
        (59.seconds(), "59 sekundi eest", "59 seconds ago"),
        (60.seconds(), "1 minuti eest", "1 minute ago"),
        (59.minutes(), "59 minuti eest", "59 minutes ago"),
        (60.minutes(), "1 tunni eest", "1 hour ago"),
        (23.hours(), "23 tunni eest", "23 hours ago"),
        (24.hours(), "1 päeva eest", "1 day ago"),
        (29.days(), "29 päeva eest", "29 days ago"),
        (30.days(), "1 kuu eest", "1 month ago"),
        (330.days(), "11 kuu eest", "11 months ago"),
        (360.days(), "1 aasta eest", "1 year ago"),
        (730.days(), "2 aasta eest", "2 years ago"),
    ];
    for (elapsed, et, en) in cases {
        app.travel_to(start);
        app.travel(elapsed);
        assert_eq!(for_humans(start), et, "{elapsed}");
        assert_eq!(for_humans_in("en", start), en, "{elapsed}");
    }
}

#[laravel::test(app = support::create)]
async fn for_humans_counts_down_to_future_values(app: Application) {
    let now = now_at_noon(&app);
    let cases = [
        (59.seconds(), "59 sekundi pärast", "in 59 seconds"),
        (60.seconds(), "1 minuti pärast", "in 1 minute"),
        (23.hours(), "23 tunni pärast", "in 23 hours"),
        (24.hours(), "1 päeva pärast", "in 1 day"),
        (48.hours(), "2 päeva pärast", "in 2 days"),
        ((30 * 24).hours(), "1 kuu pärast", "in 1 month"),
        ((400 * 24).hours(), "1 aasta pärast", "in 1 year"),
    ];
    for (ahead, et, en) in cases {
        let later = now.checked_add(ahead).unwrap();
        assert_eq!(for_humans(later), et, "{ahead}");
        assert_eq!(for_humans_in("en", later), en, "{ahead}");
    }
    assert_eq!(for_humans_in("en", now), "0 seconds ago");
}

#[laravel::test(app = in_tallinn)]
async fn for_humans_reads_civil_values_in_the_configured_time_zone(app: Application) {
    app.travel_to("2026-12-06T22:30:00Z".parse::<Timestamp>().unwrap());
    // A date is its midnight in Tallinn, two hours before UTC's.
    assert_eq!(for_humans_in("en", civil::date(2026, 12, 6)), "1 day ago");
    assert_eq!(for_humans_in("en", civil::date(2026, 12, 8)), "in 23 hours");
    let zoned = sunday_afternoon();
    assert_eq!(for_humans_in("en", &zoned), "10 hours ago");
}

#[laravel::test(app = in_tallinn)]
async fn the_clocks_utc_value_shows_in_the_configured_time_zone(app: Application) {
    app.travel_to("2026-12-06T22:30:00Z".parse::<Timestamp>().unwrap());
    // `laravel::now()` is a UTC `ZonedDateTime`, which shows like a `Timestamp`.
    assert_eq!(date_in("en", laravel::now(), Style::Long), "December 7, 2026");
    assert_eq!(time_in("en", laravel::now(), Style::Short), format!("12:30{NNBSP}AM"));
    let utc: ZonedDateTime = "2026-12-06T22:30:00[UTC]".parse().unwrap();
    assert_eq!(date_in("en", &utc, Style::Long), "December 7, 2026");
    // Any other zone keeps its own.
    let tokyo: ZonedDateTime = "2026-12-06T22:30:00[Asia/Tokyo]".parse().unwrap();
    assert_eq!(date_in("en", &tokyo, Style::Long), "December 6, 2026");
    assert_eq!(time_in("en", &tokyo, Style::Short), format!("10:30{NNBSP}PM"));
}
