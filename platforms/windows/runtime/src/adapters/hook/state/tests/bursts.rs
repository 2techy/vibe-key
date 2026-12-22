//! Stress and timing coverage without installing global hooks.
use super::*;
use crate::adapters::hook::latency;

#[derive(Default)]
struct SimulatedSink {
    native: SendInputSink,
    events: usize,
}

impl InputSink for SimulatedSink {
    fn send(&mut self, inputs: &[PlannedInput]) -> usize {
        let sent = self
            .native
            .send_with(inputs, |native| std::hint::black_box(native).len());
        self.events += sent;
        sent
    }
}

fn type_burst_word(state: &mut HookState<SimulatedSink>, keys: &str) {
    for key in keys.bytes() {
        for transition in [KeyTransition::Down, KeyTransition::Up] {
            latency::measure_hook(|| state.handle_key_event(u32::from(key), transition));
        }
    }
}

#[test]
fn latency_samples_follow_replacement_batches_only() {
    use OutputProfile::{Chromium, Default};
    let mut state = test_state(SimulatedSink::default());
    for (profile, exe, keys, expected, events) in [
        (Chromium, "chrome.exe", "AF", "à", 8),
        (Default, "Code.exe", "AF", "à", 4),
        (Chromium, "chrome.exe", "UOW", "ươ", 12),
        (Default, "Code.exe", "UOW", "ươ", 8),
    ] {
        state.reset_for_foreground(profile, Some(exe.into()));
        let mut report = Vec::new();
        let (_, written) = latency::profile_to(&mut report, || {
            for _ in 0..512 {
                state.session.adapter_mut().sink.events = 0;
                type_burst_word(&mut state, keys);
                assert_eq!(state.session.composing_text(), expected);
                type_burst_word(&mut state, " ");
                assert_eq!(state.session.adapter().sink.events, events, "{exe} {keys}");
            }
        });
        written.unwrap();
        let csv = String::from_utf8(report).unwrap();
        assert!(csv.contains("hook_to_send_complete,512,"));
        println!("Simulated {profile:?} {keys} (no Windows input):\n{csv}");
    }
}

#[test]
fn deterministic_key_burst_survives_repeats_backspace_and_foreground_reset() {
    use KeyTransition::{Down, Up};
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_BACK;
    let mut state = test_state(FakeSink::default());
    let a = u32::from(b'A');
    let f = u32::from(b'F');
    for i in 0..1024 {
        state.session.adapter_mut().sink.received.clear();
        for (key, transition, suppress) in [
            (a, Down, false),
            (a, Up, false),
            (f, Down, true),
            (f, Up, true),
            (u32::from(VK_BACK.0), Down, false),
            (u32::from(VK_BACK.0), Up, false),
            // An auto-repeat has no intervening key-up.
            (a, Down, false),
            (a, Down, true),
            (a, Up, true),
        ] {
            assert_eq!(
                state.handle_key_event(key, transition).suppress,
                suppress,
                "burst {i}, key {key}, {transition:?}"
            );
        }
        assert_eq!(state.session.composing_text(), "â");
        assert_eq!(state.session.adapter().sink.calls, (i + 1) * 2);
        let inserted: Vec<_> = state
            .session
            .adapter()
            .sink
            .received
            .iter()
            .filter_map(|event| match event {
                PlannedInput::Unicode {
                    unit,
                    key_up: false,
                } => Some(*unit),
                _ => None,
            })
            .collect();
        assert_eq!(inserted, ['à' as u16, 'â' as u16]);
        let next = if i % 2 == 0 {
            "other.exe"
        } else {
            "editor.exe"
        };
        state.reset_for_foreground(OutputProfile::Default, Some(next.into()));
        assert_eq!(state.session.composing_text(), "");
    }
}
