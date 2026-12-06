use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use laravel::http::{IntoMiddleware, Method, Middleware, MiddlewareGroup, Next, Request, Response};
use laravel::routing::{Handler, RouteHandler, Router};

use super::Variant;
use super::canonical::{Canonical, DetectOnRoot, Shared};
use super::registry::{self, Builder, LocaleRoute, MAX_LOCALES, dispatch_locale_index};
use crate::config::LangConfig;
use crate::format::Entry;
use crate::locale::with_config;
use crate::middleware::SESSION_KEY;

static APPLICATIONS: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The application whose routes are being registered, so `check` can tell its registrations
    /// from those of other applications in the process.
    static APPLICATION: Cell<u64> = const { Cell::new(0) };

    /// The configuration routes are localized with. Route files run inside
    /// `Application::create`, on the thread that ran `LangServiceProvider::register` just
    /// before, without a request context.
    static CONFIG: RefCell<Option<LangConfig>> = const { RefCell::new(None) };
}

/// Remembers `config` for the routes of the application being created, and returns that
/// application's number.
pub(crate) fn remember_config(config: LangConfig) -> u64 {
    CONFIG.with_borrow_mut(|slot| *slot = Some(config));
    let application = APPLICATIONS.fetch_add(1, Ordering::Relaxed) + 1;
    APPLICATION.set(application);
    application
}

pub(crate) fn application() -> u64 {
    APPLICATION.get()
}

/// Registers routes once per locale, at translated URIs.
pub trait LocalizedRoutes {
    /// Registers each route at its canonical URI, as written, and at one URI per locale in
    /// `LANG_LOCALES`: a `/{locale}` prefix (except for an unprefixed default locale) followed
    /// by the route's literal segments translated with `lang/{locale}/routes.json`. A segment
    /// missing there uses the fallback locale's translation, else stays as written. A locale's
    /// URL sets that locale and stores it in the session, except a URL equal to the canonical
    /// one, which follows the session's locale.
    ///
    /// Call it on a route file's top-level router: the URIs of an enclosing `prefix` group
    /// aren't localized, and the application fails to boot when a route is served elsewhere than
    /// where `localized` registered it. Each route needs a handler of its own, which the
    /// application also fails to boot without.
    ///
    /// ```no_run
    /// use laravel::routing::Router;
    /// use laravel_rust_lang::routing::LocalizedRoutes;
    ///
    /// # mod products { pub async fn show() {} }
    /// fn routes(route: &mut Router) {
    ///     route.localized(|route| {
    ///         // `/products/{product}`, `/tooted/{product}`, and `/en/products/{product}`.
    ///         route.get("/products/{product}", products::show);
    ///     });
    /// }
    /// ```
    ///
    /// # Panics
    ///
    /// Panics while the application starts when `LangServiceProvider` isn't registered.
    fn localized(&mut self, routes: impl FnOnce(&mut LocalizedRouter));
}

impl LocalizedRoutes for Router {
    fn localized(&mut self, routes: impl FnOnce(&mut LocalizedRouter)) {
        let mut localized = LocalizedRouter { routes: Vec::new() };
        routes(&mut localized);

        let config = CONFIG
            .with_borrow(Clone::clone)
            .expect("laravel-rust-lang: `localized` routes need `LangServiceProvider` in `with_providers`");
        for route in localized.routes {
            (route.register)(self, &route.middleware, &config);
        }
    }
}

type Register = Box<dyn FnOnce(&mut Router, &MiddlewareGroup, &LangConfig)>;

/// Collects the routes of a [`localized`](LocalizedRoutes::localized) group.
pub struct LocalizedRouter {
    routes: Vec<LocalizedRoute>,
}

/// A localized route; its settings apply to every locale's registration.
pub struct LocalizedRoute {
    middleware: MiddlewareGroup,
    register: Register,
}

impl LocalizedRoute {
    /// Adds middleware to the route in every locale.
    pub fn middleware(&mut self, middleware: impl IntoMiddleware) -> &mut Self {
        self.middleware.append(middleware);
        self
    }
}

