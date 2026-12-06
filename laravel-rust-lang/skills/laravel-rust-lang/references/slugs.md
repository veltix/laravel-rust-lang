# Slugs

Per-language URL slugs for a model with a `Translations` title: `/blogi/talv-tallinnas` and `/en/blog/winter-in-tallinn` find the same record. Needs the crate's `database` feature. The README's "Slugs" section has the full details.

Add a `Translations` slug column (`jsonb`, default `{}`) next to the source column in a migration, then:

```rust
use laravel::model::model;
use laravel_rust_lang::slug::Localized;
use laravel_rust_lang::{Translations, sluggable};

#[sluggable(from = title, fallback = "post", reserved = ["create", "uus"])]
#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

// GET /blog/{post:slug}, registered inside `route.localized(..)`.
pub async fn show(post: Localized<Post>) -> String {
    post.title.get().to_owned()
}
```

Put `#[sluggable(..)]` above `#[model]`. Options: `from = <column>` (required), `to = <column>` (default `slug`), `on_update = keep | regenerate` (default `keep`), `param = "<route param>"`, `fallback = "<text>"` (slug for a title with no letters or digits) and `reserved = ["create"]` (words generated slugs skip).

## Rules

- `laravel_rust_lang::slug::slugify` transliterates (`Õun` to `oun`) then applies `Str::slug`; lossy (`C++` to `c`, `50%` to `50`, emoji to words, `Ä` always `a`, CJK romanized).
- Generated per language, unique per language (`tere`, `tere-2`); explicit slugs are kept as given, not slugified or checked. A missing language gets no slug and never the fallback.
- `keep` (default) never changes a slug when the title changes; `regenerate` regenerates languages whose source text changed. No slug history.
- `Localized<Post>` as the handler argument of a `/blog/{post:slug}` route in `route.localized(..)`: `404` for unknown slugs, `301` (query kept, `GET`/`HEAD` only) from another language's slug to the URL language's slug.
- `route!(show, &post)`, `redirect!` and template `route()` use the target language's slug and fail with an error naming the language when the record has none; build links from a language the record has a slug in.
- Switcher and `hreflang` use each language's own slug; a language without one switches through `/locale/{l}` and gets no `hreflang` (no `x-default` when the default has none). A `{post:id}` route without `Localized` calls `laravel_rust_lang::publish_alternates(&request)` for `hreflang`.
- A model with its own `#[model(hooks)]` implements `Sluggable` by hand and calls `generate_on_create` / `generate_on_update` from its hooks.
- Add a unique expression index per language (`CREATE UNIQUE INDEX posts_slug_et_unique ON posts ((slug->>'et'))` on PostgreSQL; the README has MySQL and SQLite) to close the race between two concurrent creates.
