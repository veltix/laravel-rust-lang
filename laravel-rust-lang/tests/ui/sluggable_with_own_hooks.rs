use laravel::model::{Hooks, model};
use laravel_rust_lang::{Translations, sluggable};

#[sluggable(from = title)]
#[model(hooks)]
pub struct Post {
    pub id: i64,
    pub title: Translations,
    pub slug: Translations,
}

impl Hooks for Post {}

fn main() {}
