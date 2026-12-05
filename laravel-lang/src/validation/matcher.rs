//! Recognizes the framework's English validation messages and recovers their placeholder values.

use std::sync::LazyLock;

use regex::Regex;

use super::catalog::english_templates;

/// Each placeholder's name and the text it stood for.
pub(crate) type Captures = Vec<(&'static str, String)>;

/// Longer messages are kept as they are: no framework message is near this long, and a field key
/// a client chose shouldn't cost much to look at.
const MAX_MESSAGE_LEN: usize = 4 * 1024;

/// An English template as an anchored pattern: its literal text, with a lazy `(.+?)` group for each
/// placeholder. The `regex` crate matches in linear time.
struct Pattern {
    rule: &'static str,
    regex: Regex,
    names: Vec<&'static str>,
    literal_len: usize,
}

impl Pattern {
    fn new(rule: &'static str, template: &'static str) -> Option<Self> {
        let mut pattern = String::from("(?s)^");
        let mut names = Vec::new();
        let mut literal_len = 0;
        let mut literal_start = 0;
        let mut rest = 0;
        while let Some(at) = template[rest..].find(':') {
            let name_start = rest + at + 1;
            let len = template[name_start..]
                .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .unwrap_or(template.len() - name_start);
            rest = name_start + len;
            if len > 0 {
                let literal = &template[literal_start..name_start - 1];
                literal_len += literal.len();
                pattern.push_str(&regex::escape(literal));
                pattern.push_str("(.+?)");
                names.push(&template[name_start..rest]);
                literal_start = rest;
            }
        }
        let literal = &template[literal_start..];
        literal_len += literal.len();
        pattern.push_str(&regex::escape(literal));
        pattern.push('$');
        Some(Self {
            rule,
            regex: Regex::new(&pattern).ok()?,
            names,
            literal_len,
        })
    }

    fn captures(&self, message: &str) -> Option<Captures> {
        let found = self.regex.captures(message)?;
        Some(
            self.names
                .iter()
                .zip(found.iter().skip(1))
                .map(|(name, value)| (*name, value.map_or_else(String::new, |value| value.as_str().to_owned())))
                .collect(),
        )
    }
}

static PATTERNS: LazyLock<Vec<Pattern>> = LazyLock::new(|| {
    english_templates()
        .iter()
        .filter_map(|(rule, template)| Pattern::new(rule, template))
        .collect()
});

/// The rule whose English template produced `message`, with each placeholder's text. When several
/// templates fit, the one with the most literal text wins.
pub(crate) fn match_message(message: &str) -> Option<(&'static str, Captures)> {
    if message.len() > MAX_MESSAGE_LEN {
        return None;
    }
    match_any(message)
}

fn match_any(message: &str) -> Option<(&'static str, Captures)> {
    let mut best: Option<(&Pattern, Captures)> = None;
    for pattern in PATTERNS.iter() {
        if best
            .as_ref()
            .is_some_and(|(found, _)| found.literal_len >= pattern.literal_len)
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

    /// A message that fits several placeholders many ways, as a client's map key could make one.
    fn crafted() -> String {
        let mut message = String::from("The x");
        message.push_str(&" field must be between ".repeat(1_500));
        message.push_str(&" and ".repeat(6_000));
        message.push_str(" field is required.");
        message
    }

    #[test]
    fn crafted_messages_match_in_linear_time() {
        let message = crafted();
        assert!(message.len() > 60_000);

        let started = std::time::Instant::now();
        let (rule, captures) = match_any(&message).unwrap();
        assert!(
            started.elapsed() < std::time::Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(rule, "between");
        assert_eq!(value(&captures, "attribute"), "x");
        assert!(value(&captures, "max").ends_with(" field is required"));
        eprintln!("crafted {} bytes matched in {:?}", message.len(), started.elapsed());
    }

    #[test]
    fn overlong_messages_stay_as_they_are() {
        let started = std::time::Instant::now();
        assert_eq!(match_message(&crafted()), None);
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
    }
}
