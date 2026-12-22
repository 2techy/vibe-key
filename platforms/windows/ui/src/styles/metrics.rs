//! Central layout dimensions for the fixed Settings window.

pub const CARD_RADIUS: f64 = 8.0;
pub const SURFACE_BORDER_THICKNESS: f64 = 1.0;

// App shell
pub const APP_WINDOW_WIDTH: f64 = 960.0;
pub const APP_WINDOW_HEIGHT: f64 = 640.0;
pub const TITLE_BAR_HEIGHT: f64 = 42.0;
pub const TITLE_BAR_ICON_SIZE: f64 = 20.0;
pub const TITLE_BAR_TITLE_SIZE: f64 = 13.0;
pub const TITLE_BAR_CONTENT_GAP: f64 = 13.0;
// WinUI centers TitleBar.Content. Caption buttons take ~138px on the right of
// the fixed 960px window. Size the content lane so its leading edge matches
// NavigationView item icons (~12px inset): 960 - 138 - 2*12 = 798.
// 694 leaves a ~64px inset and lines up with nav labels instead.
pub const TITLE_BAR_CONTENT_WIDTH: f64 = 798.0;
// Keeps navigation labels visible while preserving enough width for setting rows.
pub const NAV_PANE_WIDTH: f64 = 180.0;

// Page layout
pub const PAGE_GUTTER_LEFT: f64 = 24.0;
pub const PAGE_GUTTER_RIGHT: f64 = 24.0;
pub const PAGE_GUTTER_TOP: f64 = 20.0;
pub const PAGE_GUTTER_BOTTOM: f64 = 24.0;
pub const PAGE_HEADER_CONTENT_GAP: f64 = 24.0;
pub const PAGE_GROUP_STACK_GAP: f64 = 20.0;
pub const PAGE_TITLE_SIZE: f64 = 28.0;

// Setting groups and rows
pub const SETTING_GROUP_TITLE_GAP: f64 = 12.0;
pub const SETTING_GROUP_TITLE_SIZE: f64 = 16.0;
pub const SETTING_ROW_PADDING: f64 = 14.0;
pub const SETTING_ROW_PADDING_HORIZONTAL: f64 = 20.0;
pub const SETTING_ROW_ICON_SIZE: f64 = 18.0;
pub const SETTING_ROW_ICON_WIDTH: f64 = 32.0;
pub const SETTING_ROW_ICON_SLOT_WIDTH: f64 = 36.0;
pub const SETTING_ROW_ACTION_MIN_WIDTH: f64 = 280.0;
pub const SETTING_ROW_COLUMN_GAP: f64 = 12.0;
pub const SETTING_ROW_MIN_HEIGHT: f64 = 68.0;
pub const SETTING_ROW_DESCRIPTION_SIZE: f64 = 13.0;
// WinUI Expander reserves an inset before custom Header content and a trailing
// slot for its chevron. Compensate at the shared card boundary so header rows
// align with ordinary section rows in the fixed-width Settings shell.
pub const EXPANDER_HEADER_INSET: f64 = 16.0;
pub const EXPANDER_CHEVRON_SLOT_WIDTH: f64 = 48.0;
pub const EXPANDER_TOGGLE_ACTION_TOP: f64 = 27.0;
pub const EXPANDER_CONTENT_INSET: f64 = 16.0;
pub const EXPANDER_CHILD_MIN_HEIGHT: f64 = 36.0;
pub const EXPANDER_CHILD_VERTICAL_MARGIN: f64 = -9.0;

// Controls
pub const SETTING_CONTROL_WIDTH: f64 = 180.0;
pub const SHORTCUT_DIALOG_CONTENT_WIDTH: f64 = 440.0;
pub const SHORTCUT_DIALOG_PREVIEW_HEIGHT: f64 = 132.0;
pub const SHORTCUT_DIALOG_SECTION_GAP: f64 = 24.0;
pub const SHORTCUT_DIALOG_ACTION_GAP: f64 = 24.0;
pub const SHORTCUT_DIALOG_ACTION_HEIGHT: f64 = 28.0;
pub const SHORTCUT_DIALOG_ACTION_PADDING: f64 = 4.0;
pub const SHORTCUT_KEYCAP_GAP: f64 = 6.0;
pub const SHORTCUT_DIALOG_KEYCAP_GAP: f64 = 12.0;
pub const SHORTCUT_KEYCAP_RADIUS: f64 = 7.0;
pub const SHORTCUT_KEYCAP_TEXT_SIZE: f64 = 14.0;
pub const SHORTCUT_KEYCAP_PADDING: f64 = 8.0;
pub const SHORTCUT_DIALOG_KEYCAP_SIZE: f64 = 56.0;
pub const SHORTCUT_DIALOG_KEYCAP_TEXT_SIZE: f64 = 18.0;
pub const SHORTCUT_WINDOWS_ICON_GAP: f64 = 2.0;
pub const STANDARD_CONTROL_HEIGHT: f64 = 32.0;
pub const INLINE_ACTION_GAP: f64 = 8.0;
pub const TOGGLE_LABEL_GAP: f64 = 12.0;
pub const TOGGLE_SWITCH_WIDTH: f64 = 40.0;
pub const TEXT_EXPANSION_EDITOR_GAP: f64 = 10.0;
pub const TEXT_EXPANSION_DIALOG_WIDTH: f64 = 320.0;
pub const PAGE_SUBTITLE_SIZE: f64 = 14.0;
pub const PAGE_HEADER_TEXT_GAP: f64 = 4.0;
pub const DIVIDER_HEIGHT: f64 = 1.0;
pub const FEEDBACK_DIALOG_WIDTH: f64 = 472.0;
pub const FEEDBACK_CONTENT_GAP: f64 = 16.0;
pub const FEEDBACK_CATEGORY_GAP: f64 = 8.0;
pub const FEEDBACK_CATEGORY_SIZE: f64 = 112.0;
pub const FEEDBACK_EMAIL_BUTTON_HEIGHT: f64 = 44.0;
pub const SUPPORT_ACTION_MIN_WIDTH: f64 = 124.0;

// Compact dashboard surfaces
pub const COMPACT_ROW_MIN_HEIGHT: f64 = 56.0;
pub const COMPACT_ROW_PADDING_VERTICAL: f64 = 10.0;
pub const EMPTY_STATE_PADDING: f64 = 24.0;
