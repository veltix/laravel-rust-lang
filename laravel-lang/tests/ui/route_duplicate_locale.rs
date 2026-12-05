async fn show() {}

fn main() {
    let _ = laravel_lang::route!(show, locale = "en", locale = "et");
}