macro_rules! methods {
    ($($name:ident => $method:ident),*) => {
        impl LocalizedRouter {
            $(
                #[doc = concat!("Registers a localized `", stringify!($method), "` route.")]
                pub fn $name<H, T, R>(&mut self, uri: &str, handler: H) -> &mut LocalizedRoute
                where
                    H: Handler<T> + RouteHandler<R>,
                    T: 'static,
                {
                    self.on(Method::$method, uri, handler)
                }
            )*
        }
    };
}

methods!(get => GET, post => POST, put => PUT, patch => PATCH, delete => DELETE);

impl LocalizedRouter {
    fn on<H, T, R>(&mut self, method: Method, uri: &str, handler: H) -> &mut LocalizedRoute
    where
        H: Handler<T> + RouteHandler<R>,
        T: 'static,
    {
        let uri = uri.to_owned();
        self.routes.push_mut(LocalizedRoute {
            middleware: MiddlewareGroup::new(),
            register: Box::new(move |router, middleware, config| {
                register(router, &method, &uri, handler, middleware, config);
            }),
        })
    }
}

fn register<H, T, R>(
    router: &mut Router,
    method: &Method,
    uri: &str,
    handler: H,
    middleware: &MiddlewareGroup,
    config: &LangConfig,
) where
    H: Handler<T> + RouteHandler<R>,
    T: 'static,
{
    let methods = std::slice::from_ref(method);
    let canonical = normalize(uri);
    // Boot reports too many locales; until then only the canonical route exists.
    if config.locales.len() > MAX_LOCALES {
        router.on(methods, &canonical, handler).middleware(middleware.clone());
        return;
    }
    if config.domain_mode() {
        register_on_domains(router, methods, &canonical, handler, middleware, config);
        return;
    }

    let uris: Vec<(String, String)> = config
        .locales
        .iter()
        .map(|locale| (locale.clone(), localized_uri(&canonical, locale, config)))
        .collect();

    let shares_canonical: Vec<bool> = uris.iter().map(|(_, localized)| *localized == canonical).collect();
    let build: Builder = {
        let handler = handler.clone();
        let shares_canonical = shares_canonical.clone();
        Arc::new(move |index, positional, named| {
            if shares_canonical.get(index) == Some(&true) {
                return registry::url(handler.clone(), positional, named);
            }
            dispatch_locale_index!(
                index,
                N => registry::url(Variant::<H, N>(handler.clone()), positional, named),
                _ => Err(laravel::abort_with(500, format!("laravel-rust-lang: no locale has index {index}"))),
            )
        })
    };

    // An untranslated route in an unprefixed default locale has the canonical URI, so that
    // locale shares the canonical route instead of registering it twice.
    let route = router.on(methods, &canonical, handler.clone());
    if let Some((locale, _)) = uris.iter().find(|(_, localized)| *localized == canonical) {
        if canonical == "/" && config.detect_on_root {
            route.middleware(DetectOnRoot {
                config: config.clone(),
                build: Arc::clone(&build),
            });
        }
        route.middleware(Shared {
            locale: locale.clone(),
            config: config.clone(),
            build: Arc::clone(&build),
        });
    } else {
        route.middleware(Canonical {
            config: config.clone(),
            build: Arc::clone(&build),
        });
    }
    route.middleware(middleware.clone());

    for (index, (locale, localized)) in uris.iter().enumerate() {
        if *localized == canonical {
            continue;
        }
        dispatch_locale_index!(index, N => {
            router
                .on(methods, localized, Variant::<H, N>(handler.clone()))
                .middleware(UseLocale::remembering(locale.clone()))
                .middleware(middleware.clone());
        }, _ => {});
    }

    let routes = uris
        .into_iter()
        .map(|(locale, uri)| LocaleRoute {
            locale,
            uri,
            domain: None,
        })
        .collect();
    registry::record(
        std::any::TypeId::of::<H>(),
        std::any::type_name::<H>(),
        &canonical,
        routes,
        build,
    );
}

