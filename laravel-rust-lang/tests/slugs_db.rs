#![cfg(feature = "database")]

mod support;

use laravel::foundation::ApplicationBuilder;
use laravel::model::{Changes, Column, Draft, Hooks, create, model, update};
use laravel::testing::prelude::*;
use laravel_rust_lang::slug::{OnUpdate, Sluggable, generate_on_create, generate_on_update};
use laravel_rust_lang::{Translations, sluggable};

laravel::db::migrations!(fn migrations = "tests/fixtures/slug-migrations");

#[sluggable(from = title)]
#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

#[sluggable(from = title, on_update = regenerate, param = "entry")]
#[model(table = "posts")]
pub struct Entry {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

#[sluggable(from = title, fallback = "Post", reserved = ["create", "Uus"])]
#[model(table = "posts")]
pub struct Page {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

#[sluggable(from = title, on_update = regenerate, fallback = "post", reserved = ["create"])]
#[model(table = "posts")]
pub struct Draft2 {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

#[model(hooks)]
pub struct Article {
    pub id: i64,
    pub name: Translations,
    pub slug: Translations,
    pub touched: bool,
}

impl Sluggable for Article {
    fn source() -> Column<Self, Translations> {
        Article::name
    }

    fn slug() -> Column<Self, Translations> {
        Article::slug
    }

    fn slugs(&self) -> &Translations {
        &self.slug
    }

    fn slugs_mut(&mut self) -> &mut Translations {
        &mut self.slug
    }
}

impl Hooks for Article {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        draft.set(Article::touched, true);
        generate_on_create(draft).await
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        generate_on_update(self, changes).await
    }
}

fn create() -> Application {
    configure().create()
}

fn configure() -> ApplicationBuilder {
    support::configure()
        .with_env("DATABASE_URL", "sqlite::memory:")
        .with_migrations(migrations())
        .refresh_database()
}

fn texts<const N: usize>(pairs: [(&str, &str); N]) -> Translations {
    Translations::from(pairs)
}

#[laravel::test(app = create)]
async fn creates_slug_per_locale(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: texts([("et", "Talv Tallinnas"), ("en", "Winter in Tallinn")])
    })
    .await?;

    assert_eq!(
        post.slug,
        texts([("et", "talv-tallinnas"), ("en", "winter-in-tallinn")])
    );
    let stored = Post::find(post.id).await?.expect("post exists");
    assert_eq!(stored.slug, post.slug);
    Ok(())
}

#[laravel::test(app = create)]
async fn empty_source_gets_no_slug(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: texts([("et", "Tere"), ("en", ""), ("fi", "!!!")])
    })
    .await?;

    assert_eq!(post.slug, texts([("et", "tere")]));
    Ok(())
}

#[laravel::test(app = create)]
async fn duplicate_gets_suffix(_app: Application) -> laravel::Result<()> {
    let first = create!(Post {
        title: texts([("et", "Tere"), ("en", "Hello")])
    })
    .await?;
    let second = create!(Post {
        title: texts([("et", "Tere"), ("en", "Hi")])
    })
    .await?;

    assert_eq!(first.slug.get_in("et"), Some("tere"));
    assert_eq!(second.slug.get_in("et"), Some("tere-2"));
    assert_eq!(second.slug.get_in("en"), Some("hi"));
    Ok(())
}

#[laravel::test(app = create)]
async fn uniqueness_is_per_locale(_app: Application) -> laravel::Result<()> {
    create!(Post {
        title: texts([("et", "Tere")])
    })
    .await?;
    let english = create!(Post {
        title: texts([("en", "Tere")])
    })
    .await?;

    assert_eq!(english.slug.get_in("en"), Some("tere"));
    Ok(())
}

#[laravel::test(app = create)]
async fn third_duplicate_gets_3(_app: Application) -> laravel::Result<()> {
    for _ in 0..2 {
        create!(Post {
            title: texts([("et", "Tere")])
        })
        .await?;
    }
    let third = create!(Post {
        title: texts([("et", "Tere")])
    })
    .await?;

    assert_eq!(third.slug.get_in("et"), Some("tere-3"));
    Ok(())
}

#[laravel::test(app = create)]
async fn explicit_slug_is_kept(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: texts([("et", "Tere"), ("en", "Hello")]),
        slug: texts([("et", "minu-tere")])
    })
    .await?;

    assert_eq!(post.slug, texts([("et", "minu-tere"), ("en", "hello")]));
    Ok(())
}

#[laravel::test(app = create)]
async fn update_keeps_by_default(_app: Application) -> laravel::Result<()> {
    create!(Post {
        title: texts([("et", "Tere")])
    })
    .await?;
    let mut second = create!(Post {
        title: texts([("et", "Tere")])
    })
    .await?;
    assert_eq!(second.slug.get_in("et"), Some("tere-2"));

    update!(second {
        title: texts([("et", "Tere taas")])
    })
    .await?;

    assert_eq!(second.slug.get_in("et"), Some("tere-2"));
    let stored = Post::find(second.id).await?.expect("post exists");
    assert_eq!(stored.slug.get_in("et"), Some("tere-2"));
    Ok(())
}

#[laravel::test(app = create)]
async fn update_fills_new_locale(_app: Application) -> laravel::Result<()> {
    let mut post = create!(Post {
        title: texts([("et", "Tere")])
    })
    .await?;

    update!(post {
        title: texts([("et", "Tere uuesti"), ("en", "Hello")])
    })
    .await?;

    assert_eq!(post.slug, texts([("et", "tere"), ("en", "hello")]));
    let stored = Post::find(post.id).await?.expect("post exists");
    assert_eq!(stored.slug, post.slug);
    Ok(())
}

