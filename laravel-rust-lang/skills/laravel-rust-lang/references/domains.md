# Domains per language

One domain per language (`example.ee` Estonian, `example.com` English) instead of `/en` prefixes. The README's "Domains per language" section has the full details.

```dotenv
LANG_LOCALES=et,en
LANG_DOMAINS=et=example.ee,en=example.com
```

No route changes: `route.localized(..)` serves each route on every domain, translated per `routes.json`, with no `/{locale}` prefix.

## Rules

- `LANG_DOMAINS` is comma-separated `locale=host` pairs (`host` or `host:port`). Empty or unset means path-prefix mode. Boot fails for a locale without a host, a host for an unknown locale, a repeated locale or host, an invalid host (scheme, path, `@`), or hosts differing only by port. No IPv6; write IDNs in punycode.
- The domain's locale is authoritative. Session, `PreferredLocale` and `Accept-Language` only apply on hosts that aren't locale domains. Visiting a domain never writes the session. API routes follow the domain too, else `Accept-Language`.
- `LANG_PREFIX_DEFAULT_LOCALE` and `LANG_DETECT_ON_ROOT` are ignored in domain mode.
- On a host that isn't a locale domain, a `GET`/`HEAD` to a canonical URL redirects (`302`, `noindex`, query kept) to the negotiated locale's domain; other methods are served in that locale.
- `route!`, `redirect!`, template `route()`, `alternates`, `hreflang` and the Inertia `lang` prop give absolute URLs with the request's scheme on the target domain. The port is the one configured for that host in `LANG_DOMAINS`; the request's port is never carried to another domain.
- `GET /locale/{locale}` redirects to the target domain, to the `Referer`'s page in that language (query kept) when the `Referer` is from the current origin or any locale domain on the same scheme (any port, no `user@`); otherwise to the target domain's `/`.
- Each domain has its own cookies, so its own session and login.
- Production: `trust_hosts` replaces the default, so list `APP_URL`'s host and every locale domain, or other hosts get `400`:

```rust
use laravel::foundation::ApplicationBuilder;

pub fn trust_locale_domains(application: ApplicationBuilder) -> ApplicationBuilder {
    application.with_middleware(|middleware, _| {
        // The list replaces the default (APP_URL's host), so it names that host too.
        middleware.trust_hosts(["example.com", "example.ee"]);
    })
}
```

- Local Herd: `herd link myapp-en && herd secure myapp-en`, then `LANG_DOMAINS=et=myapp.test,en=myapp-en.test`.
