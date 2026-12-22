//! Windows keyboard, hotkey, suppression, and native-delivery adapter.

use std::{
    convert::TryFrom,
    time::{Duration, Instant},
};

use vibekey_composition::{EngineError, InputMethod};
use vibekey_diagnostics::{
    CompatibilityContext, ContextResetReason, DiagnosticDomain, DiagnosticEvent,
    DiagnosticInputMethod, DiagnosticInputMode, DiagnosticOperation, DiagnosticOutputProfile,
    DiagnosticState, DiagnosticsRecorder,
};
use vibekey_input::{ContextInvalidation, Input, InputConfig, InputPipeline};
use vibekey_ipc::{
    CompatibilityHealth, CompatibilityHooks, CompatibilityInjectionState, CompatibilitySnapshot,
};
use vibekey_settings::{AppProfile, HotkeyConfig, LanguageMode, find_app_profile};

use crate::{
    RuntimeConfig,
    adapters::hook::{HookAdapter, HookDelivery},
    hotkey::{ExecutionPolicy, HotkeyAction, HotkeyChord, HotkeyManager, HotkeyObservation},
    injection::{InjectionResult, InputSink, OutputProfile, SendInputSink},
    keyboard::{KeyEvent, KeyTransition, KeyboardState, TypingAction},
    recorder::{RecordingObservation, ShortcutRecordingState},
};

/// Independent decisions returned from the latency-sensitive keyboard path.
///
/// Deferred actions are posted after the hook returns. Keyed shortcuts own
/// their main-key transition; modifier-only shortcuts remain pass-through.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct KeyboardHookDecision {
    pub(super) suppress: bool,
    pub(super) action: Option<HotkeyAction>,
    pub(super) recording_result: Option<crate::ShortcutRecordingResult>,
}

const ROUTINE_RESET_DIAGNOSTIC_INTERVAL: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Default)]
struct ResetDiagnosticPolicy {
    last_mouse: Option<Instant>,
    last_navigation: Option<Instant>,
}

impl ResetDiagnosticPolicy {
    fn should_record(&mut self, reason: ContextResetReason) -> bool {
        self.should_record_at(reason, Instant::now())
    }

    fn should_record_at(&mut self, reason: ContextResetReason, now: Instant) -> bool {
        match reason {
            ContextResetReason::Mouse => {
                Self::allow_after(&mut self.last_mouse, now, ROUTINE_RESET_DIAGNOSTIC_INTERVAL)
            }
            ContextResetReason::Navigation => Self::allow_after(
                &mut self.last_navigation,
                now,
                ROUTINE_RESET_DIAGNOSTIC_INTERVAL,
            ),
            // Compatibility profile events already identify foreground changes.
            ContextResetReason::ForegroundChanged => false,
            ContextResetReason::SessionChanged
            | ContextResetReason::SettingsChanged
            | ContextResetReason::InputModeChanged
            | ContextResetReason::PartialOutput
            | ContextResetReason::RuntimeShutdown => true,
        }
    }

    fn allow_after(last: &mut Option<Instant>, now: Instant, interval: Duration) -> bool {
        if last.is_some_and(|previous| now.duration_since(previous) < interval) {
            return false;
        }
        *last = Some(now);
        true
    }
}

/// Owns Windows input state and drives the shared input pipeline.
pub(super) struct RuntimeState<S: InputSink = SendInputSink> {
    session: InputPipeline<HookAdapter<S>>,
    keyboard: KeyboardState,
    hotkeys: HotkeyManager,
    shortcut_recorder: ShortcutRecordingState,
    suppressed: [bool; 256],
    recorder: DiagnosticsRecorder,
    reset_diagnostics: ResetDiagnosticPolicy,
    compatibility: CompatibilityContext,
    last_injection: CompatibilityInjectionState,
    base_config: RuntimeConfig,
    active_executable: Option<String>,
    transient_language_override: Option<LanguageMode>,
}

/// Platform state used to initialize the resident runtime session.
pub(super) struct RuntimeInitialization {
    /// Whether Caps Lock is active when hooks begin processing input.
    pub(super) caps_lock: bool,
    /// Native output profile selected for the initial foreground window.
    pub(super) output_profile: OutputProfile,
    /// Input method loaded from the validated runtime configuration.
    pub(super) input_method: InputMethod,
    /// Global runtime configuration used for profile resolution.
    pub(super) base_config: RuntimeConfig,
    /// Executable basename of the initial foreground window.
    pub(super) active_executable: Option<String>,
}

impl RuntimeState<SendInputSink> {
    pub(super) fn new(
        config: InputConfig,
        initialization: RuntimeInitialization,
    ) -> Result<Self, EngineError> {
        let session = InputPipeline::with_adapter(
            config,
            HookAdapter::new(initialization.output_profile, SendInputSink::default()),
        )?;
        let mut hotkeys = HotkeyManager::new();
        register_production_hotkeys(&mut hotkeys, &initialization.base_config.hotkeys);

        let compatibility = CompatibilityContext {
            input_mode: diagnostic_input_mode(session.language_mode()),
            input_method: diagnostic_input_method(initialization.input_method),
            output_profile: diagnostic_output_profile(initialization.output_profile),
            ..CompatibilityContext::default()
        };
        Ok(Self {
            session,
            keyboard: KeyboardState::new(initialization.caps_lock),
            hotkeys,
            shortcut_recorder: ShortcutRecordingState::default(),
            suppressed: [false; 256],
            recorder: DiagnosticsRecorder::disabled(),
            reset_diagnostics: ResetDiagnosticPolicy::default(),
            compatibility,
            last_injection: CompatibilityInjectionState::Unknown,
            base_config: initialization.base_config,
            active_executable: initialization.active_executable,
            transient_language_override: None,
        })
    }
}

impl<S: InputSink> RuntimeState<S> {
    /// Drops state derived from physical events when a hook callback could not
    /// acquire the runtime lock and therefore may have missed a transition.
    pub(super) fn recover_after_lost_event(&mut self, keyboard: KeyboardState) {
        self.cancel_shortcut_recording();
        self.keyboard = keyboard;
        self.suppressed = [false; 256];
        self.hotkeys.reset_all();
        self.invalidate(ContextInvalidation::Navigation);
    }

    /// Observes one physical key event and returns suppress/hotkey decisions.
    pub(super) fn handle_key_event(
        &mut self,
        vk_code: u32,
        transition: KeyTransition,
    ) -> KeyboardHookDecision {
        let key_index = usize::try_from(vk_code).ok().filter(|index| *index < 256);
        let event = KeyEvent::new(vk_code, transition);

        if self.shortcut_recorder.is_active() {
            return self.handle_recording_event(event, key_index);
        }

        if self.take_suppressed_key_up(transition, key_index) {
            self.keyboard.observe(event);
            self.hotkeys.release_suppressed_key(vk_code);
            return KeyboardHookDecision {
                suppress: true,
                action: None,
                recording_result: None,
            };
        }

        self.keyboard.observe(event);

        match self.hotkeys.observe(&self.keyboard, event) {
            HotkeyObservation::InlinePrefix => KeyboardHookDecision::default(),
            HotkeyObservation::Activated {
                action,
                policy: ExecutionPolicy::Inline,
                suppress,
            } => self.handle_inline_hotkey(event, action, suppress),
            HotkeyObservation::Activated {
                action,
                policy: ExecutionPolicy::Deferred,
                suppress,
            } => {
                self.remember_suppressed_key_down(vk_code, transition, suppress);
                KeyboardHookDecision {
                    suppress,
                    action: Some(action),
                    recording_result: None,
                }
            }
            HotkeyObservation::None => {
                let typing_action = self.keyboard.classify(event);
                let suppress = self.handle_typing_action(event, typing_action);
                KeyboardHookDecision {
                    suppress,
                    action: None,
                    recording_result: None,
                }
            }
        }
    }

