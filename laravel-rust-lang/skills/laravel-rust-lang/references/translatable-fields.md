# Translatable fields

Store one text per language in a single column with `laravel_rust_lang::Translations`. Needs the crate's `database` feature (through `database-sqlite`, `database-postgres` or `database-mysql`, or the driver on `laravel-rust`) to be a model column or validated input; without it the type only serializes and displays. The README's "Translatable fields" section has the full details.

## Rust

```rust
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
```

Rules for the whole field (`required_default_locale()`, `required_locales()`, `known_locales()`, `max_length(n)`) report one error under the field. `per_locale(rules, "title", LocaleRule::new()...)` in `ValidatesRequest::rules` reports `title.en`, `title.et` instead; use it in place of the field's `required_default_locale()` / `max_length(..)` (keep `required` and `known_locales()`), never together, or every error is reported twice. Messages live in `lang/{locale}/translations.json` (add `languages.{code}` names for your locales; `lang:publish` copies it). Locale keys in `.locale("et")` may only use `A-Za-z0-9_-`.

`update!` replaces the whole JSON value. Merge the changes into the stored `Translations` so a one-language edit keeps the others:

```rust
use std::collections::BTreeMap;

use laravel::model::update;
use laravel::validation::Valid;
use laravel_rust_lang::{Translations, rules};

#[laravel::input]
#[validate(anyone)]
pub struct PostChanges {
    #[validate(required, rules::required_default_locale().max_length(255), rules::known_locales())]
    title: BTreeMap<String, Option<String>>,
}

pub async fn update(mut post: Post, Valid(changes): Valid<PostChanges>) -> laravel::Result<()> {
    let title = merged(post.title.clone(), changes.title);
    update!(post { title }).await?;
    Ok(())
}

// A blank input arrives as `None` and clears that language; a language left out keeps its text.
// The rules above reject a blank or missing default language, so an edit can't clear it.
fn merged(mut translations: Translations, changes: BTreeMap<String, Option<String>>) -> Translations {
    for (locale, text) in changes {
        match text {
            Some(text) => {
                translations.set(locale, text);
            }
            None => translations.remove(&locale),
        }
    }
    translations
}
```

## Display

- MiniJinja: `{{ post.title|translated }}`
- Rust: `post.title.get()`
- React: `useLang().translated(value)`; Vue and Svelte adapters return the same `translated` on their translator.

Fallback: current locale, `LANG_FALLBACK_LOCALE`, first non-empty text in `LANG_LOCALES` order, then any non-empty text, then `""`. Empty strings count as missing.

```tsx
import { useLang } from 'laravel-rust-lang/react';
import type { Translated } from 'laravel-rust-lang';

export default function PostTitle({ post }: { post: { title: Translated } }) {
    const { translated } = useLang();

    return <h1>{translated(post.title)}</h1>;
}
```
