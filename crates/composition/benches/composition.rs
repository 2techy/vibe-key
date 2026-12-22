//! Composition engine benchmarks.

use std::hint::black_box;

use criterion::{BatchSize, BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use vibekey_composition::{
    Engine, EngineConfig, EngineInput, InputMethod, OutputAction, TonePlacement,
};

const SESSIONS: u64 = 100;
const METHODS: &[InputMethod] = &[
    InputMethod::Telex,
    InputMethod::SimpleTelex,
    InputMethod::Vni,
];

#[derive(Clone, Copy)]
struct Word {
    name: &'static str,
    text: &'static str,
    telex: &'static str,
    vni: &'static str,
}

const DUOC: Word = Word::new("duoc", "được", "dduowcj", "d9u7o7c5");
const WORDS: &[Word] = &[
    Word::new("ascii", "hello", "hello", "hello"),
    Word::new("toi", "tôi", "tooi", "to6i"),
    DUOC,
    Word::new("truong", "trường", "truowngf", "tru7o7ng2"),
    Word::new("nguyen", "nguyễn", "nguyeenx", "nguye64n"),
];

impl Word {
    const fn new(
        name: &'static str,
        text: &'static str,
        telex: &'static str,
        vni: &'static str,
    ) -> Self {
        Self {
            name,
            text,
            telex,
            vni,
        }
    }

    const fn keys(self, method: InputMethod) -> &'static str {
        match method {
            InputMethod::Telex | InputMethod::SimpleTelex => self.telex,
            InputMethod::Vni => self.vni,
        }
    }
}

fn config(method: InputMethod) -> EngineConfig {
    EngineConfig {
        input_method: method,
        tone_placement: TonePlacement::Traditional,
    }
}

fn method_name(method: InputMethod) -> &'static str {
    match method {
        InputMethod::Telex => "telex",
        InputMethod::SimpleTelex => "simple_telex",
        InputMethod::Vni => "vni",
    }
}

fn feed(engine: &mut Engine, keys: &str) {
    for key in keys.chars() {
        black_box(engine.process(EngineInput::Character(key)));
    }
}

fn verify(method: InputMethod, word: Word) {
    let mut engine = Engine::new(config(method)).expect("input method must be supported");
    feed(&mut engine, word.keys(method));
    assert_eq!(engine.composing_text(), word.text, "invalid {}", word.name);
}

fn bench_typing(c: &mut Criterion) {
    let mut group = c.benchmark_group("typing");
    group.sample_size(200);

    for &method in METHODS {
        for &word in WORDS {
            let keys = word.keys(method);
            verify(method, word);
            group.throughput(Throughput::Elements(keys.chars().count() as u64));
            group.bench_function(BenchmarkId::new(method_name(method), word.name), |b| {
                let mut engine =
                    Engine::new(config(method)).expect("input method must be supported");
                b.iter(|| {
                    black_box(engine.process(EngineInput::Reset));
                    feed(&mut engine, black_box(keys));
                });
            });
        }
    }

    group.finish();
}

fn bench_reuse(c: &mut Criterion) {
    let mut group = c.benchmark_group("reuse");
    group.throughput(Throughput::Elements(SESSIONS));

    for &method in METHODS {
        let keys = DUOC.keys(method);
        verify(method, DUOC);
        group.bench_function(BenchmarkId::new(method_name(method), SESSIONS), |b| {
            let mut engine = Engine::new(config(method)).expect("input method must be supported");
            b.iter(|| {
                for _ in 0..SESSIONS {
                    feed(&mut engine, black_box(keys));
                    black_box(engine.process(EngineInput::Reset));
                }
            });
        });
    }

    group.finish();
}

fn bench_backspace(c: &mut Criterion) {
    let mut group = c.benchmark_group("backspace");

    for &method in METHODS {
        verify(method, DUOC);
        let keys = DUOC.keys(method);
        let steps = DUOC.text.chars().count() as u64;
        let mut check = Engine::new(config(method)).unwrap();
        feed(&mut check, keys);
        for remaining in (0..steps).rev() {
            check.process(EngineInput::Backspace);
            assert_eq!(
                check.composing_text().chars().count() as u64,
                remaining,
                "{method:?}"
            );
        }
        assert_eq!(
            check.process(EngineInput::Backspace),
            OutputAction::PassThrough
        );
        group.throughput(Throughput::Elements(steps));
        group.bench_function(BenchmarkId::new(method_name(method), DUOC.name), |b| {
            b.iter_batched_ref(
                || {
                    let mut engine =
                        Engine::new(config(method)).expect("input method must be supported");
                    feed(&mut engine, keys);
                    engine
                },
                |engine| {
                    for _ in 0..steps {
                        black_box(engine.process(EngineInput::Backspace));
                    }
                },
                BatchSize::SmallInput,
            );
        });
        group.throughput(Throughput::Elements(1));
        group.bench_function(BenchmarkId::new(method_name(method), "empty"), |b| {
            b.iter(|| black_box(check.process(EngineInput::Backspace)));
        });
    }

    group.finish();
}

fn bench_long_literals(c: &mut Criterion) {
    let mut group = c.benchmark_group("literal_prefix");
    for length in [8, 16, 24, 32, 33] {
        let keys = "b".repeat(length);
        let mut engine = Engine::new(config(InputMethod::Telex)).unwrap();
        for ch in keys.chars() {
            assert_eq!(
                engine.process(EngineInput::Character(ch)),
                OutputAction::PassThrough
            );
        }
        assert_eq!(
            engine.composing_text(),
            if length == 33 { "" } else { &keys }
        );
        group.throughput(Throughput::Elements(length as u64));
        group.bench_function(BenchmarkId::from_parameter(length), |b| {
            b.iter(|| {
                black_box(engine.process(EngineInput::Reset));
                feed(&mut engine, black_box(&keys));
            });
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_typing,
    bench_reuse,
    bench_backspace,
    bench_long_literals
);
criterion_main!(benches);
