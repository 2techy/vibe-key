# Release VibeKey for Windows

**English only** · [Documentation](README.md)

Merging a Windows release PR builds both channels. After production approval,
GitHub Actions prepares a signed GitHub release draft and uploads both Store
packages to a pending Partner Center submission. A separate workflow requests
approval to submit the Store draft for certification. Publishing the GitHub
release remains a manual step.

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
review changes to workflows, release tools and signing dependencies.
Restrict `production` to `master` and require a reviewer. Without this rule
both staging and certification can proceed without approval.

| GitHub Actions input | Consumer and purpose |
| --- | --- |
| Variable `MINISIGN_PUBLIC_KEY` | Candidate builds and signing map the second line of the public key file to `VIBEKEY_UPDATE_PUBLIC_KEY`. |
| Secret `RELEASE_PLEASE_TOKEN` | Release Please and lockfile workflows update branches, pull requests and labels in the source repository. |
| Secret `MINISIGN_SECRET_KEY` | The signer accepts the encrypted key file or its encoded second line. |
| Secret `MINISIGN_PASSWORD` | The signer unlocks the encrypted key and verifies its output against the configured public key. |
| Secret `STORE_TENANT_ID` | Tenant ID of the Microsoft Entra directory linked to Partner Center. |
| Secret `STORE_CLIENT_ID` | Application (client) ID of the Entra app registered in Partner Center. |
| Secret `STORE_CLIENT_SECRET` | Client secret value for that Entra app. |

Scope signing and Store credentials to the protected `production` environment. The
GitHub draft job needs Contents write access. Only the dispatch job needs
Actions write access to queue the certification workflow. It runs without
checkout or Store credentials.
Keep the Release Please credential separate because its jobs run outside
`production`.

Back up the encrypted key and password separately. Keep both out of source
control, build logs, caches and artifacts. For a **new, independent feed**,
generate a key pair on a trusted machine outside the checkout with
`minisign -G -p minisign.pub -s minisign.key`. For an existing feed, preserve
the trusted key. A rotation needs a transition release authenticated with
the old key that teaches installed clients to trust the replacement.

## Stage both drafts

1. Review the release PR body before merging. The workflow copies it into
   the new GitHub draft, so include the Vietnamese and English release notes.
2. Squash-merge the release PR into `master`. Changing
   [windows-manifest.json](../../.github/release-please/windows-manifest.json)
   starts [Release candidate](../../.github/workflows/release.yml). An existing
   version tag skips the build. The [standalone](../../.github/workflows/release-candidate.yml)
   and [MSIX](../../.github/workflows/msix.yml) builds run in parallel for x64
   and ARM64 at the same commit.
3. Review the commit, package audits, x64 installer smoke test and relevant
   [manual checks](windows/runtime.md). Approve the pending `production` jobs.
   Both builds and the standalone provenance check must pass first. The
   [draft workflow](../../.github/workflows/release-publish.yml) receives the
   version and run ID automatically.
4. Check both job summaries. The GitHub job signs the update manifest and
   verifies the six uploaded assets. The Store job stages both packages in
   one submission. If one job fails, the other draft remains intact. After
   adding missing credentials, choose **Re-run failed jobs**.

## Publish the GitHub draft

Confirm the tag is `vX.Y.Z`, the target is the candidate SHA and the notes are
correct. Check the x64 and ARM64 installers, `update.json`, `update.json.minisig`,
`sbom.cdx.json` and `licenses.json`. Publish the draft when the checks pass.
Verify the public tag, all six downloads, the manifest signature against the
trusted public key and both installer hashes against the manifest. If the
release PR still has `autorelease: pending`, replace it with `autorelease: tagged`.

For standalone recovery, run **Release candidate** manually on `master` to
build only the standalone candidate. Run **Prepare release draft** on
`master` with the version and successful candidate run ID within seven days.
Manual draft preparation never uploads Store packages.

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

## Review the Store submission

Use the [Microsoft Store submission API prerequisites](https://learn.microsoft.com/en-us/windows/uwp/monetize/create-and-manage-submissions-using-windows-store-services)
to link the Entra application to Partner Center with the Manager role.
Product `9PJ4SGJ4SW4R` must have a completed submission and age ratings.
Confirm the package identity `2Techy.VibeKey` and publisher against the
[manifest template](../../platforms/windows/distribution/installer/msix/AppxManifest.xml.in).

The Store job refuses to replace a pending submission. After uploading the
ZIP, it reads the draft back and checks the two pending uploads and the
packages marked for removal. Record the submission ID and publish mode from
the job summary. Partner Center can still show the previous packages until
[the API commit succeeds](https://learn.microsoft.com/en-us/windows/uwp/monetize/commit-an-app-submission).
Keep edits in the API. Editing an API draft in Partner Center can prevent
later API updates.

## Submit for Store certification

1. After both drafts succeed, open the separate
   [Submit to Microsoft Store](../../.github/workflows/store-submit.yml) run.
   Match its version, submission ID and publish mode to the Store job summary.
   Check the package audits, pricing, audience, listings, certification notes,
   disabled-by-default startup task and `runFullTrust` capability.
2. Review the publishing settings before approving `production`. **Immediate**
   can publish automatically after certification. **SpecificDate** follows the
   configured schedule. **Manual** requires a separate publishing decision.
   Leave the run unapproved to keep the draft pending.
3. Approval rechecks the draft and sends one commit request. The job polls
   until processing starts or an error occurs. Monitor certification and
   publication in Partner Center. A successful job confirms processing started.

If dispatch failed after verified staging, run **Submit to Microsoft Store**
on `master` with the three values from the successful upload. Never submit an
incomplete upload. If a commit times out or fails, inspect the submission
status before retrying. An interrupted request may already have succeeded.

For a build without upload, run **MSIX package** manually at the intended
revision with version `X.Y.Z`. Download `VibeKey-MSIX-X.Y.Z-x64` and
`VibeKey-MSIX-X.Y.Z-arm64` within 14 days. Each contains the unsigned MSIX,
MSIXUPLOAD and checksums. Microsoft handles Store signing. Test the
Store-signed build with a private audience before a wider rollout.