    fn handle_recording_event(
        &mut self,
        event: KeyEvent,
        key_index: Option<usize>,
    ) -> KeyboardHookDecision {
        self.keyboard.observe(event);
        match event.transition {
            KeyTransition::Down => {
                self.remember_suppressed_key_down(event.vk_code, event.transition, true);
            }
            KeyTransition::Up => self.clear_suppressed_key(key_index),
        }

        let recording_result = match self.shortcut_recorder.observe(event) {
            RecordingObservation::Capturing => None,
            RecordingObservation::Completed(binding) => {
                Some(crate::ShortcutRecordingResult::Completed(binding))
            }
            RecordingObservation::Cancelled => Some(crate::ShortcutRecordingResult::Cancelled),
        };

        KeyboardHookDecision {
            suppress: true,
            action: None,
            recording_result,
        }
    }

    fn take_suppressed_key_up(
        &mut self,
        transition: KeyTransition,
        key_index: Option<usize>,
    ) -> bool {
        if transition != KeyTransition::Up {
            return false;
        }
        let Some(index) = key_index else {
            return false;
        };
        if !self.suppressed[index] {
            return false;
        }

        self.suppressed[index] = false;
        true
    }

    fn handle_typing_action(&mut self, event: KeyEvent, action: TypingAction) -> bool {
        let delivery = match action {
            TypingAction::PassThrough => return false,
            TypingAction::ResetContext => {
                self.invalidate(ContextInvalidation::Navigation);
                return false;
            }
            // Numpad digits remain literal even in VNI. The Windows
            // translator reserves TopRowDigit for composition-eligible digits.
            TypingAction::Character(character) if character.is_ascii_digit() => {
                self.session.observe_literal(character)
            }
            TypingAction::Character(character) | TypingAction::TopRowDigit(character) => {
                self.session.process(Input::Character(character))
            }
            TypingAction::Backspace => self.session.process(Input::Backspace),
            TypingAction::Boundary(boundary) => self.session.process(Input::Boundary(boundary)),
        };
        self.finish_delivery(event, delivery, true)
    }

    fn handle_inline_hotkey(
        &mut self,
        event: KeyEvent,
        action: HotkeyAction,
        suppress: bool,
    ) -> KeyboardHookDecision {
        let delivery = match action {
            HotkeyAction::RestoreRaw => self.session.try_restore_raw(),
            HotkeyAction::SwitchInputMode | HotkeyAction::OpenSettings => None,
        };
        let Some(delivery) = delivery else {
            let typing_action = self.keyboard.classify(event);
            let suppress = self.handle_typing_action(event, typing_action);
            return KeyboardHookDecision {
                suppress,
                action: None,
                recording_result: None,
            };
        };
        KeyboardHookDecision {
            suppress: self.finish_delivery(event, delivery, suppress),
            action: None,
            recording_result: None,
        }
    }

    pub(super) fn start_shortcut_recording(&mut self) {
        self.hotkeys.reset_all();
        self.shortcut_recorder.start();
    }

    pub(super) fn cancel_shortcut_recording(&mut self) {
        if self.shortcut_recorder.cancel() {
            crate::ipc::post_shortcut_recording_result(crate::ShortcutRecordingResult::Cancelled);
        }
    }

    pub(super) fn invalidate(&mut self, reason: ContextInvalidation) {
        if matches!(
            reason,
            ContextInvalidation::Foreground
                | ContextInvalidation::Session
                | ContextInvalidation::Configuration
                | ContextInvalidation::Shutdown
        ) {
            self.cancel_shortcut_recording();
        }
        self.record_reset(diagnostic_reset_reason(reason));
        self.session.invalidate(reason);
    }

    /// Discards physical and logical input state after a desktop session transition.
    pub(super) fn reset_for_session_change(&mut self, caps_lock: bool) {
        self.cancel_shortcut_recording();
        self.keyboard = KeyboardState::new(caps_lock);
        self.suppressed = [false; 256];
        self.hotkeys.reset_all();
        self.invalidate(ContextInvalidation::Session);
    }

    /// Clears logical state and refreshes Windows foreground-specific output policy.
    pub(super) fn reset_for_foreground(
        &mut self,
        output_profile: OutputProfile,
        executable: Option<String>,
    ) {
        self.cancel_shortcut_recording();
        self.suppressed = [false; 256];
        let normalized = executable.map(|value| value.to_ascii_lowercase());
        let unchanged = self.active_executable == normalized
            && self.session.adapter().output_profile == output_profile
            && self.transient_language_override.is_none();

        if unchanged {
            self.hotkeys.reset_all();
            self.invalidate(ContextInvalidation::Foreground);
            return;
        }

        self.session.adapter_mut().output_profile = output_profile;
        self.compatibility.output_profile = diagnostic_output_profile(output_profile);
        self.transient_language_override = None;
        self.active_executable = normalized;
        let config = self
            .base_config
            .session_config_with_profile(self.find_active_profile());
        let _ = self.session.reconfigure(config);
        self.hotkeys.reset_all();
        self.record_reset(ContextResetReason::ForegroundChanged);
    }

    /// Replaces foreground metadata and records a changed compatibility profile.
    pub(super) fn update_compatibility(
        &mut self,
        mut compatibility: CompatibilityContext,
        output_profile: OutputProfile,
    ) {
        compatibility.input_mode = diagnostic_input_mode(self.effective_language_mode());
        compatibility.input_method = self.compatibility.input_method;
        let changed = compatibility != self.compatibility;
        self.session.adapter_mut().output_profile = output_profile;
        self.compatibility = compatibility.clone();
        if changed {
            self.recorder.record(
                DiagnosticEvent::new(
                    DiagnosticDomain::Compatibility,
                    DiagnosticOperation::SelectProfile,
                    DiagnosticState::Succeeded,
                )
                .with_compatibility(compatibility),
            );
        }
    }

    /// Builds the privacy-safe compatibility state published across processes.
    pub(super) fn compatibility_snapshot(&self, updated_at_unix_ms: u64) -> CompatibilitySnapshot {
        let health = match self.last_injection {
            CompatibilityInjectionState::Partial | CompatibilityInjectionState::Failed => {
                CompatibilityHealth::Degraded
            }
            CompatibilityInjectionState::Unknown | CompatibilityInjectionState::Succeeded => {
                CompatibilityHealth::Ready
            }
        };
        CompatibilitySnapshot {
            health,
            hooks: CompatibilityHooks {
                keyboard: true,
                mouse: true,
                foreground: true,
            },
            last_injection: self.last_injection,
            context: Some(self.compatibility.clone()),
            updated_at_unix_ms,
        }
    }

    pub(super) fn language_mode(&self) -> LanguageMode {
        self.session.language_mode()
    }

    pub(super) fn effective_language_mode(&self) -> LanguageMode {
        self.transient_language_override
            .unwrap_or_else(|| self.language_mode())
    }

    pub(super) fn has_active_profile(&self) -> bool {
        self.find_active_profile().is_some()
    }

