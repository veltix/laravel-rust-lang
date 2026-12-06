use laravel::model::model;
use laravel_rust_lang::{Translations, sluggable};

#[sluggable(from = headline)]
#[model]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

fn main() {}
