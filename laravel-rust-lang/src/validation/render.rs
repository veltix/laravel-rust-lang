//! Renders the framework's validation errors in the current locale.

use std::sync::{Arc, Mutex, PoisonError};

use laravel::http::{IntoResponse, Json, Next, Request, Response, StatusCode, middleware};
use laravel::str::Str;
use laravel::validation::InvalidInput;
use laravel::view::view;
use serde_json::{Value, json};

use super::catalog::Templates;
use super::matcher::{Captures, match_message};
use crate::catalog::resolve;
use crate::format::{Entry, format};

/// One message of a field, with the rule and placeholder values it was built from, if recognized.
struct FieldMessage<'e> {
    field: &'e str,
    message: &'e str,
    matched: Option<(&'static str, Captures)>,
}

tokio::task_local! {
    /// The translated errors a validation redirect flashes, keyed by form, as the renderer leaves
    /// them for [`translate_flashed_errors`].
    static FLASHED: Arc<Mutex<Option<Value>>>;
}

/// An `errors().render(..)` hook for `InvalidInput`: the framework's `422` rendering with every
/// message in the current locale. It renders the JSON response itself. A redirect back is the
/// framework's own, which flashes the old input without the request's password fields, and
/// [`translate_flashed_errors`] swaps in the translated errors. Returns `None`, leaving the
/// framework's English, when the locale words messages as the framework does.
pub(crate) fn render_invalid_input(error: &InvalidInput, request: &Request, status: StatusCode) -> Option<Response> {
    if status != StatusCode::UNPROCESSABLE_ENTITY {
        return None;
    }
    let locale = crate::locale();
    let templates = Templates::for_locale(&locale);
    if templates.is_framework_wording() {
        return None;
    }
    let expects_json = request.expects_json();
    if !expects_json && request.session().is_err() {
        return None;
    }

    let translated = translate(error, &templates, &locale);
    if expects_json {
        let body = json!({ "message": summary(&translated, &templates), "errors": translated });
        return Some((status, Json(body)).into_response());
    }
    // `View::with_errors` keys the errors by the form the framework's redirect flashes them under.
    let flashed = view("laravel_rust_lang::errors", ())
        .with_errors(&translated)
        .data()
        .get("form_errors")
        .cloned();
    let _ = FLASHED.try_with(|slot| *slot.lock().unwrap_or_else(PoisonError::into_inner) = flashed);
    None
}

/// Flashes the errors [`render_invalid_input`] translated with the framework's validation
/// redirect, after the English errors it flashes, so the session keeps the translated ones.
#[middleware]
pub(crate) async fn translate_flashed_errors(request: Request, next: Next) -> Response {
    let slot = Arc::new(Mutex::new(None));
    let response = FLASHED.scope(Arc::clone(&slot), next.run(request)).await;
    let flashed = slot.lock().unwrap_or_else(PoisonError::into_inner).take();
    match flashed {
        Some(errors) if response.status().is_redirection() => response.with("errors", errors),
        _ => response,
    }
}

fn translate(error: &InvalidInput, templates: &Templates<'_>, locale: &str) -> InvalidInput {
    let messages: Vec<FieldMessage<'_>> = error
        .errors()
        .iter()
        .flat_map(|(field, messages)| {
            messages.iter().map(move |message| FieldMessage {
                field,
                message,
                matched: match_message(message),
            })
        })
        .collect();
    let fields = Fields::new(&messages, templates);
    let rewrite = Rewrite {
        templates,
        locale,
        fields: &fields,
    };

    let mut translated = InvalidInput::new();
    for message in &messages {
        translated.add(message.field, rewrite.message(message));
    }
    match error.form() {
        "default" => translated,
        form => translated.for_form(form),
    }
}

/// The first message, followed by the locale's "(and :count more errors)" when there are more.
fn summary(errors: &InvalidInput, templates: &Templates<'_>) -> String {
    let mut messages = errors.errors().values().flatten();
    let Some(first) = messages.next() else {
        return errors.to_string();
    };
    match messages.count() {
        0 => first.clone(),
        more => templates.summary(first, more).unwrap_or_else(|| errors.to_string()),
    }
}