    pub(super) fn toggle_transient_language(&mut self) {
        let language_mode = super::settings_worker::opposite_mode(self.effective_language_mode());
        self.transient_language_override = Some(language_mode);
        self.apply_language_mode(language_mode);
    }

    /// Updates the global Vietnamese/English mode used by future foreground resets.
    pub(super) fn set_global_language_mode(&mut self, language_mode: LanguageMode) {
        self.base_config.language_mode = language_mode;
        let effective = self
            .transient_language_override
            .or_else(|| {
                self.find_active_profile()
                    .and_then(|profile| profile.language_mode)
            })
            .unwrap_or(language_mode);
        if effective != self.session.language_mode() {
            self.apply_language_mode(effective);
        }
    }

    /// Updates the active session mode and resets logical state.
    fn apply_language_mode(&mut self, language_mode: LanguageMode) {
        self.session.set_language_mode(language_mode);
        self.compatibility.input_mode = diagnostic_input_mode(language_mode);
        self.recorder.record(
            DiagnosticEvent::new(
                DiagnosticDomain::Runtime,
                DiagnosticOperation::ResetContext,
                DiagnosticState::Succeeded,
            )
            .with_reset_reason(ContextResetReason::InputModeChanged),
        );
    }

    /// Replaces domain, hotkey, and expansion settings from a reloaded config.
    pub(super) fn apply_config(&mut self, config: &RuntimeConfig) -> Result<(), EngineError> {
        let profile = self.find_profile(&config.profiles);
        self.session
            .reconfigure(config.session_config_with_profile(profile))?;
        self.cancel_shortcut_recording();
        self.base_config = config.clone();
        self.transient_language_override = None;
        self.compatibility.input_mode = diagnostic_input_mode(self.session.language_mode());
        self.compatibility.input_method =
            diagnostic_input_method(config.engine_config.input_method);
        self.recorder.record(
            DiagnosticEvent::new(
                DiagnosticDomain::Runtime,
                DiagnosticOperation::ResetContext,
                DiagnosticState::Succeeded,
            )
            .with_reset_reason(ContextResetReason::SettingsChanged),
        );
        register_production_hotkeys(&mut self.hotkeys, &config.hotkeys);
        Ok(())
    }

    fn find_active_profile(&self) -> Option<&AppProfile> {
        self.find_profile(&self.base_config.profiles)
    }

    fn find_profile<'a>(&self, profiles: &'a [AppProfile]) -> Option<&'a AppProfile> {
        self.active_executable
            .as_deref()
            .and_then(|executable| find_app_profile(profiles, executable))
    }

    fn record_reset(&mut self, reason: ContextResetReason) {
        if !self.reset_diagnostics.should_record(reason) {
            return;
        }
        self.recorder.record(
            DiagnosticEvent::new(
                DiagnosticDomain::Runtime,
                DiagnosticOperation::ResetContext,
                DiagnosticState::Succeeded,
            )
            .with_reset_reason(reason),
        );
    }

    /// Replaces the non-blocking recorder after diagnostic consent changes.
    pub(super) fn set_diagnostics_recorder(&mut self, recorder: DiagnosticsRecorder) {
        if self.recorder.is_enabled() != recorder.is_enabled() {
            self.reset_diagnostics = ResetDiagnosticPolicy::default();
        }
        self.recorder = recorder;
    }

    pub(super) fn diagnostics_recorder(&self) -> DiagnosticsRecorder {
        self.recorder.clone()
    }

    /// Records a privacy-reviewed event through the currently consented recorder.
    pub(super) fn record_diagnostic(&self, event: DiagnosticEvent) {
        self.recorder.record(event);
    }

    /// Returns whether compatibility identity may be collected for diagnostics.
    pub(super) fn diagnostics_enabled(&self) -> bool {
        self.recorder.is_enabled()
    }

    fn finish_delivery(
        &mut self,
        event: KeyEvent,
        delivery: Option<HookDelivery>,
        can_suppress: bool,
    ) -> bool {
        let Some(HookDelivery { result, suppress }) = delivery else {
            return false;
        };

        let injection_state = match result {
            InjectionResult::Succeeded => CompatibilityInjectionState::Succeeded,
            InjectionResult::Partial => CompatibilityInjectionState::Partial,
            InjectionResult::Failed => CompatibilityInjectionState::Failed,
        };
        let state_changed = injection_state != self.last_injection;
        if result != InjectionResult::Succeeded || state_changed {
            self.record_delivery(result);
        }
        if state_changed {
            self.last_injection = injection_state;
            super::hooks::post_runtime_message(super::RUNTIME_COMPATIBILITY_CHANGED);
        }
        if result != InjectionResult::Succeeded {
            self.record_reset(ContextResetReason::PartialOutput);
        }
        let suppress = can_suppress && suppress;
        self.remember_suppressed_key_down(event.vk_code, event.transition, suppress);
        suppress
    }

    fn record_delivery(&self, result: InjectionResult) {
        if !self.recorder.is_enabled() {
            return;
        }
        let state = match result {
            InjectionResult::Succeeded => DiagnosticState::Succeeded,
            InjectionResult::Partial => DiagnosticState::Partial,
            InjectionResult::Failed => DiagnosticState::Failed,
        };
        self.recorder.record(
            DiagnosticEvent::new(
                DiagnosticDomain::Output,
                DiagnosticOperation::Deliver,
                state,
            )
            .with_compatibility(self.compatibility.clone()),
        );
    }

    fn remember_suppressed_key_down(
        &mut self,
        vk_code: u32,
        transition: KeyTransition,
        suppress_current: bool,
    ) {
        if !suppress_current || transition != KeyTransition::Down {
            return;
        }
        let Ok(index) = usize::try_from(vk_code) else {
            return;
        };
        if let Some(suppressed) = self.suppressed.get_mut(index) {
            *suppressed = true;
        }
    }

    fn clear_suppressed_key(&mut self, key_index: Option<usize>) {
        if let Some(index) = key_index {
            self.suppressed[index] = false;
        }
    }
}

fn register_production_hotkeys(manager: &mut HotkeyManager, hotkeys: &HotkeyConfig) {
    for (action, binding) in [
        (HotkeyAction::SwitchInputMode, hotkeys.switch_language),
        (HotkeyAction::OpenSettings, hotkeys.open_settings),
        (HotkeyAction::RestoreRaw, hotkeys.restore_raw),
    ] {
        manager.register(action, HotkeyChord::from_binding(binding));
    }
}

/// Maps the language mode into its diagnostics representation.
pub(super) const fn diagnostic_input_mode(value: LanguageMode) -> DiagnosticInputMode {
    match value {
        LanguageMode::Vietnamese => DiagnosticInputMode::Vietnamese,
        LanguageMode::English => DiagnosticInputMode::English,
    }
}

/// Maps the input method into its diagnostics representation.
pub(super) const fn diagnostic_input_method(value: InputMethod) -> DiagnosticInputMethod {
    match value {
        InputMethod::Telex => DiagnosticInputMethod::Telex,
        InputMethod::SimpleTelex => DiagnosticInputMethod::SimpleTelex,
        InputMethod::Vni => DiagnosticInputMethod::Vni,
    }
}

const fn diagnostic_output_profile(value: OutputProfile) -> DiagnosticOutputProfile {
    match value {
        OutputProfile::Default => DiagnosticOutputProfile::Default,
        OutputProfile::Chromium => DiagnosticOutputProfile::Chromium,
    }
}

