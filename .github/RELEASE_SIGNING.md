# Installer releases

The release workflow builds Linux x86_64 and ARM64 DEB, RPM and Snap packages and Windows x64 and ARM64 installers. Version numbers come from `Cargo.toml`. The current release is prepared as 0.5.0.

## Validation

Run **Build installers** manually on `develop` to compile and check temporary installers without signing, uploading or publishing them. This validation does not verify signatures. Manual runs on other refs require signing and upload verified artifacts only. A push to `main`, including a merge from `develop`, publishes when the version in `Cargo.toml` is newer than the latest release. A matching `v*` tag also triggers a release. No particular pull request title is required. A push with the already published version skips the build. Changes on `develop` do not publish anything.

Before merging, update the version in `Cargo.toml`, `Cargo.lock`, the AppStream release entry and the Windows installer default. Run `python3 packaging/linux/sync-metadata.py --check` and the test suite. The release tag is created at the merged commit. Every new version publishes a GitHub release after all Linux packages pass signature verification. Windows installers are included when both signed builds succeed. If Windows signing is unavailable or a Windows build fails, the release identifies the missing installers and Microsoft Store submission is skipped. Snap publication requires its Store credentials.

Linux packages receive detached GPG signatures. The release includes the public key, signed checksums and the signatures. Compare the fingerprint in the release notes with a trusted copy before verifying:

```sh
gpg --import Potoo-IDE-release-signing-key.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS
```

Windows installers and staged runtime files use Authenticode. Missing credentials or a mismatched identity block Windows artifact uploads, including manual runs. Development validation does not upload installers.

## Signing credentials

Configure these secrets and variables in the IDE repository's Actions settings. Keep private keys and passwords in protected storage.

| Setting | Value |
| --- | --- |
| Secret `LINUX_FLATPAK_GPG_PRIVATE_KEY_BASE64` | Base64-encoded armored GPG secret key |
| Variable `LINUX_FLATPAK_GPG_FINGERPRINT` | Full 40-character fingerprint of the expected key |
| Secret `WINDOWS_CODESIGN_PFX_BASE64` | Base64-encoded password-protected PFX |
| Secret `WINDOWS_CODESIGN_PFX_PASSWORD` | PFX password |
| Variable `WINDOWS_CODESIGN_THUMBPRINT` | Expected certificate thumbprint |
| Variable `WINDOWS_CODESIGN_TIMESTAMP_URL` | Optional RFC 3161 timestamp URL |

The Linux setting names remain compatible with the existing signing setup. Temporary signing material is removed after each job.

## Linux package repositories

Enable GitHub Pages in **Settings > Pages > Build and deployment > GitHub Actions**. The release workflow publishes signed APT and RPM repositories to `https://diegopn.github.io/potoo-ide/` after the GitHub release succeeds. Configure the `github-pages` environment to allow deployments from the release tag or main branch.

To check the configured key without publishing, run **Build installers** on `develop` with `verify_linux_signing` enabled.

The DEB and RPM packages include the repository configuration and public key. APT verifies the signed Release metadata. DNF verifies both repository metadata and RPM signatures. The workflow uses the existing Linux signing secret and expected fingerprint. Keep that key stable so installed clients can verify later updates.

The repositories currently target Ubuntu 26.04 and Fedora 44 on x86_64 and ARM64. They are published from verified Linux packages independently of the Windows installers and store submissions. The source commit must still be the current `main` commit. A package installed before repository support was added must be replaced once with a verified newer package. System update scheduling remains controlled by the user's distribution.

## Store preparation

No store receives a package from a manual validation run. Published releases notify FlatPark and upload the Snaps. Microsoft Store submission requires both signed Windows installers, a configured product ID and the Store credentials. The release skips submission with a warning when the credentials are missing.

- **FlatPark:** request a listing for `io.github.diegopn.potooide` with this repository as its upstream once an official Linux release is available. The release workflow sends the published tag to FlatPark. Once the app is listed, FlatPark packages the official DEB and maintains its own Flatpak. No Flatpak is built or uploaded by this project, and the notification requires no secret. A failed notification produces a warning. After the listing is accepted, run **Build installers** on `main` with `notify_flatpark` enabled to retry the latest release without rebuilding. See [FlatPark publishing](https://flatpark.org/docs/developers/publish-action/).
- **Snap Store:** register the `potoo-ide` name. Configure the `SNAPCRAFT_STORE_CREDENTIALS` secret with credentials from `snapcraft export-login`, scoped to this snap with `package_access,package_push,package_update,package_release` permissions. Snap publication uses the signed Linux builds independently of Windows signing and the GitHub release. After both verified architectures are released to stable, the workflow synchronizes the English listing and shared screenshots.

- **Microsoft Store:** create and publish the first free MSI/EXE listing in Partner Center with both signed, offline Windows installers and their versioned GitHub release URLs. Reserve the name Potoo IDE and create the eight listing languages in `packaging/stores/listings.json`, with a Store logo for each. Associate an Entra ID application with the Partner Center account and grant it the Manager role. Set the repository variable `MICROSOFT_STORE_PRODUCT_ID` to the product GUID and the secrets `MICROSOFT_STORE_TENANT_ID`, `MICROSOFT_STORE_CLIENT_ID`, `MICROSOFT_STORE_CLIENT_SECRET` and `MICROSOFT_STORE_SELLER_ID`. The workflow then updates the listing text, screenshots and both package URLs, submits the draft and reports the submission ID. Certification and publication can take over a day. An active submission blocks a new one. Check Partner Center if a submission fails or a draft remains. Do not edit the same draft during a release. See [Microsoft submission API](https://learn.microsoft.com/en-us/windows/apps/publish/store-submission-api).

The MSI/EXE route requires a publicly trusted Authenticode signature on the installer and its PE files. The current workflow imports a protected PFX and checks its configured thumbprint. If the signing key is held by a hardware or cloud signing service, configure an integration for that service before publishing Windows builds. A self-signed certificate cannot satisfy the Store requirement. See [Windows code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options).

AppStream in `data/io.github.diegopn.potooide.metainfo.xml` owns descriptions, screenshots and links. After editing it, run `python3 packaging/linux/sync-metadata.py` and commit the generated metadata and README. The test workflow checks that they match. See [shared store listings](../packaging/stores/README.md) for language and platform details. The existing Flatpak manifest remains available for local development.
