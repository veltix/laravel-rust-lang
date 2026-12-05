# laravel-rust-lang-macros

Procedural macros for [`laravel-rust-lang`](https://crates.io/crates/laravel-rust-lang): `t!`, `route!`, `redirect!` and `lang_files!`.

Don't depend on this crate directly. `laravel-rust-lang` re-exports every macro, and the code they expand to calls into it. See the [`laravel-rust-lang` README](https://github.com/veltix/laravel-rust-lang/blob/main/laravel-rust-lang/README.md).

## License

MIT