const fn diagnostic_reset_reason(value: ContextInvalidation) -> ContextResetReason {
    match value {
        ContextInvalidation::Navigation => ContextResetReason::Navigation,
        ContextInvalidation::Mouse => ContextResetReason::Mouse,
        ContextInvalidation::Foreground => ContextResetReason::ForegroundChanged,
        ContextInvalidation::Session => ContextResetReason::SessionChanged,
        ContextInvalidation::Configuration => ContextResetReason::SettingsChanged,
        ContextInvalidation::InputMode => ContextResetReason::InputModeChanged,
        ContextInvalidation::PartialOutput => ContextResetReason::PartialOutput,
        ContextInvalidation::Shutdown => ContextResetReason::RuntimeShutdown,
    }
}

#[cfg(test)]
mod tests {
    mod bursts;
    mod live;

    use super::*;
    use crate::injection::PlannedInput;
    use vibekey_composition::{EngineConfig, InputMethod, TonePlacement};
    use vibekey_expansion::{ExpansionRule, ExpansionTable};
    use vibekey_settings::ShortcutBinding;
    use windows::Win32::{
        UI::Input::KeyboardAndMouse::VK_ESCAPE, UI::Input::KeyboardAndMouse::VK_LCONTROL,
        UI::Input::KeyboardAndMouse::VK_LMENU, UI::Input::KeyboardAndMouse::VK_LSHIFT,
        UI::Input::KeyboardAndMouse::VK_LWIN, UI::Input::KeyboardAndMouse::VK_RCONTROL,
        UI::Input::KeyboardAndMouse::VK_RETURN,
    };

    #[derive(Default)]
    struct FakeSink {
        sent: Option<usize>,
        received: Vec<PlannedInput>,
        calls: usize,
    }

    impl InputSink for FakeSink {
        fn send(&mut self, inputs: &[PlannedInput]) -> usize {
            self.calls += 1;
            self.received.extend_from_slice(inputs);
            self.sent.unwrap_or(inputs.len())
        }
    }

    fn test_state<S: InputSink>(sink: S) -> RuntimeState<S> {
        let config = InputConfig {
            language_mode: LanguageMode::Vietnamese,
            engine: EngineConfig::default(),
            auto_capitalize: false,
            smart_restore: false,
            expansion_enabled: true,
            expansion_table: ExpansionTable::new([
                ExpansionRule::new("dc", "được").unwrap(),
                ExpansionRule::new("as", "shortcut").unwrap(),
            ])
            .unwrap(),
        };
        let session =
            InputPipeline::with_adapter(config, HookAdapter::new(OutputProfile::Default, sink))
                .unwrap();
        RuntimeState {
            session,
            keyboard: KeyboardState::new(false),
            hotkeys: HotkeyManager::new(),
            shortcut_recorder: ShortcutRecordingState::default(),
            suppressed: [false; 256],
            recorder: DiagnosticsRecorder::disabled(),
            reset_diagnostics: ResetDiagnosticPolicy::default(),
            compatibility: CompatibilityContext::default(),
            last_injection: CompatibilityInjectionState::Unknown,
            base_config: RuntimeConfig::default(),
            active_executable: None,
            transient_language_override: None,
        }
    }

    fn shortcut(value: &str) -> ShortcutBinding {
        ShortcutBinding::parse(value).unwrap()
    }

    #[test]
    fn lost_hook_transition_clears_text_recording_and_suppression() {
        let mut state = test_state(FakeSink::default());
        let key = u32::from(b'A');
        state.handle_key_event(key, KeyTransition::Down);
        state.suppressed[key as usize] = true;
        state.start_shortcut_recording();
        state.recover_after_lost_event(KeyboardState::new(false));
        assert_eq!(state.session.composing_text(), "");
        assert!(!state.shortcut_recorder.is_active());
        assert!(!state.handle_key_event(key, KeyTransition::Up).suppress);
    }

    #[test]
    fn recovered_modifiers_keep_ctrl_a_out_of_composition_and_restore_caps_lock() {
        let mut state = test_state(FakeSink::default());
        state
            .keyboard
            .observe(KeyEvent::new(u32::from(VK_LCONTROL.0), KeyTransition::Down));
        let control = u32::from(VK_RCONTROL.0);
        let mut recovered = KeyboardState::new(true);
        recovered.observe(KeyEvent::new(control, KeyTransition::Down));
        state.recover_after_lost_event(recovered);

        let key = u32::from(b'A');
        let decision = state.handle_key_event(key, KeyTransition::Down);
        assert!(!decision.suppress);
        assert_eq!(state.session.composing_text(), "");
        state.handle_key_event(key, KeyTransition::Up);
        state.handle_key_event(control, KeyTransition::Up);
        state.handle_key_event(key, KeyTransition::Down);
        assert_eq!(state.session.composing_text(), "A");
    }

    #[test]
    fn recorder_suppresses_successive_chords_without_dispatching_hotkeys() {
        let mut state = test_state(FakeSink::default());
        register_hotkey(
            &mut state,
            HotkeyAction::SwitchInputMode,
            shortcut("Ctrl+Alt+R"),
        );
        state.start_shortcut_recording();
        for _ in 0..2 {
            for key in [u32::from(VK_LCONTROL.0), u32::from(VK_LMENU.0)] {
                let decision = state.handle_key_event(key, KeyTransition::Down);
                assert!(decision.suppress);
                assert_eq!(decision.recording_result, None);
            }
            let completed = state.handle_key_event(u32::from(b'R'), KeyTransition::Down);
            assert_eq!(
                completed.recording_result,
                Some(crate::ShortcutRecordingResult::Completed(shortcut(
                    "Ctrl+Alt+R"
                )))
            );
            assert!(completed.suppress);
            assert_eq!(completed.action, None);

            for key in [
                u32::from(b'R'),
                u32::from(VK_LMENU.0),
                u32::from(VK_LCONTROL.0),
            ] {
                let paired = state.handle_key_event(key, KeyTransition::Up);
                assert!(paired.suppress);
                assert_eq!(paired.recording_result, None);
            }
        }
    }

    #[test]
    fn recorder_completes_modifier_only_and_suppresses_remaining_releases() {
        let mut state = test_state(FakeSink::default());
        state.start_shortcut_recording();
        state.handle_key_event(u32::from(VK_LCONTROL.0), KeyTransition::Down);
        state.handle_key_event(u32::from(VK_LWIN.0), KeyTransition::Down);

        let completed = state.handle_key_event(u32::from(VK_LWIN.0), KeyTransition::Up);
        assert_eq!(
            completed.recording_result,
            Some(crate::ShortcutRecordingResult::Completed(shortcut(
                "Ctrl+Win"
            )))
        );
        assert!(
            state
                .handle_key_event(u32::from(VK_LCONTROL.0), KeyTransition::Up)
                .suppress
        );
    }

    #[test]
    fn recorder_cancels_at_runtime_context_boundaries() {
        let mut state = test_state(FakeSink::default());

        state.start_shortcut_recording();
        state.reset_for_foreground(OutputProfile::Default, Some("new.exe".into()));
        assert!(!state.shortcut_recorder.is_active());

        state.start_shortcut_recording();
        state.reset_for_session_change(false);
        assert!(!state.shortcut_recorder.is_active());

        state.start_shortcut_recording();
        state.apply_config(&RuntimeConfig::default()).unwrap();
        assert!(!state.shortcut_recorder.is_active());

        state.start_shortcut_recording();
        state.invalidate(ContextInvalidation::Shutdown);
        assert!(!state.shortcut_recorder.is_active());
    }

