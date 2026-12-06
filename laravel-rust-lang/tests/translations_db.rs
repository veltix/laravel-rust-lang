#![cfg(feature = "database")]

mod support;

use laravel::foundation::ApplicationBuilder;
use laravel::model::{create, model, update};
use laravel::testing::prelude::*;
use laravel_rust_lang::{TranslatedColumn, Translations};

laravel::db::migrations!(fn migrations = "tests/fixtures/migrations");

#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub body: Option<Translations>,
}

fn configure() -> ApplicationBuilder {
    support::configure()
        .with_env("DATABASE_URL", "sqlite::memory:")
        .with_migrations(migrations())
        .refresh_database()
}

fn create() -> Application {
    configure().create()
}

fn title(pairs: [(&str, &str); 2]) -> Translations {
    Translations::from(pairs)
}

#[laravel::test(app = create)]
async fn create_and_read_back(_app: Application) -> laravel::Result<()> {
    let title = title([("et", "Tere"), ("en", "Hello")]);
    let post = create!(Post { title: title.clone() }).await?;

    let found = Post::find(post.id).await?.expect("post exists");
    assert_eq!(found.title, title);
    Ok(())
}

#[laravel::test(app = create)]
async fn update_one_language(_app: Application) -> laravel::Result<()> {
    let mut post = create!(Post {
        title: title([("et", "Tere"), ("en", "Hello")])
    })
    .await?;

    let mut title = post.title.clone();
    title.set("en", "Hi");
    update!(post { title }).await?;

    let found = Post::find(post.id).await?.expect("post exists");
    assert_eq!(found.title.get_in("en"), Some("Hi"));
    assert_eq!(found.title.get_in("et"), Some("Tere"));
    Ok(())
}

#[laravel::test(app = create)]
async fn query_by_locale(_app: Application) -> laravel::Result<()> {
    create!(Post {
        title: title([("et", "Tere"), ("en", "Hello")])
    })
    .await?;
    create!(Post {
        title: title([("et", "Head aega"), ("en", "Tere")])
    })
    .await?;
    create!(Post {
        title: title([("fi", "Moi"), ("en", "Hi")])
    })
    .await?;

    let found = Post::query().filter(Post::title.locale("et").eq("Tere")).get().await?;

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title.get_in("en"), Some("Hello"));
    Ok(())
}

#[laravel::test(app = create)]
async fn null_optional_translations(_app: Application) -> laravel::Result<()> {
    let title = title([("et", "Tere"), ("en", "Hello")]);
    let post = create!(Post { title: title.clone() }).await?;
    assert_eq!(Post::find(post.id).await?.expect("post exists").body, None);

    let body = Some(title);
    let with_body = create!(Post {
        title: Translations::new(),
        body
    })
    .await?;
    let found = Post::find(with_body.id).await?.expect("post exists");
    assert_eq!(found.body.expect("body").get_in("et"), Some("Tere"));

    let matching = Post::query().filter(Post::body.locale("et").eq("Tere")).get().await?;
    assert_eq!(matching.len(), 1);
    Ok(())
}
