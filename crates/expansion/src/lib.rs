use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fmt::{Display, Formatter};

pub const MAX_TRIGGER_LEN: usize = 64;
pub const MAX_REPLACEMENT_LEN: usize = 1_024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpansionRule {
    pub trigger: String,
    pub replacement: String,
}

impl ExpansionRule {
    pub fn new(
        trigger: impl Into<String>,
        replacement: impl Into<String>,
    ) -> Result<Self, RuleError> {
        let rule = Self {
            trigger: trigger.into(),
            replacement: replacement.into(),
        };
        validate_rule(&rule)?;
        Ok(rule)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleError {
    EmptyTrigger,
    TriggerTooLong,
    UnsupportedTriggerCharacter,
    EmptyReplacement,
    ReplacementTooLong,
    MultilineReplacement,
    DuplicateTrigger,
}

impl Display for RuleError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::EmptyTrigger => "expansion trigger is empty",
            Self::TriggerTooLong => "expansion trigger is too long",
            Self::UnsupportedTriggerCharacter => {
                "expansion trigger contains unsupported characters"
            }
            Self::EmptyReplacement => "expansion replacement is empty",
            Self::ReplacementTooLong => "expansion replacement is too long",
            Self::MultilineReplacement => "expansion replacement must be one line",
            Self::DuplicateTrigger => "expansion trigger is duplicated",
        })
    }
}

impl Error for RuleError {}

fn validate_rule(rule: &ExpansionRule) -> Result<(), RuleError> {
    let trigger_len = rule.trigger.chars().count();
    if trigger_len == 0 {
        return Err(RuleError::EmptyTrigger);
    }
    if trigger_len > MAX_TRIGGER_LEN {
        return Err(RuleError::TriggerTooLong);
    }
    if !rule.trigger.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(RuleError::UnsupportedTriggerCharacter);
    }
    if rule.replacement.trim().is_empty() {
        return Err(RuleError::EmptyReplacement);
    }
    if rule.replacement.chars().count() > MAX_REPLACEMENT_LEN {
        return Err(RuleError::ReplacementTooLong);
    }
    if rule.replacement.contains(['\r', '\n']) {
        return Err(RuleError::MultilineReplacement);
    }
    Ok(())
}

#[derive(Clone, Debug, Default)]
pub struct ExpansionTable {
    rules: HashMap<String, ExpansionRule>,
    prefixes: HashSet<String>,
}