    fn register_hotkey(
        state: &mut RuntimeState<FakeSink>,
        action: HotkeyAction,
        binding: ShortcutBinding,
    ) {
        state
            .hotkeys
            .register(action, HotkeyChord::from_binding(binding));
    }

    #[test]
    fn cases_diagnostics_recorder_can_be_disabled_at_reload_boundary_and_keyed_switch_hotkey_is_suppressed()
     {
        diagnostics_recorder_can_be_disabled_at_reload_boundary();
        keyed_switch_hotkey_is_suppressed();
    }

    fn diagnostics_recorder_can_be_disabled_at_reload_boundary() {
        let mut state = test_state(FakeSink::default());
        state.set_diagnostics_recorder(DiagnosticsRecorder::disabled());
        assert!(!state.diagnostics_enabled());
    }

    #[test]
    fn routine_reset_diagnostics_are_rate_limited_without_hiding_actionable_resets() {
        let mut policy = ResetDiagnosticPolicy::default();
        let started = Instant::now();

        for reason in [ContextResetReason::Mouse, ContextResetReason::Navigation] {
            assert!(policy.should_record_at(reason, started));
            assert!(!policy.should_record_at(reason, started + Duration::from_secs(299)));
            assert!(policy.should_record_at(reason, started + Duration::from_secs(300)));
        }
        assert!(!policy.should_record_at(ContextResetReason::ForegroundChanged, started));
        for reason in [
            ContextResetReason::SessionChanged,
            ContextResetReason::SettingsChanged,
            ContextResetReason::InputModeChanged,
            ContextResetReason::PartialOutput,
            ContextResetReason::RuntimeShutdown,
        ] {
            assert!(policy.should_record_at(reason, started));
            assert!(policy.should_record_at(reason, started));
        }
    }

    fn keyed_switch_hotkey_is_suppressed() {
        let mut state = test_state(FakeSink::default());
        register_hotkey(
            &mut state,
            HotkeyAction::SwitchInputMode,
            shortcut("Ctrl+Alt+V"),
        );

        state.handle_key_event(u32::from(VK_LCONTROL.0), KeyTransition::Down);
        state.handle_key_event(u32::from(VK_LMENU.0), KeyTransition::Down);
        let decision = state.handle_key_event(u32::from(b'V'), KeyTransition::Down);

        assert_eq!(
            (decision.suppress, decision.action),
            (true, Some(HotkeyAction::SwitchInputMode))
        );
        assert!(
            state
                .handle_key_event(u32::from(b'V'), KeyTransition::Up)
                .suppress
        );
        assert_eq!(
            state
                .handle_key_event(u32::from(b'V'), KeyTransition::Down)
                .action,
            Some(HotkeyAction::SwitchInputMode)
        );
    }

    #[test]
    fn inline_modifier_prefix_preserves_composition_until_restore_raw_matches() {
        let mut state = test_state(FakeSink::default());
        register_hotkey(&mut state, HotkeyAction::RestoreRaw, shortcut("Ctrl+Alt+R"));
        for key in b"AS" {
            state.handle_key_event(u32::from(*key), KeyTransition::Down);
            state.handle_key_event(u32::from(*key), KeyTransition::Up);
        }
        assert_prefix_preserves_composition(&mut state, VK_LCONTROL.0);
        assert_prefix_preserves_composition(&mut state, VK_LMENU.0);

        let restore = state.handle_key_event(u32::from(b'R'), KeyTransition::Down);
        assert_eq!(
            (
                restore.suppress,
                restore.action,
                state.session.composing_text()
            ),
            (true, None, String::new())
        );
        assert!(state.session.adapter().sink.received.iter().any(|input| {
            matches!(input, PlannedInput::Unicode { unit, key_up: false } if *unit == 's' as u16)
        }));
    }

    fn assert_prefix_preserves_composition(state: &mut RuntimeState<FakeSink>, key: u16) {
        let before = state.session.composing_text();
        let decision = state.handle_key_event(u32::from(key), KeyTransition::Down);
        assert_eq!(
            (decision.suppress, state.session.composing_text()),
            (false, before)
        );
    }

    #[test]
    fn layout_switch_release_closes_a_preserved_inline_prefix() {
        for (modifier, binding) in [(VK_LCONTROL, "Ctrl+Shift+R"), (VK_LMENU, "Alt+Shift+R")] {
            let mut state = test_state(FakeSink::default());
            register_hotkey(&mut state, HotkeyAction::RestoreRaw, shortcut(binding));
            state.handle_key_event(u32::from(b'A'), KeyTransition::Down);
            assert_prefix_preserves_composition(&mut state, modifier.0);
            assert_prefix_preserves_composition(&mut state, VK_LSHIFT.0);
            assert_eq!(state.session.composing_text(), "a");
            assert!(
                !state
                    .handle_key_event(u32::from(VK_LSHIFT.0), KeyTransition::Up)
                    .suppress
            );
            assert_eq!(state.session.composing_text(), "");
        }
    }

    #[test]
    fn non_matching_key_after_inline_prefix_resets_composition_normally() {
        let mut state = test_state(FakeSink::default());
        register_hotkey(&mut state, HotkeyAction::RestoreRaw, shortcut("Ctrl+Alt+R"));
        state.handle_key_event(u32::from(b'A'), KeyTransition::Down);
        state.handle_key_event(u32::from(b'A'), KeyTransition::Up);

        state.handle_key_event(u32::from(VK_LCONTROL.0), KeyTransition::Down);
        assert_eq!(state.session.composing_text(), "a");
        let decision = state.handle_key_event(u32::from(b'C'), KeyTransition::Down);

        assert!(!decision.suppress);
        assert_eq!(decision.action, None);
        assert_eq!(state.session.composing_text(), "");
    }

    #[test]
    fn open_settings_is_deferred_and_keyed_chord_is_suppressed() {
        let mut state = test_state(FakeSink::default());
        register_hotkey(
            &mut state,
            HotkeyAction::OpenSettings,
            shortcut("Ctrl+Alt+V"),
        );
        state.handle_key_event(u32::from(VK_LCONTROL.0), KeyTransition::Down);
        state.handle_key_event(u32::from(VK_LMENU.0), KeyTransition::Down);

        let decision = state.handle_key_event(u32::from(b'V'), KeyTransition::Down);

        assert!(decision.suppress);
        assert_eq!(decision.action, Some(HotkeyAction::OpenSettings));
    }

    #[test]
    fn cases_disabled_hotkey_never_requests_an_action_and_config_reload_replaces_the_hotkey() {
        disabled_hotkey_never_requests_an_action();
        config_reload_replaces_the_hotkey();
    }

    fn disabled_hotkey_never_requests_an_action() {
        let mut state = test_state(FakeSink::default());
        register_hotkey(
            &mut state,
            HotkeyAction::SwitchInputMode,
            ShortcutBinding::Disabled,
        );

        state.handle_key_event(u32::from(VK_LCONTROL.0), KeyTransition::Down);
        state.handle_key_event(u32::from(VK_LSHIFT.0), KeyTransition::Down);
        let decision = state.handle_key_event(u32::from(VK_LSHIFT.0), KeyTransition::Up);

        assert_eq!(decision.action, None);
    }