/// Domain mode: each locale's `Variant` on its own domain at the translated path, without a
/// prefix, and the canonical route on any host. Domain routes take precedence, so the canonical
/// route only answers paths a domain doesn't serve, and hosts that aren't a locale's.
fn register_on_domains<H, T, R>(
    router: &mut Router,
    methods: &[Method],
    canonical: &str,
    handler: H,
    middleware: &MiddlewareGroup,
    config: &LangConfig,
) where
    H: Handler<T> + RouteHandler<R>,
    T: 'static,
{
    let routes: Vec<LocaleRoute> = config
        .locales
        .iter()
        .map(|locale| LocaleRoute {
            locale: locale.clone(),
            uri: join(&translated_path(canonical, locale, config)),
            domain: config.route_domain(locale),
        })
        .collect();

    let build: Builder = {
        let handler = handler.clone();
        Arc::new(move |index, positional, named| {
            let url = dispatch_locale_index!(
                index,
                N => registry::url(Variant::<H, N>(handler.clone()), positional, named),
                _ => Err(laravel::abort_with(500, format!("laravel-rust-lang: no locale has index {index}"))),
            )?;
            // The request's configuration, as several applications may share the registry.
            Ok(
                match with_config(|config| config.locales.get(index).cloned()).flatten() {
                    Some(locale) => registry::on_locale_domain(url, &locale),
                    None => url,
                },
            )
        })
    };

    router
        .on(methods, canonical, handler.clone())
        .middleware(Canonical {
            config: config.clone(),
            build: Arc::clone(&build),
        })
        .middleware(middleware.clone());

    for (index, route) in routes.iter().enumerate() {
        // Boot validation rejects a locale without a domain; until then it has no route.
        let Some(domain) = &route.domain else { continue };
        router.domain(domain).group(|group| {
            dispatch_locale_index!(index, N => {
                group
                    .on(methods, &route.uri, Variant::<H, N>(handler.clone()))
                    .middleware(UseLocale::following_domain(route.locale.clone()))
                    .middleware(middleware.clone());
            }, _ => {});
        });
    }

    registry::record(
        std::any::TypeId::of::<H>(),
        std::any::type_name::<H>(),
        canonical,
        routes,
        build,
    );
}

/// The URI as the router stores it: a leading slash and no trailing one.
fn normalize(uri: &str) -> String {
    format!("/{}", uri.trim_matches('/'))
}

fn localized_uri(canonical: &str, locale: &str, config: &LangConfig) -> String {
    let path = translated_path(canonical, locale, config);
    let prefixed = config.prefix_default_locale || locale != config.default_locale;
    let prefix = if prefixed { format!("/{locale}") } else { String::new() };
    match (prefix.is_empty(), path.is_empty()) {
        (true, true) => "/".to_owned(),
        _ => format!("{prefix}/{}", path.join("/")).trim_end_matches('/').to_owned(),
    }
}

/// The canonical URI's segments, translated into `locale`.
fn translated_path(canonical: &str, locale: &str, config: &LangConfig) -> Vec<String> {
    canonical
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(|segment| translate(segment, locale, &config.fallback_locale))
        .collect()
}

fn join(segments: &[String]) -> String {
    format!("/{}", segments.join("/"))
}

/// A literal segment's translation in `locale`, else `fallback`, else the segment itself.
/// `resolve` only applies the fallback inside a request, and routes register before any.
fn translate(segment: &str, locale: &str, fallback: &str) -> String {
    if segment.contains('{') {
        return segment.to_owned();
    }
    let key = format!("routes.{segment}");
    [locale, fallback]
        .into_iter()
        .find_map(|locale| match crate::resolve(&key, locale) {
            Some((Entry::Text(text), _)) if !text.is_empty() => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| segment.to_owned())
}

/// Sets the locale of a locale's URL. A path-prefix URL is an explicit choice, so it's remembered;
/// a locale's domain is not, as subdomains may share the session cookie.
#[derive(Clone)]
struct UseLocale {
    locale: String,
    remember: bool,
}

impl UseLocale {
    fn remembering(locale: String) -> Self {
        Self { locale, remember: true }
    }

    fn following_domain(locale: String) -> Self {
        Self {
            locale,
            remember: false,
        }
    }
}

impl Middleware for UseLocale {
    async fn handle(&self, request: Request, next: Next) -> laravel::Result<Response> {
        if crate::set_locale(&self.locale).is_ok()
            && self.remember
            && let Ok(session) = request.session()
        {
            session.put(SESSION_KEY, &self.locale);
        }
        Ok(next.run(request).await)
    }
}
