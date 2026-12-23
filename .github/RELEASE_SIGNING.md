# Release signing setup

Official and manually built installers require valid signing credentials. The workflow stops before uploading installers if signing or verification fails. Configure credentials under **Settings → Secrets and variables → Actions**. Never commit certificates, private keys, passwords, or decoded signing files.

## Linux x86_64 and ARM64

Create a dedicated GPG signing key without a passphrase for non-interactive signing. Export the ASCII-armored secret key, base64-encode the export, and configure the following.

| Setting | Value |
| --- | --- |
| Secret `LINUX_FLATPAK_GPG_PRIVATE_KEY_BASE64` | Base64-encoded armored secret key |
| Variable `LINUX_FLATPAK_GPG_FINGERPRINT` | Full 40-character fingerprint of the expected signing key |

The workflow checks the fingerprint, signs the Flatpak commits and bundles, and verifies the bundles using the exported public key. The same key signs `SHA256SUMS`. The public key and detached signature accompany the release. Compare the fingerprint with the release notes using a trusted channel before verifying `SHA256SUMS.asc` and running `sha256sum -c SHA256SUMS`.

## Windows x64 and ARM64

Configure a publicly trusted Authenticode certificate with an exportable private key.

| Setting | Value |
| --- | --- |
| Secret `WINDOWS_CODESIGN_PFX_BASE64` | Base64-encoded password-protected PFX |
| Secret `WINDOWS_CODESIGN_PFX_PASSWORD` | PFX password |
| Variable `WINDOWS_CODESIGN_THUMBPRINT` | Expected certificate thumbprint, hexadecimal without spaces |

The workflow signs staged executables and libraries, the installer and its uninstaller, then verifies the installer signature and expected certificate. RFC 3161 timestamps use `http://timestamp.digicert.com` by default. Set the optional `WINDOWS_CODESIGN_TIMESTAMP_URL` repository variable to use another service.

## macOS Apple Silicon

Configure an Apple Developer ID Application certificate and an App Store Connect API key for notarization.

| Secret | Value |
| --- | --- |
| `APPLE_DEVELOPER_ID_P12_BASE64` | Base64-encoded password-protected P12 |
| `APPLE_DEVELOPER_ID_P12_PASSWORD` | P12 password |
| `APPLE_TEAM_ID` | Expected Apple Developer team identifier |
| `APPLE_NOTARY_API_KEY_ID` | App Store Connect API key identifier |
| `APPLE_NOTARY_API_ISSUER_ID` | API issuer identifier |
| `APPLE_NOTARY_API_PRIVATE_KEY_BASE64` | Base64-encoded P8 API private key |

The workflow signs the application and DMG, submits the DMG for notarization, staples the ticket, and verifies the signatures and team identity. Temporary credentials are removed after the build.

## Validation and release behavior

Run **Build installers** manually to build and verify artifacts without publishing a release. Public release builds run after a merged pull request titled `Release v…` or a push of a `v*` tag. Publication requires all five verified installers and signed checksums. Missing or invalid credentials block the affected build and the combined release. Application compilation and tests can run independently of signing.
