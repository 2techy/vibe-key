//! Small constructors for the visual patterns shared by settings pages.
use reactor::{
    Border, Button, CheckBox, ContentDialog, ContentDialogExt, Grid, IntoViews, Orientation,
    ScrollViewer, StackPanel, Symbol, SymbolIcon, TextBlock, TextBox, View,
};

pub(crate) fn empty() -> View {
    Grid::new().into()
}

pub(crate) fn dialog(dialog: ContentDialog) -> View {
    Grid::new().content_dialog(dialog)
}

pub(crate) fn grid(children: impl IntoViews) -> Grid {
    Grid::new().children(children)
}

pub(crate) fn hstack(children: impl IntoViews) -> StackPanel {
    vstack(children).orientation(Orientation::Horizontal)
}

pub(crate) fn vstack(children: impl IntoViews) -> StackPanel {
    StackPanel::new().children(children)
}

pub(crate) fn border(content: impl Into<View>) -> Border {
    Border::new().content(content)
}

pub(crate) fn scroll_viewer(content: impl Into<View>) -> ScrollViewer {
    ScrollViewer::new().content(content)
}

pub(crate) fn button(content: impl Into<View>) -> Button {
    Button::new().content(content)
}

pub(crate) fn text_block(text: impl AsRef<str>) -> TextBlock {
    TextBlock::new().text(text.as_ref())
}

pub(crate) fn text_box(text: impl Into<std::rc::Rc<str>>) -> TextBox {
    TextBox::new().text(text.into())
}

pub(crate) fn check_box(checked: bool) -> CheckBox {
    CheckBox::new().is_checked(checked)
}

pub(crate) fn icon_button(label: &str, symbol: Symbol) -> Button {
    let icon = SymbolIcon::new().symbol(symbol);
    if label.is_empty() {
        button(icon)
    } else {
        button(hstack((icon, text_block(label))).spacing(8.0))
    }
}
