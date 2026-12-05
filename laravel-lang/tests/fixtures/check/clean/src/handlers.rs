use laravel::prelude::*;
use laravel_lang::{route, t};

pub fn index() -> String {
    format!("{} {}", t!("Welcome"), route!(home).unwrap())
}
