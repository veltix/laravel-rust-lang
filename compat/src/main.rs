fn main() {
    let title = laravel_rust_lang::Translations::new().with("en", "Hello");
    println!("{}", title.get_or_fallback_in("en"));
}