    fn config_reload_replaces_the_hotkey() {
        let mut state = test_state(FakeSink::default());
        let config = RuntimeConfig {
            hotkeys: HotkeyConfig {
                switch_language: shortcut("Alt+Z"),
                ..HotkeyConfig::default()
            },
            ..RuntimeConfig::default()
        };

        state.apply_config(&config).unwrap();
        state.handle_key_event(u32::from(VK_LMENU.0), KeyTransition::Down);
        let decision = state.handle_key_event(u32::from(b'Z'), KeyTransition::Down);

        assert_eq!(decision.action, Some(HotkeyAction::SwitchInputMode));
    }

    #[test]
    fn cases_foreground_reset_clears_an_armed_hotkey_and_changing_language_mode_resets_composition()
    {
        foreground_reset_clears_an_armed_hotkey();
        changing_language_mode_resets_composition();
    }

    fn foreground_reset_clears_an_armed_hotkey() {
        let mut state = test_state(FakeSink::default());
        register_hotkey(
            &mut state,
            HotkeyAction::SwitchInputMode,
            shortcut("Ctrl+Shift"),
        );
        state.handle_key_event(u32::from(VK_LCONTROL.0), KeyTransition::Down);
        state.handle_key_event(u32::from(VK_LSHIFT.0), KeyTransition::Down);

        state.reset_for_foreground(OutputProfile::Chromium, None);
        let decision = state.handle_key_event(u32::from(VK_LSHIFT.0), KeyTransition::Up);

        assert_eq!(decision.action, None);
        assert_eq!(
            state.session.adapter().output_profile,
            OutputProfile::Chromium
        );
    }

    fn changing_language_mode_resets_composition() {
        let mut state = test_state(FakeSink::default());
        for key in b"CHAF" {
            state.handle_key_event(u32::from(*key), KeyTransition::Down);
            state.handle_key_event(u32::from(*key), KeyTransition::Up);
        }
        assert_eq!(state.session.composing_text(), "chà");

        state.set_global_language_mode(LanguageMode::English);

        assert_eq!(state.session.composing_text(), "");
    }

    #[test]
    fn session_reset_discards_physical_and_logical_input_state() {
        let mut state = test_state(FakeSink::default());
        register_hotkey(
            &mut state,
            HotkeyAction::SwitchInputMode,
            shortcut("Ctrl+Shift"),
        );
        state.handle_key_event(u32::from(VK_LCONTROL.0), KeyTransition::Down);
        state.handle_key_event(u32::from(VK_LSHIFT.0), KeyTransition::Down);
        state.handle_key_event(u32::from(b'A'), KeyTransition::Down);
        state.suppressed[b'A' as usize] = true;

        state.reset_for_session_change(true);

        assert!(!state.suppressed[b'A' as usize]);
        assert_eq!(state.session.composing_text(), "");
        let decision = state.handle_key_event(u32::from(b'A'), KeyTransition::Up);
        assert!(!decision.suppress);
        state.handle_key_event(u32::from(b'A'), KeyTransition::Down);
        assert_eq!(state.session.composing_text(), "A");
        let decision = state.handle_key_event(u32::from(VK_LSHIFT.0), KeyTransition::Up);
        assert_eq!(decision.action, None);
    }

    #[test]
    fn profile_state_applies_overrides_and_transient_language_clears_on_foreground_change() {
        let mut state = test_state(FakeSink::default());
        state.active_executable = Some("editor.exe".to_owned());
        let config = RuntimeConfig {
            profiles: vec![AppProfile {
                executable: "  Editor.exe  ".to_owned(),
                executable_path: None,
                language_mode: Some(LanguageMode::English),
                expansion_enabled: Some(false),
                auto_capitalize: Some(true),
            }],
            ..RuntimeConfig::default()
        };

        state.apply_config(&config).unwrap();
        assert!(state.has_active_profile());
        assert_eq!(state.effective_language_mode(), LanguageMode::English);
        assert!(!state.session.config().expansion_enabled);
        assert!(state.session.config().auto_capitalize);

        state.toggle_transient_language();
        assert_eq!(state.effective_language_mode(), LanguageMode::Vietnamese);
        state.reset_for_foreground(OutputProfile::Default, Some("notepad.exe".to_owned()));
        assert!(!state.has_active_profile());
        assert_eq!(state.effective_language_mode(), LanguageMode::Vietnamese);

        state.reset_for_foreground(OutputProfile::Default, Some("editor.exe".to_owned()));
        assert_eq!(state.effective_language_mode(), LanguageMode::English);
    }

    #[test]
    fn transient_profile_language_does_not_replace_the_global_mode() {
        for profile_language_mode in [Some(LanguageMode::Vietnamese), None] {
            let mut state = test_state(FakeSink::default());
            state.active_executable = Some("editor.exe".to_owned());
            state
                .apply_config(&RuntimeConfig {
                    language_mode: LanguageMode::Vietnamese,
                    profiles: vec![AppProfile {
                        executable: "editor.exe".to_owned(),
                        executable_path: None,
                        language_mode: profile_language_mode,
                        expansion_enabled: Some(false),
                        auto_capitalize: None,
                    }],
                    ..RuntimeConfig::default()
                })
                .unwrap();

            state.toggle_transient_language();
            assert_eq!(state.effective_language_mode(), LanguageMode::English);
            assert_eq!(state.base_config.language_mode, LanguageMode::Vietnamese);

            state.reset_for_foreground(OutputProfile::Default, Some("notepad.exe".to_owned()));
            assert!(!state.has_active_profile());
            assert_eq!(state.effective_language_mode(), LanguageMode::Vietnamese);
        }
    }

    #[test]
    fn compatibility_update_preserves_transient_input_state() {
        let mut state = test_state(FakeSink::default());
        state.active_executable = Some("editor.exe".to_owned());
        state
            .apply_config(&RuntimeConfig {
                language_mode: LanguageMode::English,
                profiles: vec![AppProfile {
                    executable: "editor.exe".to_owned(),
                    executable_path: None,
                    language_mode: Some(LanguageMode::English),
                    expansion_enabled: None,
                    auto_capitalize: None,
                }],
                ..RuntimeConfig::default()
            })
            .unwrap();
        state.toggle_transient_language();
        state.handle_key_event(u32::from(b'A'), KeyTransition::Down);
        state.handle_key_event(u32::from(b'A'), KeyTransition::Up);
        state.suppressed[b'B' as usize] = true;

        state.update_compatibility(CompatibilityContext::default(), OutputProfile::Default);

        assert_eq!(
            state.transient_language_override,
            Some(LanguageMode::Vietnamese)
        );
        assert_eq!(state.session.composing_text(), "a");
        assert!(state.suppressed[b'B' as usize]);
    }

    #[test]
    fn cases_transformed_key_down_and_matching_key_up_are_suppressed_and_restore_raw_shortcut_injects_raw_text()
     {
        transformed_key_down_and_matching_key_up_are_suppressed();
        restore_raw_shortcut_injects_raw_text();
    }

