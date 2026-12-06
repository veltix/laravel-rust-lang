//! The formatting filters for MiniJinja templates.
#![cfg(feature = "fmt")]

mod support;

use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::view::view;
use serde_json::json;

async fn formatting() -> impl IntoResponse {
    view(
        "fixtures::formatting",
        json!({
            "at": "2026-12-06T22:30:00Z",
            "amount": 1234.5,
            "ratio": 0.256,
            "bytes": 1_258_291,
            "day": "2026-12-06",
            "unix": 1_796_596_200,
            "zoned": "2026-12-07T07:30:00+09:00[Asia/Tokyo]",
            "nothing": null,
        }),
    )
}

async fn bad_style() -> impl IntoResponse {
    view(
        "fixtures::formatting-bad-style",
        json!({ "at": "2026-12-06T22:30:00Z" }),
    )
}

fn create() -> Application {
    support::configure()
        .with_env("LANG_TIMEZONE", "Europe/Tallinn")
        .with_views(|views, _| {
            views.namespace("fixtures", "tests/fixtures/views");
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/formatting", formatting);
                route.get("/bad-style", bad_style);
            });
        })
        .create()
}

fn lines(text: &str) -> Vec<String> {
    text.trim()
        .lines()
        .map(|line| line.replace('\u{a0}', " ").replace('\u{202f}', "_"))
        .collect()
}

#[laravel::test(app = create)]
async fn filters_format_in_the_current_locale(app: Application) {
    app.travel_to("2026-12-06T12:00:00Z".parse::<Timestamp>().unwrap());

    let et = app.get("/formatting").header("accept-language", "et").await;
    assert_eq!(
        lines(&et.text()),
        [
            "7. dets 2026|7 detsember 2026|esmaspäev, 7. detsember 2026|00:30|0:30:00|7. dets 2026, 0:30:00|07.12.26, 00:30|10 tunni pärast",
            "1234,5|1234,50|1235|1234,5|26%|1,2 MB|1234,50 €|1235 ¥",
            "6 detsember 2026||7. dets 2026|07:30|||not a date|many",
        ]
    );

    let en = app.get("/formatting").header("accept-language", "en").await;
    assert_eq!(
        lines(&en.text()),
        [
            "Dec 7, 2026|December 7, 2026|Monday, December 7, 2026|12:30_AM|12:30:00_AM|Dec 7, 2026, 12:30:00_AM|12/7/26, 12:30_AM|in 10 hours",
            "1,234.5|1,234.50|1,235|1,234.5|26%|1.2 MB|€1,234.50|¥1,235",
            "December 6, 2026||Dec 7, 2026|7:30_AM|||not a date|many",
        ]
    );
}

#[laravel::test(app = create)]
async fn an_unknown_style_is_a_template_error(app: Application) {
    app.get("/bad-style").await.assert_server_error();
}
