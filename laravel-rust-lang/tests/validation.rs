use laravel::foundation::ApplicationBuilder;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::civil::Date;
use laravel_rust_lang::{LangServiceProvider, lang_files};
use serde_json::{Value, json};

#[laravel::input]
struct Room {
    #[validate(required)]
    name: String,
}

#[laravel::input]
#[validate(anyone)]
struct Booking {
    #[validate(required, email)]
    email: String,
    #[validate(required, max_length(10))]
    nickname: String,
    #[validate(between(1, 5))]
    guests: u32,
    #[validate(required)]
    starts_on: Date,
    #[validate(required, after(starts_on), label = "departure date")]
    ends_on: Date,
    #[validate(each(required))]
    items: Vec<String>,
    #[validate(email.message("validation.custom.email_taken"))]
    backup_email: Option<String>,
    #[validate(email.message("validation.custom.missing_key"))]
    work_email: Option<String>,
    #[validate(required.message("Some custom text"))]
    note: String,
    rooms: Option<Vec<Room>>,
}

#[laravel::input]
#[validate(anyone, form = "signup")]
struct Signup {
    #[validate(required, email)]
    email: String,
}

#[laravel::input]
struct Account {
    #[validate(required)]
    secret: Password,
}

#[laravel::input]
#[validate(anyone)]
struct Vault {
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    pin: Password,
    account: Account,
}

async fn open_vault(Valid(_vault): Valid<Vault>) -> &'static str {
    "opened"
}

async fn sign_up_taken(Valid(_signup): Valid<Signup>) -> laravel::Result<&'static str> {
    laravel::validation::invalid!(email => "The email field is required.");
}

async fn store(Valid(_booking): Valid<Booking>) -> &'static str {
    "booked"
}

async fn sign_up(Valid(_signup): Valid<Signup>) -> &'static str {
    "signed up"
}

fn routes(builder: ApplicationBuilder) -> ApplicationBuilder {
    builder.with_routing(|routing, _| {
        routing.web(|route| {
            route.post("/bookings", store);
            route.post("/signup", sign_up);
            route.post("/vault", open_vault);
            route.post("/signup/taken", sign_up_taken);
        });
        routing.api(|route| {
            route.post("/bookings", store);
        });
    })
}

fn create() -> Application {
    routes(
        Application::configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .with_envs([
                ("LANG_DEFAULT_LOCALE", "et"),
                ("LANG_LOCALES", "et,en"),
                ("LANG_FALLBACK_LOCALE", "en"),
            ])
            .with_providers(|providers| {
                providers.add(LangServiceProvider::new(lang_files!("tests/fixtures/validation-lang")));
            }),
    )
    .create()
}

fn create_without_lang() -> Application {
    routes(Application::configure().for_testing(env!("CARGO_MANIFEST_DIR"))).create()
}

/// Fails every rule once: 9 fields, `items.1` and `email`'s `email` rule.
fn invalid() -> Value {
    json!({
        "email": "not-an-email",
        "nickname": "much-too-long-nickname",
        "guests": 9,
        "starts_on": "2026-12-10",
        "ends_on": "2026-12-01",
        "items": ["lamp", ""],
        "backup_email": "nope",
        "work_email": "nope",
        "note": "",
    })
}

fn errors(response: &TestResponse, form: &str) -> Value {
    response
        .session("errors")
        .and_then(|forms| forms.get(form))
        .cloned()
        .unwrap_or(Value::Null)
}

fn estonian_errors() -> Value {
    json!({
        "email": ["Väli e-posti aadress peab olema kehtiv e-posti aadress."],
        "nickname": ["Väli nickname ei tohi olla pikem kui 10 tähemärki."],
        "guests": ["Väli guests peab olema vahemikus 1 kuni 5."],
        "ends_on": ["Väli lõppkuupäev peab olema kuupäev, mis on hilisem kui alguskuupäev."],
        "items.1": ["Väli toode nr 2 on kohustuslik."],
        "backup_email": ["Välja backup email aadress on juba kasutusel."],
        "work_email": ["validation.custom.missing_key"],
        "note": ["Some custom text"],
    })
}

#[laravel::test(app = create)]
async fn json_errors_in_estonian(app: Application) {
    let response = app
        .post("/bookings")
        .header("accept", "application/json")
        .header("accept-language", "et")
        .json(invalid())
        .await;

    response.assert_unprocessable();
    assert_eq!(response.json()["errors"], estonian_errors());
}