    fn transformed_key_down_and_matching_key_up_are_suppressed() {
        let mut state = test_state(FakeSink::default());
        assert!(
            !state
                .handle_key_event(u32::from(b'A'), KeyTransition::Down)
                .suppress
        );
        assert!(
            !state
                .handle_key_event(u32::from(b'A'), KeyTransition::Up)
                .suppress
        );
        assert!(
            state
                .handle_key_event(u32::from(b'A'), KeyTransition::Down)
                .suppress
        );
        assert!(
            state
                .handle_key_event(u32::from(b'A'), KeyTransition::Up)
                .suppress
        );
        assert!(
            !state
                .handle_key_event(u32::from(b'A'), KeyTransition::Up)
                .suppress
        );
    }

    fn restore_raw_shortcut_injects_raw_text() {
        let mut state = test_state(FakeSink::default());
        state
            .apply_config(&RuntimeConfig {
                hotkeys: HotkeyConfig {
                    restore_raw: shortcut("Escape"),
                    ..HotkeyConfig::default()
                },
                ..RuntimeConfig::default()
            })
            .unwrap();
        for key in b"AS" {
            state.handle_key_event(u32::from(*key), KeyTransition::Down);
            state.handle_key_event(u32::from(*key), KeyTransition::Up);
        }
        state.session.adapter_mut().sink.received.clear();

        let key_down = state.handle_key_event(u32::from(VK_ESCAPE.0), KeyTransition::Down);
        let key_up = state.handle_key_event(u32::from(VK_ESCAPE.0), KeyTransition::Up);

        assert!(key_down.suppress);
        assert!(key_up.suppress);
        assert!(
            state
                .session
                .adapter()
                .sink
                .received
                .contains(&PlannedInput::Backspace { key_up: false })
        );
        for character in ['a', 's'] {
            assert!(
                state
                    .session
                    .adapter()
                    .sink
                    .received
                    .contains(&PlannedInput::Unicode {
                        unit: character as u16,
                        key_up: false,
                    })
            );
        }
        assert_eq!(state.session.composing_text(), "");
    }

    #[test]
    fn cases_restore_raw_shortcut_passes_when_nothing_can_be_restored_and_auto_capitalization_suppresses_lowercase_key_and_injects_uppercase_text()
     {
        restore_raw_shortcut_passes_when_nothing_can_be_restored();
        auto_capitalization_suppresses_lowercase_key_and_injects_uppercase_text();
    }

    fn restore_raw_shortcut_passes_when_nothing_can_be_restored() {
        let mut state = test_state(FakeSink::default());
        state
            .apply_config(&RuntimeConfig {
                hotkeys: HotkeyConfig {
                    restore_raw: shortcut("Escape"),
                    ..HotkeyConfig::default()
                },
                ..RuntimeConfig::default()
            })
            .unwrap();

        assert!(
            !state
                .handle_key_event(u32::from(VK_ESCAPE.0), KeyTransition::Down)
                .suppress
        );
        assert!(
            !state
                .handle_key_event(u32::from(VK_ESCAPE.0), KeyTransition::Up)
                .suppress
        );
        assert!(state.session.adapter().sink.received.is_empty());
    }

    fn auto_capitalization_suppresses_lowercase_key_and_injects_uppercase_text() {
        let mut state = test_state(FakeSink::default());
        state
            .apply_config(&RuntimeConfig {
                auto_capitalize: true,
                ..RuntimeConfig::default()
            })
            .unwrap();

        assert!(
            !state
                .handle_key_event(u32::from(VK_RETURN.0), KeyTransition::Down)
                .suppress
        );
        let key_down = state.handle_key_event(u32::from(b'B'), KeyTransition::Down);
        let key_up = state.handle_key_event(u32::from(b'B'), KeyTransition::Up);

        assert!(key_down.suppress);
        assert!(key_up.suppress);
        assert!(state.session.adapter().sink.received.iter().any(|input| {
            matches!(input, PlannedInput::Unicode { unit, key_up: false } if *unit == 'B' as u16)
        }));
    }

    #[test]
    fn ime_suppression_and_incomplete_delivery_preserve_key_pairing() {
        ime_suppression_still_works_with_a_hotkey_matcher();
        incomplete_delivery_resets_state_and_keeps_key_suppression_paired();
    }

    fn ime_suppression_still_works_with_a_hotkey_matcher() {
        let mut state = test_state(FakeSink::default());
        register_hotkey(
            &mut state,
            HotkeyAction::SwitchInputMode,
            shortcut("Ctrl+Shift"),
        );

        assert!(
            !state
                .handle_key_event(u32::from(b'A'), KeyTransition::Down)
                .suppress
        );
        state.handle_key_event(u32::from(b'A'), KeyTransition::Up);
        assert!(
            state
                .handle_key_event(u32::from(b'A'), KeyTransition::Down)
                .suppress
        );
    }

    fn incomplete_delivery_resets_state_and_keeps_key_suppression_paired() {
        for (delivered, expected_state) in [
            (0, CompatibilityInjectionState::Failed),
            (1, CompatibilityInjectionState::Partial),
        ] {
            let mut state = test_state(FakeSink {
                sent: Some(delivered),
                ..FakeSink::default()
            });
            state.handle_key_event(u32::from(b'A'), KeyTransition::Down);
            state.handle_key_event(u32::from(b'A'), KeyTransition::Up);
            assert!(
                state
                    .handle_key_event(u32::from(b'A'), KeyTransition::Down)
                    .suppress
            );
            assert_eq!(state.last_injection, expected_state);
            assert_eq!(state.session.composing_text(), "");
            assert_eq!(state.session.visible_token(), "");
            assert!(
                state
                    .handle_key_event(u32::from(b'A'), KeyTransition::Up)
                    .suppress
            );
            assert!(
                !state
                    .handle_key_event(u32::from(b'A'), KeyTransition::Up)
                    .suppress
            );
        }
    }

    #[test]
    fn rejected_delivery_preserves_boundary_and_restore_key_policy() {
        for (keys, trigger, suppress) in [
            (b"DC", u32::from(b' '), false),
            (b"AS", u32::from(VK_ESCAPE.0), true),
        ] {
            let mut state = test_state(FakeSink::default());
            register_hotkey(&mut state, HotkeyAction::RestoreRaw, shortcut("Escape"));
            for &key in keys {
                state.handle_key_event(u32::from(key), KeyTransition::Down);
                state.handle_key_event(u32::from(key), KeyTransition::Up);
            }
            let sink = &mut state.session.adapter_mut().sink;
            let calls = sink.calls;
            sink.sent = Some(0);

            let down = state.handle_key_event(trigger, KeyTransition::Down);
            let up = state.handle_key_event(trigger, KeyTransition::Up);

            assert_eq!((down.suppress, up.suppress), (suppress, suppress));
            assert_eq!(
                (state.session.adapter().sink.calls, state.last_injection),
                (calls + 1, CompatibilityInjectionState::Failed)
            );
            assert_eq!(
                (
                    state.session.composing_text().as_str(),
                    state.session.visible_token()
                ),
                ("", "")
            );
        }
    }

    #[test]
    fn cases_uninterrupted_editor_input_keeps_composing_context_and_expansion_matches_visible_text_in_both_language_modes()
     {
        uninterrupted_editor_input_keeps_composing_context();
        expansion_matches_visible_text_in_both_language_modes();
    }

    fn uninterrupted_editor_input_keeps_composing_context() {
        let mut state = test_state(FakeSink::default());
        for key in b"AAS" {
            let _ = state.handle_key_event(u32::from(*key), KeyTransition::Down);
            let _ = state.handle_key_event(u32::from(*key), KeyTransition::Up);
        }

        assert_eq!(state.session.composing_text(), "ấ");
    }

