use crate::output::OutputAction;

pub(crate) enum EditKind {
    Replace,
    Restore,
}

pub(crate) fn build_character_action(
    before: &str,
    after: &str,
    input: char,
    kind: EditKind,
) -> OutputAction {
    if after
        .strip_prefix(before)
        .is_some_and(|suffix| suffix.chars().eq([input]))
    {
        OutputAction::PassThrough
    } else {
        minimal_edit(before, after, kind)
    }
}

pub(crate) fn build_backspace_action(before: &str, after: &str) -> OutputAction {
    let platform_default = before
        .char_indices()
        .next_back()
        .map_or("", |(index, _)| &before[..index]);

    if after == platform_default {
        OutputAction::PassThrough
    } else {
        minimal_edit(before, after, EditKind::Replace)
    }
}

pub(crate) fn minimal_edit(before: &str, after: &str, kind: EditKind) -> OutputAction {
    let common = before
        .chars()
        .zip(after.chars())
        .take_while(|(left, right)| left == right)
        .count();
    let delete_count = before.chars().count() - common;
    let text = after.chars().skip(common).collect::<String>();

    match kind {
        EditKind::Replace => OutputAction::Replace { delete_count, text },
        EditKind::Restore => OutputAction::Restore { delete_count, text },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cases_replaces_changed_suffix_after_common_prefix_and_handles_full_replacement() {
        replaces_changed_suffix_after_common_prefix();
        handles_full_replacement();
    }

    fn replaces_changed_suffix_after_common_prefix() {
        assert_eq!(
            minimal_edit("hello", "help", EditKind::Replace),
            OutputAction::Replace {
                delete_count: 2,
                text: "p".to_owned(),
            }
        );
    }

    fn handles_full_replacement() {
        assert_eq!(
            minimal_edit("abc", "xyz", EditKind::Replace),
            OutputAction::Replace {
                delete_count: 3,
                text: "xyz".to_owned(),
            }
        );
    }

    #[test]
    fn cases_handles_append_only_changes_and_chooses_restore_variant() {
        handles_append_only_changes();
        chooses_restore_variant();
    }

    fn handles_append_only_changes() {
        assert_eq!(
            minimal_edit("a", "á", EditKind::Replace),
            OutputAction::Replace {
                delete_count: 1,
                text: "á".to_owned(),
            }
        );
        assert_eq!(
            minimal_edit("a", "as", EditKind::Restore),
            OutputAction::Restore {
                delete_count: 0,
                text: "s".to_owned(),
            }
        );
    }

    fn chooses_restore_variant() {
        assert_eq!(
            minimal_edit("â", "aa", EditKind::Restore),
            OutputAction::Restore {
                delete_count: 1,
                text: "aa".to_owned(),
            }
        );
    }

    #[test]
    fn cases_test_build_character_action_and_test_build_backspace_action() {
        test_build_character_action();
        test_build_backspace_action();
    }

    fn test_build_character_action() {
        assert_eq!(
            build_character_action("hello", "helloa", 'a', EditKind::Replace),
            OutputAction::PassThrough
        );
        assert_eq!(
            build_character_action("â", "aa", 'a', EditKind::Restore),
            OutputAction::Restore {
                delete_count: 1,
                text: "aa".to_owned(),
            }
        );
        assert_eq!(
            build_character_action("a", "á", 's', EditKind::Replace),
            OutputAction::Replace {
                delete_count: 1,
                text: "á".to_owned(),
            }
        );
    }

    fn test_build_backspace_action() {
        assert_eq!(
            build_backspace_action("hello", "hell"),
            OutputAction::PassThrough
        );
        assert_eq!(
            build_backspace_action("đường", "đườn"),
            OutputAction::PassThrough
        );
        assert_eq!(
            build_backspace_action("được", "đượ"),
            OutputAction::PassThrough
        );
        assert_eq!(
            build_backspace_action("đá", "da"),
            OutputAction::Replace {
                delete_count: 2,
                text: "da".to_owned(),
            }
        );
    }
}