struct Rewrite<'r> {
    templates: &'r Templates<'r>,
    locale: &'r str,
    fields: &'r Fields<'r>,
}

impl Rewrite<'_> {
    fn message(&self, message: &FieldMessage<'_>) -> String {
        match &message.matched {
            Some((rule, captures)) => self.rule_message(message.field, rule, captures),
            None => self.keyed_message(message.field, message.message),
        }
        .unwrap_or_else(|| message.message.to_owned())
    }

    /// The locale's template for `rule`, with the field labels in the locale.
    fn rule_message(&self, field: &str, rule: &str, captures: &Captures) -> Option<String> {
        let template = self.templates.template(rule)?;
        let mut params: Captures = captures
            .iter()
            .map(|(name, value)| {
                let translated = match *name {
                    "attribute" => self.label(field),
                    "other" | "date" => self.fields.key_of(value).and_then(|key| self.label(key)),
                    _ => None,
                };
                (*name, translated.unwrap_or_else(|| value.clone()))
            })
            .collect();
        params.extend(position(field));
        Some(self.fill(template, &params))
    }

    /// A custom message that is a translation key, such as `validation.custom.email_taken`.
    fn keyed_message(&self, field: &str, key: &str) -> Option<String> {
        let (entry, _) = resolve(key, self.locale)?;
        let mut params = vec![("attribute", self.label(field).unwrap_or_else(|| display_name(field)))];
        params.extend(position(field));
        let text = format(entry, self.locale, &params, None);
        (!text.is_empty()).then_some(text)
    }

    /// The locale's `attributes` label for `field`, its `:index` and `:position` filled in.
    fn label(&self, field: &str) -> Option<String> {
        let label = self.templates.attribute(field)?;
        Some(self.fill(label, &position(field)))
    }

    fn fill(&self, template: &str, params: &[(&str, String)]) -> String {
        format(&Entry::Text(template.to_owned()), self.locale, params, None)
    }
}

/// `:index` and `:position` for a list item's field, as the framework fills them: the first
/// numeric segment of the path, from 0 and from 1.
fn position(field: &str) -> Vec<(&'static str, String)> {
    field
        .split('.')
        .find_map(|segment| segment.parse::<u128>().ok())
        .map(|index| vec![("index", index.to_string()), ("position", (index + 1).to_string())])
        .unwrap_or_default()
}

/// The framework's label for a field without one: its path in words, or the path itself for a
/// list item.
fn display_name(field: &str) -> String {
    if field.split('.').any(|segment| segment.parse::<usize>().is_ok()) {
        field.to_owned()
    } else {
        field.snake().replace('_', " ")
    }
}

/// The English labels a message may name another field by, such as `:other` in "must match
/// :other", each with that field's key.
struct Fields<'a> {
    labels: Vec<(String, &'a str)>,
}

impl<'a> Fields<'a> {
    fn new(messages: &'a [FieldMessage<'a>], templates: &Templates<'a>) -> Self {
        let mut labels: Vec<(String, &'a str)> = messages
            .iter()
            .filter_map(|message| {
                let (_, captures) = message.matched.as_ref()?;
                let (_, label) = captures.iter().find(|(name, _)| *name == "attribute")?;
                Some((label.clone(), message.field))
            })
            .collect();
        labels.extend(
            messages
                .iter()
                .map(|message| (display_name(message.field), message.field)),
        );
        labels.extend(templates.attribute_keys().map(|key| (display_name(key), key)));
        Self { labels }
    }

    fn key_of(&self, label: &str) -> Option<&'a str> {
        self.labels
            .iter()
            .find(|(known, _)| known == label)
            .map(|(_, key)| *key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_count_from_one() {
        assert_eq!(
            position("items.3.name"),
            vec![("index", "3".to_owned()), ("position", "4".to_owned())]
        );
        assert!(position("email").is_empty());
    }

    #[test]
    fn display_names_match_the_framework() {
        assert_eq!(display_name("starts_on"), "starts on");
        assert_eq!(display_name("items.3.name"), "items.3.name");
    }
}