    fn expansion_matches_visible_text_in_both_language_modes() {
        let mut state = test_state(FakeSink::default());
        for key in b"DC" {
            let _ = state.handle_key_event(u32::from(*key), KeyTransition::Down);
            let _ = state.handle_key_event(u32::from(*key), KeyTransition::Up);
        }
        assert!(!state.handle_key_event(0x20, KeyTransition::Down).suppress);
        assert!(state.session.adapter().sink.received.iter().any(|input| {
            matches!(input, PlannedInput::Unicode { unit, key_up: false } if *unit == 'đ' as u16)
        }));

        state.session.adapter_mut().sink.received.clear();
        state.set_global_language_mode(LanguageMode::English);
        for key in b"AS" {
            let _ = state.handle_key_event(u32::from(*key), KeyTransition::Down);
            let _ = state.handle_key_event(u32::from(*key), KeyTransition::Up);
        }
        assert!(!state.handle_key_event(0x20, KeyTransition::Down).suppress);
        assert!(state.session.adapter().sink.received.iter().any(|input| {
            matches!(input, PlannedInput::Unicode { unit, key_up: false } if *unit == 's' as u16)
        }));
    }

    #[test]
    fn cases_telex_visible_text_takes_priority_over_raw_shortcut_and_vni_uses_only_unshifted_main_row_digits()
     {
        telex_visible_text_takes_priority_over_raw_shortcut();
        vni_uses_only_unshifted_main_row_digits();
    }

    fn telex_visible_text_takes_priority_over_raw_shortcut() {
        let mut state = test_state(FakeSink::default());
        for key in b"AS" {
            let _ = state.handle_key_event(u32::from(*key), KeyTransition::Down);
            let _ = state.handle_key_event(u32::from(*key), KeyTransition::Up);
        }
        state.session.adapter_mut().sink.received.clear();
        assert!(!state.handle_key_event(0x20, KeyTransition::Down).suppress);
        assert!(state.session.adapter().sink.received.is_empty());
    }

    fn vni_uses_only_unshifted_main_row_digits() {
        let mut state = test_state(FakeSink::default());
        state
            .apply_config(&RuntimeConfig {
                engine_config: EngineConfig {
                    input_method: InputMethod::Vni,
                    tone_placement: TonePlacement::Traditional,
                },
                ..RuntimeConfig::default()
            })
            .unwrap();

        assert!(
            !state
                .handle_key_event(u32::from(b'A'), KeyTransition::Down)
                .suppress
        );
        state.handle_key_event(u32::from(b'A'), KeyTransition::Up);
        assert!(
            state
                .handle_key_event(u32::from(b'1'), KeyTransition::Down)
                .suppress
        );
        assert!(state.session.adapter().sink.received.iter().any(|input| {
            matches!(input, PlannedInput::Unicode { unit, key_up: false } if *unit == 'á' as u16)
        }));

        state.session.adapter_mut().sink.received.clear();
        assert!(!state.handle_key_event(0x61, KeyTransition::Down).suppress);
        assert!(state.session.adapter().sink.received.is_empty());
        assert_eq!(state.session.composing_text(), "");

        state.handle_key_event(u32::from(VK_LSHIFT.0), KeyTransition::Down);
        assert!(
            !state
                .handle_key_event(u32::from(b'2'), KeyTransition::Down)
                .suppress
        );
        assert_eq!(state.session.composing_text(), "");
    }

    #[test]
    fn global_language_mode_changes_persist_across_foreground_reset_without_profiles() {
        for (initial, changed) in [
            (LanguageMode::Vietnamese, LanguageMode::English),
            (LanguageMode::English, LanguageMode::Vietnamese),
        ] {
            let mut state = test_state(FakeSink::default());
            state
                .apply_config(&RuntimeConfig {
                    language_mode: initial,
                    ..RuntimeConfig::default()
                })
                .unwrap();

            state.set_global_language_mode(changed);
            assert_eq!(state.base_config.language_mode, changed);
            assert_eq!(state.language_mode(), changed);

            state.reset_for_foreground(OutputProfile::Default, Some("notepad.exe".to_owned()));
            assert_eq!(state.language_mode(), changed);
        }
    }

    #[test]
    fn acknowledging_the_active_mode_preserves_the_next_composition_and_profile_override() {
        let mut state = test_state(FakeSink::default());
        let config = RuntimeConfig {
            language_mode: LanguageMode::English,
            profiles: vec![AppProfile {
                executable: "editor.exe".to_owned(),
                executable_path: None,
                language_mode: Some(LanguageMode::English),
                expansion_enabled: None,
                auto_capitalize: None,
            }],
            ..RuntimeConfig::default()
        };
        state.apply_config(&config).unwrap();
        state.set_global_language_mode(LanguageMode::Vietnamese);
        state.handle_key_event(u32::from(b'A'), KeyTransition::Down);
        state.handle_key_event(u32::from(b'A'), KeyTransition::Up);
        state.set_global_language_mode(LanguageMode::Vietnamese);
        assert_eq!(state.session.composing_text(), "a");

        state.reset_for_foreground(OutputProfile::Default, Some("editor.exe".to_owned()));
        assert_eq!(state.effective_language_mode(), LanguageMode::English);
        state.toggle_transient_language();
        state.handle_key_event(u32::from(b'A'), KeyTransition::Down);
        state.handle_key_event(u32::from(b'A'), KeyTransition::Up);
        state.set_global_language_mode(LanguageMode::English);
        assert_eq!(state.session.composing_text(), "a");
        assert_eq!(state.effective_language_mode(), LanguageMode::Vietnamese);
        assert_eq!(
            state.transient_language_override,
            Some(LanguageMode::Vietnamese)
        );
    }

    #[test]
    fn reset_for_foreground_unchanged_clears_suppressed_keys_and_composition() {
        let mut state = test_state(FakeSink::default());
        state.reset_for_foreground(OutputProfile::Default, Some("editor.exe".to_owned()));

        // Start composing
        let _ = state.handle_key_event(u32::from(b'A'), KeyTransition::Down);
        state.handle_key_event(u32::from(b'A'), KeyTransition::Up);
        state.suppressed[b'A' as usize] = true;

        // Rapid switch to same executable and output profile
        state.reset_for_foreground(OutputProfile::Default, Some("editor.exe".to_owned()));

        assert!(!state.suppressed[b'A' as usize]);
        assert_eq!(state.session.composing_text(), "");
    }

    #[test]
    fn switching_profiles_starts_a_fresh_composition_with_the_new_deletion_plan() {
        let mut state = test_state(FakeSink::default());
        for (profile, executable, deletions) in [
            (OutputProfile::Chromium, "chrome.exe", 2),
            (OutputProfile::Default, "notepad.exe", 1),
        ] {
            state.reset_for_foreground(profile, Some(executable.to_owned()));
            state.session.adapter_mut().sink.received.clear();
            for key in b"AF" {
                state.handle_key_event(u32::from(*key), KeyTransition::Down);
                state.handle_key_event(u32::from(*key), KeyTransition::Up);
            }
            assert_eq!(state.session.composing_text(), "à");
            let count = state
                .session
                .adapter()
                .sink
                .received
                .iter()
                .filter(|event| matches!(event, PlannedInput::Backspace { key_up: false }))
                .count();
            assert_eq!(count, deletions, "{profile:?}");
        }
    }
}
