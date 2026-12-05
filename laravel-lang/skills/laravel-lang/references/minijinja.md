# Language switcher: MiniJinja templates

Needs the crate's `minijinja` feature. The provider adds these template functions:

| Function | Returns |
| --- | --- |
| `t('messages.welcome', name='Mari')` | The translation. An integer `count=` picks the plural form: `t('messages.apples', count=3)`. |
| `locale()` | The current locale, such as `et`. |
| `locales()` | `LANG_LOCALES` as a list. |
| `alternates()` | The language switcher's entries: `locale`, `name`, `url`, `active`. |
| `route('products::show', 5)` | A route's URL. For a localized route, in the current locale; `locale='en'` picks one. Other routes get the framework's URL. |

`alternates()` has one entry per locale in `LANG_LOCALES` order, such as `{ locale: "et", name: "Eesti", url: "https://example.com/tooted/5", active: true }`. `url` is the current page in that language (query string kept) on a localized route, and the `/locale/{locale}` switch endpoint elsewhere. Both work as plain links.

`route()` names a handler by its path, or by an end of it that starts after `::`: `route('products::show', 5)` or `route('crate::http::handlers::products::show', 5)`. When the name fits more than one localized handler, rendering fails and the message names the candidates. Positional parameters fill the URI's placeholders in order, named ones fill by name, and any other named one goes to the query string. A map parameter fills the placeholder with its `id`, or the field the URI names (`{post:slug}`).

## The layout

```html
<!DOCTYPE html>
<html lang="{{ locale() }}">
    <head>
        <meta charset="utf-8">
        <meta name="viewport" content="width=device-width, initial-scale=1">
        {{ head() }}
    </head>
    <body>
        {% include "partials/language-switcher.html" %}
        {% block content %}{% endblock %}
    </body>
</html>
```

`lang` on `<html>` tells screen readers, spell checkers and search engines the page's language. `{{ head() }}` renders the `hreflang` alternate links and `og:locale` that the package adds to localized pages. (An Inertia root view renders them with `{{ inertia_head }}` instead.)

## Rules every switcher follows

- Plain links to `url`. The switch endpoint returns to the page in the `Referer` header, so no `rel="noreferrer"`.
- `hreflang` and `lang` on each link: each name is written in its own language, so screen readers pronounce it correctly.
- `aria-current="page"` on the current language, which also gets a visual difference besides color.
- An `aria-label` on the `<nav>`, translated with `t()`, so the landmark is announced as the language menu.
- Text colors with at least 4.5:1 contrast. Avoid light grays such as Tailwind's `zinc-400` on white (2.6:1).
- Nothing to show with fewer than two languages.

Add the label to the flat language files: `lang/en.json` `{ "Language": "Language" }`, `lang/et.json` `{ "Language": "Keel" }`. A missing key would show the key itself, which here reads fine, but `lang:check` reports keys missing from the source locale.

## Inline links

`resources/views/partials/language-switcher.html`:

```html
{% set languages = alternates() %}
{% if languages|length > 1 %}
<nav aria-label="{{ t('Language') }}">
    <ul class="flex gap-3 text-sm">
        {% for language in languages %}
        <li>
            <a href="{{ language.url }}" hreflang="{{ language.locale }}" lang="{{ language.locale }}"
                {% if language.active %}aria-current="page" class="font-semibold text-zinc-900 underline underline-offset-4"{% else %}class="text-zinc-600 hover:text-zinc-900"{% endif %}>
                {{ language.name }}
            </a>
        </li>
        {% endfor %}
    </ul>
</nav>
{% endif %}
```

## Dropdown

A native `<details>` disclosure: keyboard and screen reader support with no JavaScript, and the options stay real links. Don't use a `<select>` that navigates on change; that changes the page while a keyboard user is still moving through the options.

`resources/views/partials/language-menu.html`:

```html
{% set languages = alternates() %}
{% set current = languages|selectattr("active")|first %}
{% if languages|length > 1 and current %}
<nav aria-label="{{ t('Language') }}" class="relative text-sm">
    <details>
        <summary class="cursor-pointer rounded-md px-3 py-1.5 text-zinc-900 hover:bg-zinc-100">
            <span lang="{{ current.locale }}">{{ current.name }}</span>
        </summary>
        <ul class="absolute right-0 z-10 mt-1 min-w-36 rounded-md border border-zinc-200 bg-white py-1 shadow-lg">
            {% for language in languages %}
            <li>
                <a href="{{ language.url }}" hreflang="{{ language.locale }}" lang="{{ language.locale }}"
                    {% if language.active %}aria-current="page" class="block px-3 py-1.5 font-semibold text-zinc-900"{% else %}class="block px-3 py-1.5 text-zinc-700 hover:bg-zinc-100"{% endif %}>
                    {{ language.name }}
                </a>
            </li>
            {% endfor %}
        </ul>
    </details>
</nav>
{% endif %}
```

## Translating and linking in templates

```html
<h1>{{ t('messages.welcome', name=user.name) }}</h1>
<p>{{ t('messages.apples', count=basket|length) }}</p>
<a href="{{ route('products::show', product.id) }}">{{ product.name }}</a>
<a href="{{ route('products::index', locale='en') }}" hreflang="en" lang="en">English catalogue</a>
```

Template keys aren't checked at compile time; `laravel lang:check` reports `t('..')` keys in `resources/views` that are missing from the source locale.
