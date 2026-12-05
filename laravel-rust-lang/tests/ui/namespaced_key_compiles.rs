fn main() {
    assert_eq!(laravel_rust_lang::t!("shop::cart.nope", anything = 1), "shop::cart.nope");
}
