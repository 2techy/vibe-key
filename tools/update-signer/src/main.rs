use std::{env, fs, io::Cursor, path::PathBuf, process::ExitCode};

use minisign::SecretKeyBox;
use minisign_verify::{PublicKey, Signature};
use vibekey_updater::UpdateManifest;

struct SigningKeys<'a> {
    secret: &'a str,
    password: &'a str,
    public: &'a str,
}

impl<'a> SigningKeys<'a> {
    fn is_invalid(&self) -> bool {
        self.secret.trim().is_empty() || self.password.is_empty() || self.public.trim().is_empty()
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("update signing failed: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let input = args
        .next()
        .map(PathBuf::from)
        .ok_or("usage: vibekey-update-signer <input> <signature>".to_owned())?;
    let output = args
        .next()
        .map(PathBuf::from)
        .ok_or("usage: vibekey-update-signer <input> <signature>".to_owned())?;
    if args.next().is_some() {
        return Err("usage: vibekey-update-signer <input> <signature>".to_owned());
    }

    let secret = env::var("MINISIGN_SECRET_KEY")
        .map_err(|_| "MINISIGN_SECRET_KEY is required".to_owned())?;
    let password =
        env::var("MINISIGN_PASSWORD").map_err(|_| "MINISIGN_PASSWORD is required".to_owned())?;
    let public = env::var("VIBEKEY_UPDATE_PUBLIC_KEY")
        .map_err(|_| "VIBEKEY_UPDATE_PUBLIC_KEY is required".to_owned())?;

    let keys = SigningKeys {
        secret: &secret,
        password: &password,
        public: &public,
    };
    if keys.is_invalid() {
        return Err("signing key, password, and public key must not be empty".to_owned());
    }

    let bytes = fs::read(&input).map_err(|error| error.to_string())?;

    // Parse and validate the update manifest before signing
    let manifest: UpdateManifest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("manifest json deserialization failed: {error}"))?;
    manifest
        .validate()
        .map_err(|error| format!("manifest validation failed: {error}"))?;

    let trusted_comment = format!("VibeKey update manifest: {}", input.display());
    let signature = sign_bytes(&keys, &bytes, &trusted_comment)?;
    fs::write(output, signature).map_err(|error| error.to_string())?;
    Ok(())
}

fn sign_bytes(keys: &SigningKeys, bytes: &[u8], trusted_comment: &str) -> Result<String, String> {
    let secret = normalize_secret_key(keys.secret)?;
    let secret_box = SecretKeyBox::from_string(&secret).map_err(|error| error.to_string())?;
    let secret_key = secret_box
        .into_secret_key(Some(keys.password.to_owned()))
        .map_err(|error| error.to_string())?;
    let signature = minisign::sign(
        None,
        &secret_key,
        Cursor::new(bytes),
        None,
        Some(trusted_comment),
    )
    .map_err(|error| error.to_string())?
    .into_string();

    verify(keys.public, bytes, &signature)?;
    Ok(signature)
}

fn verify(public: &str, bytes: &[u8], signature: &str) -> Result<(), String> {
    let public_key = PublicKey::from_base64(public.trim()).map_err(|error| error.to_string())?;
    let signature = Signature::decode(signature).map_err(|error| error.to_string())?;
    public_key
        .verify(bytes, &signature, false)
        .map_err(|error| error.to_string())
}

/// GitHub Secrets supports multiline values, but it is also common to enter only
/// the encoded second line or to paste a value whose newlines were escaped. The
/// comment in a Minisign secret-key file is not cryptographic, so reconstructing
/// it is safe; the decoded key and password are still validated by Minisign.
fn normalize_secret_key(secret: &str) -> Result<String, String> {
    let normalized = secret.trim().replace("\\r\\n", "\n").replace("\\n", "\n");
    let lines = normalized
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();

    match lines.as_slice() {
        [encoded] if encoded.starts_with("untrusted comment:") => Err(
            "MINISIGN_SECRET_KEY contains only the comment line; paste the encoded second line too"
                .to_owned(),
        ),
        [encoded] => Ok(format!(
            "untrusted comment: VibeKey encrypted minisign secret key\n{encoded}"
        )),
        [comment, encoded] if comment.starts_with("untrusted comment:") => {
            Ok(format!("{comment}\n{encoded}"))
        }
        _ => Err(
            "MINISIGN_SECRET_KEY must be the complete two-line key file or its encoded second line"
                .to_owned(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use minisign::{KeyAlgorithm, KeyPair};
    use vibekey_updater::TargetManifest;

    use super::*;

    fn test_manifest_bytes() -> Vec<u8> {
        serde_json::to_vec(&UpdateManifest {
            schema: 2,
            version: "1.5.0".to_owned(),
            tag: "v1.5.0".to_owned(),
            published_at: "2026-08-01T00:00:00Z".to_owned(),
            targets: vec![TargetManifest {
                id: "windows-x64".to_owned(),
                url: "https://github.com/2techy/vibe-key/releases/download/v1.5.0/VibeKey-1.5.0-windows-x64-Setup.exe".to_owned(),
                size: 100,
                sha256: "a".repeat(64),
            }],
        })
        .unwrap()
    }

    #[test]
    #[ignore = "slow encrypted-key smoke test; run with `just test-signing`"]
    fn signs_with_matching_key_and_rejects_a_different_public_key() {
        let password = "test password";
        let KeyPair { pk, sk } =
            KeyPair::generate_encrypted_keypair(KeyAlgorithm::Ed25519, Some(password.to_owned()))
                .unwrap();
        let secret = sk.to_box(None).unwrap().to_string();
        let manifest_bytes = test_manifest_bytes();
        let pk_b64 = pk.to_base64();
        let keys = SigningKeys {
            secret: &secret,
            password,
            public: &pk_b64,
        };
        let signature = sign_bytes(&keys, &manifest_bytes, "test").unwrap();
        verify(&pk_b64, &manifest_bytes, &signature).unwrap();

        let other = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519)
            .unwrap()
            .pk;
        assert!(verify(&other.to_base64(), &manifest_bytes, &signature).is_err());
    }

    #[test]
    fn normalizes_encoded_secret_key_without_its_comment() {
        let encoded = "RWQAAABBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";
        let normalized = normalize_secret_key(encoded).unwrap();

        assert_eq!(
            normalized,
            format!("untrusted comment: VibeKey encrypted minisign secret key\n{encoded}")
        );
    }

    #[test]
    fn reports_a_comment_only_secret_key() {
        let error = normalize_secret_key("untrusted comment: minisign secret key").unwrap_err();
        assert!(error.contains("only the comment line"));
    }
}
