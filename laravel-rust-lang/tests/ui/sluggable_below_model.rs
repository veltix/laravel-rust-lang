use laravel::model::model;
use laravel_rust_lang::{Translations, sluggable};

#[model]
#[sluggable(from = title)]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

fn main() {}