#[laravel::test(app = create)]
async fn json_summary_is_plural_correct(app: Application) {
    let request = |body: Value| {
        app.post("/bookings")
            .header("accept", "application/json")
            .header("accept-language", "et")
            .json(body)
    };

    let many = request(invalid()).await;
    many.assert_json_path(
        "message",
        "Väli e-posti aadress peab olema kehtiv e-posti aadress. (ja veel 7 viga)",
    );

    let two = json!({
        "email": "not-an-email",
        "nickname": "",
        "guests": 2,
        "starts_on": "2026-12-01",
        "ends_on": "2026-12-20",
        "items": [],
        "note": "note",
    });
    request(two).await.assert_json_path(
        "message",
        "Väli e-posti aadress peab olema kehtiv e-posti aadress. (ja veel üks viga)",
    );
}

#[laravel::test(app = create)]
async fn inertia_errors_in_estonian_keep_old_input(app: Application) {
    let response = app
        .post("/bookings")
        .from("/bookings/create")
        .header("x-inertia", "true")
        .header("accept-language", "et")
        .json(invalid())
        .header("accept", "text/html, application/xhtml+xml")
        .await;

    response
        .assert_redirect_back()
        .assert_session_has_input("nickname", "much-too-long-nickname")
        .assert_session_has_input("email", "not-an-email");
    assert_eq!(errors(&response, "default"), estonian_errors());
}

#[laravel::test(app = create)]
async fn english_output_is_untouched(app: Application) {
    let plain = create_without_lang();

    let json = |app: &Application| {
        app.post("/bookings")
            .header("accept", "application/json")
            .header("accept-language", "en")
            .json(invalid())
    };
    let translated = json(&app).await;
    let framework = json(&plain).await;
    translated.assert_unprocessable();
    assert_eq!(translated.text(), framework.text());
    assert!(
        translated
            .text()
            .contains("The email field must be a valid email address.")
    );

    let web = |app: &Application| {
        app.post("/bookings")
            .from("/bookings/create")
            .header("accept-language", "en")
            .form(json!({ "email": "not-an-email", "nickname": "much-too-long-nickname" }))
    };
    let translated = web(&app).await;
    let framework = web(&plain).await;
    translated.assert_redirect_back();
    assert_eq!(errors(&translated, "default"), errors(&framework, "default"));
    assert_eq!(translated.session("_old_input"), framework.session("_old_input"));

    let inertia = |app: &Application| {
        app.post("/bookings")
            .from("/bookings/create")
            .header("x-inertia", "true")
            .header("accept-language", "en")
            .json(invalid())
            .header("accept", "text/html, application/xhtml+xml")
    };
    let translated = inertia(&app).await;
    let framework = inertia(&plain).await;
    translated.assert_redirect_back();
    assert_eq!(errors(&translated, "default"), errors(&framework, "default"));
    assert_eq!(translated.session("_old_input"), framework.session("_old_input"));
}

#[laravel::test(app = create)]
async fn missing_attribute_keeps_label(app: Application) {
    app.post("/bookings")
        .header("accept", "application/json")
        .header("accept-language", "et")
        .json(invalid())
        .await
        .assert_json_path(
            "errors.nickname.0",
            "Väli nickname ei tohi olla pikem kui 10 tähemärki.",
        );
}

#[laravel::test(app = create)]
async fn wildcard_attribute_for_list_items(app: Application) {
    let mut body = invalid();
    body["items"] = json!(["", "lamp", ""]);
    body["rooms"] = json!([{ "name": "A" }, { "name": "B" }, { "name": "C" }, { "name": "" }]);
    let response = app
        .post("/bookings")
        .header("accept", "application/json")
        .header("accept-language", "et")
        .json(body)
        .await;

    let errors = &response.json()["errors"];
    assert_eq!(errors["rooms.3.name"], json!(["Väli toa nimi nr 4 on kohustuslik."]));
    assert_eq!(errors["items.0"], json!(["Väli toode nr 1 on kohustuslik."]));
    assert_eq!(errors["items.2"], json!(["Väli toode nr 3 on kohustuslik."]));
}

#[laravel::test(app = create)]
async fn other_field_label_is_translated(app: Application) {
    let response = app
        .post("/bookings")
        .header("accept", "application/json")
        .header("accept-language", "et")
        .json(invalid())
        .await;

    assert_eq!(
        response.json()["errors"]["ends_on"],
        json!(["Väli lõppkuupäev peab olema kuupäev, mis on hilisem kui alguskuupäev."])
    );
}

