use std::{
    collections::{BTreeSet, HashMap},
    env, fs,
    path::{Path, PathBuf},
};

use serde_yaml::Mapping;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let en_path = manifest_dir.join("locales/en.yaml");
    let vi_path = manifest_dir.join("locales/vi.yaml");

    println!("cargo:rerun-if-changed={}", en_path.display());
    println!("cargo:rerun-if-changed={}", vi_path.display());

    let en = load_ordered_catalog(&en_path);
    let vi = load_catalog_map(&vi_path);

    validate_key_sets(&en, &vi);
    validate_placeholders(&en, &vi);

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let catalog_path = out_dir.join("catalog.rs");
    fs::write(&catalog_path, generate_catalog(&en, &vi)).unwrap();
}

fn load_ordered_catalog(path: &Path) -> Vec<(String, String)> {
    let source = fs::read_to_string(path).unwrap_or_else(|error| {
        panic!("failed to read {}: {error}", path.display());
    });
    let mapping: Mapping = serde_yaml::from_str(&source).unwrap_or_else(|error| {
        panic!("failed to parse {}: {error}", path.display());
    });

    let mut entries = Vec::with_capacity(mapping.len());
    let mut seen = BTreeSet::new();
    for (key, value) in mapping {
        let key = key
            .as_str()
            .unwrap_or_else(|| panic!("{}: catalog keys must be strings", path.display()))
            .to_owned();
        if !seen.insert(key.clone()) {
            panic!("{}: duplicate key `{key}`", path.display());
        }
        let value = value
            .as_str()
            .unwrap_or_else(|| panic!("{}: value for `{key}` must be a string", path.display()))
            .to_owned();
        entries.push((key, value));
    }
    entries
}

fn load_catalog_map(path: &Path) -> HashMap<String, String> {
    load_ordered_catalog(path).into_iter().collect()
}

fn validate_key_sets(en: &[(String, String)], vi: &HashMap<String, String>) {
    let en_keys: BTreeSet<&str> = en.iter().map(|(key, _)| key.as_str()).collect();
    let vi_keys: BTreeSet<&str> = vi.keys().map(String::as_str).collect();

    let missing_in_vi: Vec<_> = en_keys.difference(&vi_keys).copied().collect();
    let missing_in_en: Vec<_> = vi_keys.difference(&en_keys).copied().collect();

    if !missing_in_vi.is_empty() || !missing_in_en.is_empty() {
        panic!(
            "locale key mismatch:\n  missing in vi.yaml: {missing_in_vi:?}\n  missing in en.yaml: {missing_in_en:?}"
        );
    }
}

fn validate_placeholders(en: &[(String, String)], vi: &HashMap<String, String>) {
    for (key, en_value) in en {
        let vi_value = &vi[key];
        let en_placeholders = placeholders(en_value);
        let vi_placeholders = placeholders(vi_value);
        if en_placeholders != vi_placeholders {
            panic!(
                "placeholder mismatch for `{key}`:\n  en: {en_placeholders:?}\n  vi: {vi_placeholders:?}"
            );
        }
    }
}

fn placeholders(value: &str) -> BTreeSet<&str> {
    value
        .split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}').map(|(name, _)| name))
        .collect()
}

fn generate_catalog(en: &[(String, String)], vi: &HashMap<String, String>) -> String {
    let n = en.len();
    let mut output = String::new();
    output.push_str(&format!(
        "#[cfg(test)]\npub(crate) const KEY_ORDER: [&str; {n}] = [\n"
    ));
    for (key, _) in en {
        output.push_str(&format!("    {key:?},\n"));
    }
    output.push_str("];\n\n");

    output.push_str(&format!("pub(crate) const EN: [&str; {n}] = [\n"));
    for (_, value) in en {
        output.push_str(&format!("    {value:?},\n"));
    }
    output.push_str("];\n\n");

    output.push_str(&format!("pub(crate) const VI: [&str; {n}] = [\n"));
    for (key, _) in en {
        let value = &vi[key];
        output.push_str(&format!("    {value:?},\n"));
    }
    output.push_str("];\n");
    output
}
