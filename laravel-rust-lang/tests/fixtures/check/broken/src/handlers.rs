use laravel::prelude::*;
use laravel_rust_lang::t;

pub fn index() -> String {
    format!("{} {}", t!("Welcome"), route!(home).unwrap())
}
