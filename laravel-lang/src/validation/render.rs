//! Renders the framework's validation errors in the current locale.

use laravel::http::{IntoResponse, Json, Next, Redirect, Request, Response, StatusCode, middleware};
use laravel::str::Str;
use laravel::validation::InvalidInput;
use serde_json::json;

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

/// An `errors().render(..)` hook for `InvalidInput`: the framework's `422` rendering (JSON, or a
/// redirect back with the errors and old input) with every message in the current locale. Returns
/// `None`, leaving the framework's English, when the locale words messages as the framework does.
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
    Some(
        Redirect::back()
            .with_errors(translated)
            .with_input(request)
            .into_response(),
    )
}

/// Reads a JSON body that a page will be redirected back from, such as an Inertia form's, so
/// [`render_invalid_input`] can flash it as old input. The framework reads form bodies before
/// errors are rendered, but a JSON body only inside the handler, out of a renderer's reach.
#[middleware]
pub(crate) async fn load_json_form_input(mut request: Request, next: Next) -> laravel::Result<Response> {
    let is_json = request
        .header("content-type")
        .is_some_and(|content_type| content_type.starts_with("application/json"));
    if is_json && !request.expects_json() {
        request.load_input().await?;
    }
    Ok(next.run(request).await)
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
