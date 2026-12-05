//! Recognizes the framework's English validation messages and recovers their placeholder values.

use std::sync::LazyLock;

use super::catalog::english_templates;

/// Each placeholder's name and the text it stood for.
pub(crate) type Captures = Vec<(&'static str, String)>;

/// An English template split into literal text and the placeholders between it:
/// `literals[0] :names[0] literals[1] … :names[n-1] literals[n]`.
struct Pattern {
    rule: &'static str,
    literals: Vec<&'static str>,
    names: Vec<&'static str>,
}

impl Pattern {
    fn new(rule: &'static str, template: &'static str) -> Self {
        let mut literals = Vec::new();
        let mut names = Vec::new();
        let mut literal_start = 0;
        let mut rest = 0;
        while let Some(at) = template[rest..].find(':') {
            let name_start = rest + at + 1;
            let len = template[name_start..]
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(template.len() - name_start);
            rest = name_start + len;
            if len > 0 {
                literals.push(&template[literal_start..name_start - 1]);
                names.push(&template[name_start..rest]);
                literal_start = rest;
            }
        }
        literals.push(&template[literal_start..]);
        Self { rule, literals, names }
    }

    fn literal_len(&self) -> usize {
        self.literals.iter().map(|literal| literal.len()).sum()
    }

    fn captures(&self, message: &str) -> Option<Captures> {
        let rest = message.strip_prefix(self.literals[0])?;
        let mut values = Vec::with_capacity(self.names.len());
        capture(&self.literals[1..], rest, &mut values).then(|| {
            self.names
                .iter()
                .zip(values)
                .map(|(name, value)| (*name, value.to_owned()))
                .collect()
        })
    }
}

/// Matches `rest` against `placeholder literal placeholder literal …` with each placeholder taking
/// the shortest non-empty text that lets the remainder match, ending exactly at the message's end.
fn capture<'m>(literals: &[&str], rest: &'m str, values: &mut Vec<&'m str>) -> bool {
    let Some((literal, later)) = literals.split_first() else {
        return rest.is_empty();
    };
    let mut from = rest.chars().next().map_or(rest.len() + 1, char::len_utf8);
    while from <= rest.len() {
        let Some(at) = rest[from..].find(literal) else {
            return false;
        };
        let end = from + at;
        values.push(&rest[..end]);
        if capture(later, &rest[end + literal.len()..], values) {
            return true;
        }
        values.pop();
        from = end + rest[end..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

static PATTERNS: LazyLock<Vec<Pattern>> = LazyLock::new(|| {
    english_templates()
        .iter()
        .map(|(rule, template)| Pattern::new(rule, template))
        .collect()
});

/// The rule whose English template produced `message`, with each placeholder's text. When several
/// templates fit, the one with the most literal text wins.
pub(crate) fn match_message(message: &str) -> Option<(&'static str, Captures)> {
    let mut best: Option<(&Pattern, Captures)> = None;
    for pattern in PATTERNS.iter() {
        if best
            .as_ref()
            .is_some_and(|(found, _)| found.literal_len() >= pattern.literal_len())
        {
            continue;
        }
        if let Some(captures) = pattern.captures(message) {
            best = Some((pattern, captures));
        }
    }
    best.map(|(pattern, captures)| (pattern.rule, captures))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value<'a>(captures: &'a [(&str, String)], name: &str) -> &'a str {
        captures
            .iter()
            .find(|(found, _)| *found == name)
            .map_or("", |(_, value)| value.as_str())
    }

    #[test]
    fn captures_placeholders_between_literals() {
        let (rule, captures) = match_message("The guest count field must be between 1 and 5.").unwrap();
        assert_eq!(rule, "between");
        assert_eq!(value(&captures, "attribute"), "guest count");
        assert_eq!(value(&captures, "min"), "1");
        assert_eq!(value(&captures, "max"), "5");
    }

    #[test]
    fn captures_stay_anchored_to_the_end() {
        let (rule, captures) = match_message("The a field is b field is required.").unwrap();
        assert_eq!(rule, "required");
        assert_eq!(value(&captures, "attribute"), "a field is b");
    }

    #[test]
    fn a_colon_without_a_name_is_literal() {
        let (rule, captures) = match_message("The tags field must start with one of the following: a, b.").unwrap();
        assert_eq!(rule, "starts_with");
        assert_eq!(value(&captures, "values"), "a, b");
    }

    #[test]
    fn the_template_with_the_most_literal_text_wins() {
        let rule = |message| match_message(message).map(|(rule, _)| rule);
        assert_eq!(
            rule("The pin field must be between 4 and 6 digits."),
            Some("digits_between")
        );
        assert_eq!(rule("The pin field must be 4 digits."), Some("digits"));
        assert_eq!(
            rule("The end field must be a date after or equal to start."),
            Some("after_or_equal")
        );
        assert_eq!(rule("The end field must be a date after start."), Some("after"));
    }

    #[test]
    fn templates_without_placeholders_match_exactly() {
        assert_eq!(
            match_message("The password is incorrect."),
            Some(("current_password", Vec::new()))
        );
        assert_eq!(match_message("The password is incorrect. "), None);
        assert_eq!(match_message("Some custom text"), None);
    }
}
