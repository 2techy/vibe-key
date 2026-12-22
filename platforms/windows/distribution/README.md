# Windows distribution

Use the [release guide](../../../docs/en/releasing.md) for prerequisites,
package commands, local lifecycle tests and publication.

- [Installer inputs](installer) define the standalone installation and
  the [MSIX identity and capabilities](installer/msix/AppxManifest.xml.in).
- [Native scripts](scripts) invoke Inno Setup, MakeAppx and SignTool and
  exercise the MSIX lifecycle.
- [xtask](../../../tools/xtask) owns version checks, target selection,
  staging, artifact names, checksums, package audits and candidate evidence.

Keep native packaging inputs here. The [signer](../../../tools/update-signer)
runs during standalone promotion. Store packaging needs no Minisign credentials.