impl ExpansionTable {
    pub fn new(rules: impl IntoIterator<Item = ExpansionRule>) -> Result<Self, RuleError> {
        let mut table = Self::default();
        for rule in rules {
            validate_rule(&rule)?;
            let normalized = normalize(&rule.trigger);
            if table.rules.contains_key(&normalized) {
                return Err(RuleError::DuplicateTrigger);
            }
            for index in 1..=normalized.len() {
                table.prefixes.insert(normalized[..index].to_owned());
            }
            table.rules.insert(normalized, rule);
        }
        Ok(table)
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn has_prefix(&self, candidate: &str) -> bool {
        candidate.is_ascii() && self.prefixes.contains(&normalize(candidate))
    }

    pub fn lookup(&self, token: &str) -> Option<ExpansionMatch> {
        if !token.is_ascii() {
            return None;
        }
        let rule = self.rules.get(&normalize(token))?;
        Some(ExpansionMatch {
            delete_count: token.chars().count(),
            replacement: apply_case(token, &rule.replacement),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryKind {
    Space,
    Enter,
    Tab,
    Punctuation(char),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpansionMatch {
    pub delete_count: usize,
    pub replacement: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoundaryResult {
    ContinueToken,
    NoMatch,
    Expand(ExpansionMatch),
}

#[derive(Clone, Debug, Default)]
pub struct ExpansionSession {
    visible_token: String,
    overflowed: bool,
}

impl ExpansionSession {
    pub fn visible_token(&self) -> &str {
        &self.visible_token
    }

    pub fn observe_character(&mut self, character: char) {
        if self.overflowed {
            return;
        }
        self.visible_token.push(character);
        if self.visible_token.chars().count() > MAX_TRIGGER_LEN {
            self.visible_token.clear();
            self.overflowed = true;
        }
    }

    pub fn observe_edit(&mut self, delete_count: usize, text: &str) {
        if self.overflowed {
            return;
        }
        if !remove_suffix_chars(&mut self.visible_token, delete_count) {
            self.reset();
            return;
        }
        self.visible_token.push_str(text);
        if self.visible_token.chars().count() > MAX_TRIGGER_LEN {
            self.visible_token.clear();
            self.overflowed = true;
        }
    }

    pub fn observe_backspace(&mut self) {
        if !self.overflowed {
            self.visible_token.pop();
        }
    }

    pub fn boundary(&mut self, table: &ExpansionTable, boundary: BoundaryKind) -> BoundaryResult {
        if self.overflowed {
            self.reset();
            self.seed_punctuation(table, boundary);
            return BoundaryResult::NoMatch;
        }

        if let BoundaryKind::Punctuation(character) = boundary {
            let mut candidate = self.visible_token.clone();
            candidate.push(character);
            if table.has_prefix(&candidate) {
                self.observe_character(character);
                return BoundaryResult::ContinueToken;
            }
        }

        let expansion = table.lookup(&self.visible_token);
        self.reset();
        self.seed_punctuation(table, boundary);
        expansion.map_or(BoundaryResult::NoMatch, BoundaryResult::Expand)
    }

    pub fn reset(&mut self) {
        self.visible_token.clear();
        self.overflowed = false;
    }

    fn seed_punctuation(&mut self, table: &ExpansionTable, boundary: BoundaryKind) {
        if let BoundaryKind::Punctuation(character) = boundary {
            let seed = character.to_string();
            if table.has_prefix(&seed) {
                self.observe_character(character);
            }
        }
    }
}

fn normalize(value: &str) -> String {
    value.to_ascii_lowercase()
}

fn remove_suffix_chars(value: &mut String, count: usize) -> bool {
    if count == 0 {
        return true;
    }
    let Some(index) = value
        .char_indices()
        .rev()
        .nth(count - 1)
        .map(|(index, _)| index)
    else {
        return false;
    };
    value.truncate(index);
    true
}

fn apply_case(trigger: &str, replacement: &str) -> String {
    let letters = trigger
        .chars()
        .filter(char::is_ascii_alphabetic)
        .collect::<Vec<_>>();
    if !letters.is_empty()
        && letters
            .iter()
            .all(|character| character.is_ascii_uppercase())
    {
        replacement.to_uppercase()
    } else if letters
        .first()
        .is_some_and(|character| character.is_ascii_uppercase())
        && letters
            .iter()
            .skip(1)
            .all(|character| character.is_ascii_lowercase())
    {
        let mut characters = replacement.chars();
        characters.next().map_or_else(String::new, |first| {
            first.to_uppercase().chain(characters).collect()
        })
    } else {
        replacement.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rules: &[(&str, &str)]) -> ExpansionTable {
        ExpansionTable::new(
            rules
                .iter()
                .map(|(trigger, replacement)| ExpansionRule::new(*trigger, *replacement).unwrap()),
        )
        .unwrap()
    }

    #[test]
    fn cases_matches_whole_visible_token_and_preserves_case_and_punctuation_can_continue_a_trigger_or_finish_the_previous_one()
     {
        matches_whole_visible_token_and_preserves_case();
        punctuation_can_continue_a_trigger_or_finish_the_previous_one();
    }

    fn matches_whole_visible_token_and_preserves_case() {
        let table = table(&[("dc", "được"), ("f1", "Formula One"), ("k", "không")]);
        assert_eq!(table.lookup("149dc"), None);
        assert_eq!(table.lookup("149k"), None);
        assert_eq!(table.lookup("name@example.com"), None);
        assert_eq!(table.lookup("f1").unwrap().replacement, "Formula One");
        assert_eq!(table.lookup("dc").unwrap().replacement, "được");
        assert_eq!(table.lookup("Dc").unwrap().replacement, "Được");
        assert_eq!(table.lookup("DC").unwrap().replacement, "ĐƯỢC");
        assert_eq!(table.lookup("dC").unwrap().replacement, "được");
    }

    fn punctuation_can_continue_a_trigger_or_finish_the_previous_one() {
        let table = table(&[("btw", "by the way"), ("#hcm", "Hồ Chí Minh"), ("->", "→")]);
        let mut session = ExpansionSession::default();
        assert_eq!(
            session.boundary(&table, BoundaryKind::Punctuation('#')),
            BoundaryResult::ContinueToken
        );
        for character in "hcm".chars() {
            session.observe_character(character);
        }
        let result = session.boundary(&table, BoundaryKind::Punctuation(','));
        assert_eq!(
            result,
            BoundaryResult::Expand(ExpansionMatch {
                delete_count: 4,
                replacement: "Hồ Chí Minh".to_owned(),
            })
        );

        assert_eq!(
            session.boundary(&table, BoundaryKind::Punctuation('-')),
            BoundaryResult::ContinueToken
        );
        assert_eq!(
            session.boundary(&table, BoundaryKind::Punctuation('>')),
            BoundaryResult::ContinueToken
        );
        assert!(matches!(
            session.boundary(&table, BoundaryKind::Space),
            BoundaryResult::Expand(_)
        ));
    }

    #[test]
    fn cases_visible_edits_drive_matching_instead_of_raw_keys_and_backspace_and_overflow_never_create_suffix_matches()
     {
        visible_edits_drive_matching_instead_of_raw_keys();
        backspace_and_overflow_never_create_suffix_matches();
    }

    fn visible_edits_drive_matching_instead_of_raw_keys() {
        let table = table(&[("as", "shortcut")]);
        let mut session = ExpansionSession::default();
        session.observe_character('a');
        session.observe_edit(1, "á");
        assert_eq!(session.visible_token(), "á");
        assert_eq!(
            session.boundary(&table, BoundaryKind::Space),
            BoundaryResult::NoMatch
        );
    }

    fn backspace_and_overflow_never_create_suffix_matches() {
        let table = table(&[("k", "không")]);
        let mut session = ExpansionSession::default();
        for character in "ka".chars() {
            session.observe_character(character);
        }
        session.observe_backspace();
        assert!(matches!(
            session.boundary(&table, BoundaryKind::Space),
            BoundaryResult::Expand(_)
        ));

        for _ in 0..=MAX_TRIGGER_LEN {
            session.observe_character('a');
        }
        session.observe_backspace();
        session.observe_character('k');
        assert_eq!(
            session.boundary(&table, BoundaryKind::Space),
            BoundaryResult::NoMatch
        );
    }

    #[test]
    fn rejects_invalid_and_duplicate_rules() {
        assert_eq!(
            ExpansionRule::new("two words", "x"),
            Err(RuleError::UnsupportedTriggerCharacter)
        );
        assert_eq!(
            ExpansionRule::new("ok", "a\nb"),
            Err(RuleError::MultilineReplacement)
        );
        let duplicate = ExpansionTable::new([
            ExpansionRule::new("dc", "được").unwrap(),
            ExpansionRule::new("DC", "duplicate").unwrap(),
        ]);
        assert!(matches!(duplicate, Err(RuleError::DuplicateTrigger)));
    }
}
