use laravel::model::{create, model};
use laravel::prelude::*;
use laravel::validation::{Rules, Valid, ValidatesRequest};
use laravel_rust_lang::rules::{self, LocaleRule};
use laravel_rust_lang::{TranslatedColumn, Translations};

#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub body: Option<Translations>,
}

#[laravel::input]
pub struct StorePost {
    #[validate(required, rules::known_locales())]
    title: Translations,
}

// Reports each language's error under its own key, such as `title.en`, so a form can mark the
// right input. For one error under `title` instead, drop `per_locale` and put
// `rules::required_default_locale().max_length(255)` in the field's `#[validate(..)]`.
impl ValidatesRequest for StorePost {
    async fn authorize(_request: &Request) -> laravel::Result<bool> {
        Ok(true)
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(rules::per_locale(rules, "title", LocaleRule::new().required_default().max_length(255)))
    }
}

pub async fn store(Valid(input): Valid<StorePost>) -> laravel::Result<Post> {
    create!(Post { title: input.title }).await
}

pub async fn search(term: &str) -> laravel::Result<Vec<Post>> {
    let locale = laravel_rust_lang::locale();
    Post::query().filter(Post::title.locale(&locale).contains(term)).get().await
}
