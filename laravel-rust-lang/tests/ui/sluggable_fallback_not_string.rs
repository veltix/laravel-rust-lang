use laravel::model::model;
use laravel_rust_lang::{Translations, sluggable};

#[sluggable(from = title, fallback = post)]
#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

fn main() {}
