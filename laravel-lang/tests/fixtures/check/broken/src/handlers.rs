use laravel::prelude::*;
use laravel_lang::t;

pub fn index() -> String {
    format!("{} {}", t!("Welcome"), route!(home).unwrap())
}
