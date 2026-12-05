# laravel-rust-lang

Translations for [Laravel for Rust](https://crates.io/crates/laravel-rust) applications: JSON language files, a compile-checked `t!` macro, localized routes, language switchers, translated validation and authorization messages, and `lang:*` console commands, plus a matching translator for React, Vue and Svelte pages.

| Package | Where | What |
| --- | --- | --- |
| `laravel-rust-lang` (crate) | [`laravel-rust-lang/`](laravel-rust-lang/README.md) | The Laravel for Rust package. Start here. |
| `laravel-rust-lang-macros` (crate) | [`laravel-rust-lang-macros/`](laravel-rust-lang-macros/) | Procedural macros re-exported by `laravel-rust-lang`; not used directly. |
| `laravel-rust-lang` (npm) | [`js/`](js/README.md) | Translator for the `lang` Inertia prop, with `/react`, `/vue` and `/svelte` adapters. |
| Agent skill | [`laravel-rust-lang/skills/laravel-rust-lang/`](laravel-rust-lang/skills/laravel-rust-lang/SKILL.md) | `SKILL.md` and copy-paste language switchers for coding agents. |

## Development

```sh
cargo test --workspace
cd js && npm ci && npx vitest run
```

## License

MIT. See [LICENSE](LICENSE).
