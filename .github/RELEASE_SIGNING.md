# Release signing setup

Public releases require signatures for every installer. If any required credential is missing or invalid, the build fails before the release is assembled or published. Do not commit certificates, private keys, passwords, or decoded signing files.

Add credentials under **Settings → Secrets and variables → Actions**.

## Linux x86_64 and ARM64

Create a dedicated CI GPG signing key with signing capability, without a passphrase so the non-interactive Flatpak tools can use it. Export its secret key in ASCII-armored format, base64-encode the export, and add this repository secret. The key is stored as an encrypted GitHub secret and imported only into an ephemeral runner:

| Secret | Value |
| --- | --- |
| `LINUX_FLATPAK_GPG_PRIVATE_KEY_BASE64` | Base64-encoded ASCII-armored GPG secret key with signing capability |

The workflow signs each Flatpak commit and includes the public key in both bundles. It also signs `SHA256SUMS` with the same key and includes the detached signature and public key in the release assets and installer archive. The release notes display the key fingerprint.

To verify downloads, import `Potoo-IDE-release-signing-key.asc`, compare its fingerprint with the one in the release notes, verify `SHA256SUMS.asc`, then run `sha256sum -c SHA256SUMS`.

## Windows x64 and ARM64

Configure a publicly trusted Authenticode certificate with an exportable private key as a password-protected `.pfx` file, then add these secrets:

| Secret | Value |
| --- | --- |
| `WINDOWS_CODESIGN_PFX_BASE64` | Base64-encoded `.pfx` file |
| `WINDOWS_CODESIGN_PFX_PASSWORD` | Password used to export the `.pfx` file |

The workflow imports the certificate into the temporary runner store, signs and verifies the staged PE executables and libraries, and passes the same identity to Inno Setup to sign Setup and the generated uninstaller with an RFC 3161 timestamp. It removes the temporary certificate after building the installer.

Optionally set the repository variable `WINDOWS_CODESIGN_TIMESTAMP_URL` to use a different RFC 3161 timestamp service. The default is `http://timestamp.digicert.com`.

## macOS Apple Silicon

Create an Apple Developer ID Application certificate and an App Store Connect API key for notarization. Export the Developer ID certificate and its private key as a password-protected `.p12` file.

Configure these repository secrets:

| Secret | Value |
| --- | --- |
| `APPLE_DEVELOPER_ID_P12_BASE64` | Base64-encoded `.p12` file |
| `APPLE_DEVELOPER_ID_P12_PASSWORD` | Password used to export the `.p12` file |
| `APPLE_TEAM_ID` | Apple Developer team identifier |
| `APPLE_NOTARY_API_KEY_ID` | App Store Connect API key identifier |
| `APPLE_NOTARY_API_ISSUER_ID` | App Store Connect API issuer identifier |
| `APPLE_NOTARY_API_PRIVATE_KEY_BASE64` | Base64-encoded `.p8` API private key |

The workflow imports the certificate into a temporary keychain, signs the app's Mach-O files and code bundles with Developer ID and the hardened runtime, signs the DMG, submits it with `notarytool`, staples Apple's ticket, verifies it, then removes the temporary credentials.

## Validation and release behavior

To validate all signatures before a release, run **Build installers** manually on the `develop` branch and enable `sign_artifacts`. The option requires all Linux, Windows, and Apple signing credentials; an unsigned build cannot pass that check. The workflow uploads artifacts for review and does not publish a GitHub release for this manual run.

Public release builds run after a merged pull request whose title starts with `Release v`, or a push of a `v*` tag. All signatures and macOS notarization are mandatory for these events. Unsigned manual builds are available only with `sign_artifacts` disabled; they are not release candidates.
