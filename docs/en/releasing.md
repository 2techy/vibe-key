# Release VibeKey for Windows

**English only** · [Documentation](README.md)

Use this guide to build a package, prepare a standalone release draft or
prepare files for Partner Center. A maintainer reviews and publishes the
standalone draft in GitHub Releases. The MSIX workflow stops after uploading
artifacts to GitHub Actions.

| Channel | Build feature | Package | Update authority |
| --- | --- | --- | --- |
| Standalone | `standalone-distribution` (default) | Per-user Inno Setup installer | Signed manifest on [GitHub Releases](https://github.com/2techy/vibe-key/releases) |
| Microsoft Store | `msix-distribution` | MSIX for x64 or ARM64 | Microsoft Store |

Build each channel separately. The MSIX dependency tree must exclude
`vibekey-updater/http`, `ureq` and Minisign. Run `just architecture-check`
to check the [distribution boundaries](adr/0006-windows-distribution-isolation.md).

## Build locally

Complete the [development setup](../../CONTRIBUTING.md#build-from-source).
Install Inno Setup 6 or 7 for standalone packaging and the Windows SDK
with MakeAppx and SignTool for MSIX. For ARM64, install the MSVC ARM64
build tools and use a Visual Studio Developer PowerShell with the compiler
on PATH. `just doctor` checks the full tool set for both channels.

Run the following commands from the repository root. The version argument
checks the version declared in the [Windows app manifest](../../apps/vibekey-windows/Cargo.toml).
It cannot override the version embedded in the app.

```powershell
$version = (Get-Content -Raw .github/release-please/windows-version.txt).Trim()
just package $version x64
just package $version arm64
just package-msix $version x64
just package-msix $version arm64
```

Find installers under `dist` and unsigned Store packages under `dist/msix`.
Move existing outputs aside before repeating a package build. The packager
refuses to overwrite them. `just release x64` builds only the standalone
executable. The [justfile](../../justfile) supplies the public verification
key for development. Packaging does not require a private key.

For a local MSIX lifecycle test, use an isolated Windows test account or VM
and an elevated PowerShell. Set `$version` as above and choose **one** recipe
on a clean output directory. Both recipes build the package first.

- `just test-msix $version x64` signs a copy with a temporary certificate,
  installs and tests it, then cleans up the test installation and certificate.
- `just sideload-msix $version x64` keeps the test installation for manual QA.
  Remove the test app and temporary certificate when done. Keep test signing
  material out of Store uploads.

See [Windows packaging inputs](../../platforms/windows/distribution/README.md)
and the [testing guide](testing.md) for ownership and validation.

## Prepare the release pull request

Use Conventional Commit titles and squash-merge into `master`. For changes
included by the [Release Please configuration](../../.github/release-please/windows-config.json),
`fix:` requests a patch, `feat:` a minor version and a breaking change a major
version. Documentation and tooling paths can be excluded from release calculation.

[Release Please](../../.github/workflows/release-please.yml) maintains the
Windows release pull request. Review the changelog, app version, manifest,
version file and the [lockfile update](../../.github/workflows/release-lockfile.yml).
Internal workspace packages outside `apps/` keep version `1.0.0`. Release
Please runs with `skip-github-release` enabled.

For Windows version `X.Y.Z`, the GitHub release and the source commit share
the tag `vX.Y.Z` in `2techy/vibe-key`. The MSIX identity version is `X.Y.Z.0`.
Verify that the Store version advances the packages already submitted. Keep
the repository and update URLs stable for installed clients.

## Configure release access

Maintainers should protect `master`, require the **CI success** check and
review changes to workflows, release tools and signing dependencies. Restrict
the `production` environment to `master` and configure required reviewers
where available. A job referencing an environment waits for the
protection rules configured in GitHub.

| GitHub Actions input | Consumer and purpose |
| --- | --- |
| Variable `MINISIGN_PUBLIC_KEY` | Candidate builds and signing map the second line of the public key file to `VIBEKEY_UPDATE_PUBLIC_KEY`. |
| Secret `RELEASE_PLEASE_TOKEN` | Release Please and lockfile workflows update branches, pull requests and labels in the source repository. |
| Secret `MINISIGN_SECRET_KEY` | The signer accepts the encrypted key file or its encoded second line. |
| Secret `MINISIGN_PASSWORD` | The signer unlocks the encrypted key and verifies its output against the configured public key. |

Scope signing credentials to the protected `production` environment. The
draft job uses the workflow token with Contents write access to this repository.
Keep the Release Please credential separate because its jobs run outside
`production`.

Back up the encrypted key and password separately. Keep both out of source
control, build logs, caches and artifacts. For a **new, independent feed**,
generate a key pair on a trusted machine outside the checkout with
`minisign -G -p minisign.pub -s minisign.key`. For an existing feed, preserve
the trusted key. A rotation needs a transition release authenticated with
the old key that teaches installed clients to trust the replacement.

## Promote a standalone release

1. Merge the release PR. A push changing
   [windows-manifest.json](../../.github/release-please/windows-manifest.json)
   on `master` starts [Release candidate](../../.github/workflows/release.yml)
   for that commit. A manual run on `master` can also build a candidate.
2. Inspect the [candidate pipeline](../../.github/workflows/release-candidate.yml).
   Check the commit, both architecture builds and the x64 install, reinstall
   and uninstall smoke test. Record the successful **run ID**. The artifact
   `VibeKey-X.Y.Z-release-candidate` is retained for seven days and contains
   both installers, their SHA-256 sidecars, `candidate.json`, `sbom.cdx.json`
   and `licenses.json`.
3. Review the candidate evidence and release notes. Complete the relevant
   [Windows manual checks](windows/runtime.md). A successful x64 lifecycle
   check gives no evidence of ARM64 behavior on a device.
4. In Actions, run [Prepare release draft](../../.github/workflows/release-publish.yml)
   from `master` with `version` set to `X.Y.Z` and `candidate_run_id` set to
   the recorded run ID. The verification job checks the workflow, branch,
   run result, artifact expiry, repository, version, commit and file hashes.
5. Confirm the commit and version before approving any `production` prompt.
   The staging job generates Schema 2 `update.json`, signs and verifies it,
   and audits the staged bytes against the verified candidate and manifest.
   Wait for the workflow to succeed before opening the draft from the run summary.
6. Review the draft in GitHub Releases. Confirm the tag is `vX.Y.Z` and the
   target is the candidate SHA. Add the reviewed release notes. Confirm
   that both `VibeKey-X.Y.Z-windows-<arch>-Setup.exe` installers, `update.json`,
   `update.json.minisig`, `sbom.cdx.json` and `licenses.json` are attached.
   Check the installer sizes and SHA-256 hashes against the signed manifest.
   Publish the draft when the checks pass.
7. Confirm the public tag resolves to the candidate commit and all six assets
   download from the release page. Verify the downloaded manifest signature
   with the trusted public key and check both downloaded installers against the
   manifest. If the merged release PR still has `autorelease: pending`, add
   `autorelease: tagged` and remove the pending label after verifying the release.

### Recover from a failed draft preparation

Inspect the draft, the original candidate and any existing tag before retrying.
If a tag already exists, fetch it and compare the commit returned by
`git rev-parse "v$version^{commit}"` with the candidate SHA. For a retry, the
workflow checks the draft target and reuses byte-identical assets. A newly
generated signature can differ even for identical manifest bytes. If a retry
reports an asset conflict, review the failed draft and preserve any release notes
before discarding and recreating it. Changes to published installers require a
new version.

Standalone clients use the [Windows feed adapter](../../platforms/windows/runtime/src/updaters/standalone/mod.rs)
to select the target. The [HTTP client](../../crates/updater/src/client.rs)
verifies the manifest signature before parsing, then checks installer size and
SHA-256. The cache path is `%LOCALAPPDATA%\VibeKey\updates\<version>\<target-id>\installer.exe`.
See the [update trust decision](adr/0005-update-trust-boundary.md).

## Prepare a Store submission

1. Run [MSIX package](../../.github/workflows/msix.yml) manually at the intended
   source revision with `version` set to `X.Y.Z`. Use the same revision as the
   standalone candidate when shipping both channels together.
2. Download `VibeKey-MSIX-X.Y.Z-x64` and `VibeKey-MSIX-X.Y.Z-arm64` within
   14 days. Each contains the MSIX, MSIXUPLOAD and checksum files.
3. Check package identity `2Techy.VibeKey` and publisher against the
   [manifest template](../../platforms/windows/distribution/installer/msix/AppxManifest.xml.in)
   and Partner Center product `9PJ4SGJ4SW4R`. Verify architecture, version,
   disabled-by-default `VibeKeyStartup` and the `runFullTrust` declaration.
4. Upload the unsigned `.msixupload` files to the same Partner Center
   submission. Review the package list, audience, pricing and certification
   notes. Explain the keyboard hook, Unicode text injection and local input
   processing. Microsoft handles Store package signing.
5. Test the Store-signed build with a private audience before wider rollout.
   Include startup, tray, settings, sleep and resume, update delivery and
   the [typing matrix](windows/runtime.md) on supported Windows versions.
   Keep a higher-version fix available if rollout needs to stop.
