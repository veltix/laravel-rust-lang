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
