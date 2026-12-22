//! Logical typing through composition, token tracking and expansion.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use vibekey_composition::{EngineConfig, InputMethod};
use vibekey_expansion::{ExpansionRule, ExpansionTable};
use vibekey_input::{BoundaryKind, Input, InputConfig, InputEffect, InputPipeline};

#[path = "../tests/support/direct.rs"]
mod direct;

use direct::DirectAdapter;

fn type_word(session: &mut InputPipeline<DirectAdapter>, keys: &str) {
    for key in keys.chars() {
        black_box(session.process(Input::Character(key)));
    }
}

fn typing(c: &mut Criterion) {
    let mut group = c.benchmark_group("runtime");
    let space = Input::Boundary(BoundaryKind::Space);
    for (name, method, keys, visible, expand) in [
        ("telex", InputMethod::Telex, "dduowcj", "được", false),
        ("vni", InputMethod::Vni, "d9u7o7c5", "được", false),
        ("english", InputMethod::Telex, "hello", "hello", false),
        ("shortcut", InputMethod::Telex, "dc", "dc", true),
    ] {
        for size in [0, 1_000, 10_000, 100_000] {
            let rules = (0..size).map(|i| {
                let trigger = if i == 0 {
                    "dc".to_owned()
                } else {
                    format!("key{i}")
                };
                ExpansionRule::new(trigger, "được").unwrap()
            });
            let mut session = InputPipeline::<DirectAdapter>::new(InputConfig {
                engine: EngineConfig {
                    input_method: method,
                    ..EngineConfig::default()
                },
                expansion_enabled: size > 0,
                expansion_table: ExpansionTable::new(rules).unwrap(),
                ..InputConfig::default()
            })
            .unwrap();
            type_word(&mut session, keys);
            assert_eq!(session.composing_text(), visible);
            let expected = if expand && size > 0 {
                InputEffect::ReplaceSuffix {
                    delete_utf16: 2,
                    insert: "được".into(),
                }
            } else {
                InputEffect::PassThrough
            };
            assert_eq!(session.process(space), expected);
            group.throughput(Throughput::Elements(keys.chars().count() as u64 + 1));
            group.bench_function(BenchmarkId::new(name, size), |b| {
                b.iter(|| {
                    type_word(&mut session, black_box(keys));
                    black_box(session.process(space))
                });
            });
        }
    }
    group.finish();
}

criterion_group!(benches, typing);
criterion_main!(benches);
