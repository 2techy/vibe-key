//! Settings state and effects hosted by a single Reactor component.

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::panic::Location;
use std::rc::Rc;
use std::sync::Arc;

use reactor::{Callback, Component, ComponentContext, View, ViewContext, WindowTheme};
use vibekey_settings::{AppSettings, SettingsSnapshot};

use crate::settings_edit::SettingsView;
use crate::{native::window_config, shell};

pub(crate) type SetState<T> = Callback<T>;
type Mutation = Box<dyn FnOnce()>;
type Slots = HashMap<&'static Location<'static>, Rc<dyn Any>>;

#[derive(Clone)]
pub(crate) struct Updater<T>(Callback<Box<dyn FnOnce(T) -> T>>);

impl<T: 'static> Updater<T> {
    pub(crate) fn call(&self, reducer: impl FnOnce(T) -> T + 'static) {
        self.0.call(Box::new(reducer));
    }
}

#[derive(Clone)]
pub(crate) struct SettingsUpdater(pub(crate) Updater<SettingsView>);

impl SettingsUpdater {
    pub(crate) fn call(&self, edit: impl Fn(AppSettings) -> AppSettings + Send + Sync + 'static) {
        self.0.call(move |mut view| {
            view.edit(Arc::new(edit), crate::effects::queue_settings_edit);
            view
        });
    }
}

#[derive(Default)]
struct State {
    shell: Slots,
    page: Slots,
    active: Option<usize>,
}

impl State {
    fn select_page(&mut self, key: usize) {
        if self.active.replace(key) != Some(key) {
            self.page.clear();
        }
    }
}

#[derive(Default)]
pub(crate) struct SettingsWindow(RefCell<State>);

impl Component for SettingsWindow {
    type Input = (SettingsSnapshot, bool);
    type Message = Mutation;

    fn create(_: &Self::Input, context: &ComponentContext<Self>) -> Self {
        // Reactor runs this once on the owning dispatcher after creating the HWND.
        if !context.run_window(|window| {
            crate::effects::polish_main_window(window);
            Box::new(|| {})
        }) {
            eprintln!("Could not schedule Settings window initialization");
        }
        Self::default()
    }

    fn update(&mut self, mutation: Mutation, _: &ComponentContext<Self>) {
        mutation();
    }

    fn view(&self, input: &Self::Input, context: &mut ViewContext<Self>) -> View {
        context.window_title(shell::WINDOW_TITLE);
        let mut state = self.0.borrow_mut();
        let mut cx = RenderCx {
            context,
            state: &mut state,
            in_page: false,
            theme: WindowTheme::System,
        };
        let view = shell::app_shell(&mut cx, &input.0, input.1);
        cx.context.window_visuals(window_config::visuals(cx.theme));
        view
    }
}

pub(crate) struct RenderCx<'a> {
    context: &'a mut ViewContext<SettingsWindow>,
    state: &'a mut State,
    in_page: bool,
    theme: WindowTheme,
}

impl RenderCx<'_> {
    pub(crate) fn set_theme(&mut self, theme: WindowTheme) {
        self.theme = theme;
    }

    pub(crate) fn page(&mut self, key: usize) {
        self.state.select_page(key);
        self.in_page = true;
    }

    // Each state declaration has a stable call site. The page scope is discarded
    // on navigation so delayed callbacks cannot edit a newly mounted page.
    #[track_caller]
    pub(crate) fn use_reducer<T: Clone + 'static>(&mut self, initial: T) -> (T, Updater<T>) {
        let slots = if self.in_page {
            &mut self.state.page
        } else {
            &mut self.state.shell
        };
        let slot = slots
            .entry(Location::caller())
            .or_insert_with(|| Rc::new(RefCell::new(initial.clone())));
        let cell = slot.clone().downcast::<RefCell<T>>().unwrap_or_else(|_| {
            let replacement = Rc::new(RefCell::new(initial));
            *slot = replacement.clone();
            replacement
        });
        let snapshot = cell.borrow().clone();
        let weak = Rc::downgrade(&cell);
        let update = self
            .context
            .callback(move |reduce: Box<dyn FnOnce(T) -> T>| {
                let weak = weak.clone();
                Box::new(move || {
                    if let Some(cell) = weak.upgrade() {
                        let previous = cell.borrow().clone();
                        cell.replace(reduce(previous));
                    }
                }) as Mutation
            });
        (snapshot, Updater(update))
    }

    #[track_caller]
    pub(crate) fn use_state<T: Clone + 'static>(&mut self, initial: T) -> (T, SetState<T>) {
        let (snapshot, update) = self.use_reducer(initial);
        (
            snapshot,
            Callback::new(move |value| update.call(move |_| value)),
        )
    }

    #[track_caller]
    pub(crate) fn use_effect<D: PartialEq + 'static>(
        &mut self,
        dependency: D,
        run: impl FnOnce() + 'static,
    ) {
        self.context
            .use_effect(Location::caller().to_string(), dependency, move || {
                run();
                None
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_expires_page_callbacks_but_keeps_shell_state() {
        let mut state = State::default();
        state.select_page(1);
        let key = Location::caller();
        let draft = Rc::new(RefCell::new(String::from("draft")));
        let pending = Rc::downgrade(&draft);
        state.page.insert(key, draft);
        state.shell.insert(key, Rc::new(RefCell::new(true)));

        state.select_page(1);
        assert!(pending.upgrade().is_some());
        state.select_page(2);
        state.select_page(1);
        assert!(pending.upgrade().is_none());
        assert!(state.shell.contains_key(key));
    }
}