#[laravel::test(app = create)]
async fn regenerate_option_regenerates_changed_locale(_app: Application) -> laravel::Result<()> {
    let mut entry = create!(Entry {
        title: texts([("et", "Tere"), ("en", "Hello")])
    })
    .await?;

    update!(entry {
        title: texts([("et", "Head aega"), ("en", "Hello")])
    })
    .await?;

    assert_eq!(entry.slug, texts([("et", "head-aega"), ("en", "hello")]));
    let stored = Entry::find(entry.id).await?.expect("entry exists");
    assert_eq!(stored.slug, entry.slug);
    Ok(())
}

#[laravel::test(app = create)]
async fn regenerate_keeps_slug_set_in_the_same_update(_app: Application) -> laravel::Result<()> {
    let mut entry = create!(Entry {
        title: texts([("et", "Tere")])
    })
    .await?;

    update!(entry {
        title: texts([("et", "Head aega")]),
        slug: texts([("et", "oma-slug")])
    })
    .await?;

    assert_eq!(entry.slug.get_in("et"), Some("oma-slug"));
    Ok(())
}

#[laravel::test(app = create)]
async fn uniqueness_ignores_self_on_update(_app: Application) -> laravel::Result<()> {
    let mut entry = create!(Entry {
        title: texts([("et", "Tere")])
    })
    .await?;

    update!(entry {
        title: texts([("et", "Tere!")])
    })
    .await?;

    assert_eq!(entry.slug.get_in("et"), Some("tere"));
    Ok(())
}

#[laravel::test(app = create)]
async fn helpers_work_in_own_hooks(_app: Application) -> laravel::Result<()> {
    create!(Article {
        name: texts([("et", "Uudis")])
    })
    .await?;
    let mut article = create!(Article {
        name: texts([("et", "Uudis")])
    })
    .await?;
    assert!(article.touched);
    assert_eq!(article.slug.get_in("et"), Some("uudis-2"));

    update!(article {
        name: texts([("et", "Uudis"), ("en", "News")])
    })
    .await?;

    assert_eq!(article.slug, texts([("et", "uudis-2"), ("en", "news")]));
    Ok(())
}

#[laravel::test(app = create)]
async fn fallback_used_for_symbols_only_title(_app: Application) -> laravel::Result<()> {
    let first = create!(Page {
        title: texts([("et", "!!!"), ("en", "")])
    })
    .await?;
    let second = create!(Page {
        title: texts([("et", "???")])
    })
    .await?;

    assert_eq!(first.slug, texts([("et", "post")]));
    assert_eq!(second.slug.get_in("et"), Some("post-2"));
    Ok(())
}

#[laravel::test(app = create)]
async fn no_fallback_means_no_slug(_app: Application) -> laravel::Result<()> {
    let post = create!(Post {
        title: texts([("et", "!!!"), ("en", "Hello")])
    })
    .await?;

    assert_eq!(post.slug, texts([("en", "hello")]));
    Ok(())
}

#[laravel::test(app = create)]
async fn reserved_slug_gets_suffix(_app: Application) -> laravel::Result<()> {
    let page = create!(Page {
        title: texts([("en", "Create")])
    })
    .await?;
    let other = create!(Page {
        title: texts([("en", "Create!")])
    })
    .await?;

    assert_eq!(page.slug.get_in("en"), Some("create-2"));
    assert_eq!(other.slug.get_in("en"), Some("create-3"));
    Ok(())
}

#[laravel::test(app = create)]
async fn reserved_applies_per_locale(_app: Application) -> laravel::Result<()> {
    let page = create!(Page {
        title: texts([("et", "Uus"), ("en", "Uus")])
    })
    .await?;

    assert_eq!(page.slug, texts([("et", "uus-2"), ("en", "uus-2")]));
    Ok(())
}

#[laravel::test(app = create)]
async fn reserved_does_not_touch_explicit_slugs(_app: Application) -> laravel::Result<()> {
    let page = create!(Page {
        title: texts([("en", "Create")]),
        slug: texts([("en", "create")])
    })
    .await?;

    assert_eq!(page.slug.get_in("en"), Some("create"));
    Ok(())
}

#[laravel::test(app = create)]
async fn regenerate_honors_fallback_and_reserved(_app: Application) -> laravel::Result<()> {
    let mut draft = create!(Draft2 {
        title: texts([("et", "Tere"), ("en", "Hello")])
    })
    .await?;

    update!(draft {
        title: texts([("et", "!!!"), ("en", "Create")])
    })
    .await?;

    assert_eq!(draft.slug, texts([("et", "post"), ("en", "create-2")]));
    Ok(())
}

#[test]
fn trait_reports_options() {
    assert_eq!(<Post as Sluggable>::SLUG_FALLBACK, None);
    assert!(<Post as Sluggable>::RESERVED_SLUGS.is_empty());
    assert_eq!(<Page as Sluggable>::SLUG_FALLBACK, Some("Post"));
    assert_eq!(<Page as Sluggable>::RESERVED_SLUGS, ["create", "Uus"]);
    assert_eq!(<Post as Sluggable>::ON_UPDATE, OnUpdate::Keep);
    assert_eq!(<Post as Sluggable>::SLUG_PARAMETER, "post");
    assert_eq!(<Entry as Sluggable>::ON_UPDATE, OnUpdate::Regenerate);
    assert_eq!(<Entry as Sluggable>::SLUG_PARAMETER, "entry");
    assert_eq!(<Article as Sluggable>::SLUG_PARAMETER, "article");
    assert_eq!(<Post as Sluggable>::source().name(), "title");
}