#[laravel::test(app = create)]
async fn custom_key_message_is_translated(app: Application) {
    let response = app
        .post("/bookings")
        .header("accept", "application/json")
        .header("accept-language", "et")
        .json(invalid())
        .await;

    let errors = &response.json()["errors"];
    assert_eq!(
        errors["backup_email"],
        json!(["Välja backup email aadress on juba kasutusel."])
    );
    assert_eq!(errors["work_email"], json!(["validation.custom.missing_key"]));
}

#[laravel::test(app = create)]
async fn custom_text_message_is_unchanged(app: Application) {
    app.post("/bookings")
        .header("accept", "application/json")
        .header("accept-language", "et")
        .json(invalid())
        .await
        .assert_json_path("errors.note", json!(["Some custom text"]));
}

#[laravel::test(app = create)]
async fn named_form_errors_survive(app: Application) {
    let response = app
        .post("/signup")
        .from("/signup")
        .header("accept-language", "et")
        .form(json!({ "email": "" }))
        .await;

    response.assert_redirect_back().assert_invalid_in("signup", &["email"]);
    assert_eq!(
        errors(&response, "signup"),
        json!({ "email": ["Väli e-posti aadress on kohustuslik."] })
    );
    assert_eq!(errors(&response, "default"), Value::Null);
}

#[laravel::test(app = create)]
async fn handler_errors_go_to_the_validated_form(app: Application) {
    let response = app
        .post("/signup/taken")
        .from("/signup")
        .header("accept-language", "et")
        .form(json!({ "email": "taken@example.com" }))
        .await;

    response.assert_redirect_back();
    assert_eq!(
        errors(&response, "signup"),
        json!({ "email": ["Väli e-posti aadress on kohustuslik."] })
    );
    assert_eq!(errors(&response, "default"), Value::Null);
    response.assert_session_has_input("email", "taken@example.com");
}

#[laravel::test(app = create)]
async fn api_locale_from_accept_language(app: Application) {
    let request = |language: Option<&str>| {
        let request = app.post("/api/bookings");
        let request = match language {
            Some(language) => request.header("accept-language", language),
            None => request,
        };
        request.json(json!({ "email": "", "nickname": "ok", "guests": 2, "starts_on": "2026-12-01", "ends_on": "2026-12-02", "items": [], "note": "x" }))
    };

    request(Some("et"))
        .await
        .assert_unprocessable()
        .assert_exact_json(json!({
            "message": "Väli e-posti aadress on kohustuslik.",
            "errors": { "email": ["Väli e-posti aadress on kohustuslik."] },
        }));
    request(Some("en-US,en;q=0.9")).await.assert_exact_json(json!({
        "message": "The email field is required.",
        "errors": { "email": ["The email field is required."] },
    }));
    request(None)
        .await
        .assert_json_path("message", "Väli e-posti aadress on kohustuslik.");
}

#[laravel::test(app = create)]
async fn password_fields_are_never_flashed_as_old_input(app: Application) {
    let plain = create_without_lang();
    let body = json!({ "email": "bad", "pin": "123456secret", "account": { "secret": "hunter2secret" } });

    let form = |app: &Application| {
        app.post("/vault")
            .from("/vault")
            .header("accept-language", "et")
            .form(json!({ "email": "bad", "pin": "123456secret" }))
    };
    let inertia = |app: &Application| {
        app.post("/vault")
            .from("/vault")
            .header("x-inertia", "true")
            .header("accept-language", "et")
            .json(body.clone())
            .header("accept", "text/html, application/xhtml+xml")
    };

    for (translated, framework) in [
        (form(&app).await, form(&plain).await),
        (inertia(&app).await, inertia(&plain).await),
    ] {
        translated.assert_redirect_back();
        let old_input = translated.session("_old_input").cloned().unwrap_or(Value::Null);
        assert_eq!(old_input["email"], "bad");
        assert!(
            !old_input.to_string().contains("secret"),
            "flashed passwords: {old_input}"
        );
        assert_eq!(translated.session("_old_input"), framework.session("_old_input"));
        assert_eq!(
            errors(&translated, "default")["email"],
            json!(["Väli e-posti aadress peab olema kehtiv e-posti aadress."])
        );
    }
}
