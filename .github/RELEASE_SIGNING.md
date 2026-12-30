# Installer releases

The release workflow builds Linux x86_64 and ARM64 DEB, RPM and Snap packages and Windows x64 and ARM64 installers. Version numbers come from `Cargo.toml`. The current release is prepared as 0.5.0.

## Validation

Run **Build installers** manually on `develop` to compile and check temporary installers without signing, uploading or publishing them. This validation does not verify signatures. Manual runs on other refs require signing and upload verified artifacts only. The workflow also runs after a merged pull request to `main` titled `Release v…` or a push of a matching `v*` tag. Only those release events publish a GitHub release. Changes on `develop` do not publish anything.

Linux packages receive detached GPG signatures. The release includes the public key, signed checksums and the signatures. Compare the fingerprint in the release notes with a trusted copy before verifying:

```sh
gpg --import Potoo-IDE-release-signing-key.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS
```

Windows installers and staged runtime files use Authenticode. Missing credentials or a mismatched identity block artifact uploads, including manual runs.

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

The repositories currently target Ubuntu 26.04 and Fedora 44 on x86_64 and ARM64. A package installed before repository support was added must be replaced once with a verified newer package. System update scheduling remains controlled by the user's distribution.

## Store preparation

No store receives a package from a manual validation run. Each published release triggers FlatPark, Snap Store and Microsoft Store publication.

- **FlatPark:** list `io.github.diegopn.potooide` with this repository as its upstream before the first release. The release workflow sends the published tag to FlatPark. FlatPark packages the official DEB and maintains its own Flatpak. No Flatpak is built or uploaded by this project, and the notification requires no secret. A failed notification fails the job. See [FlatPark publishing](https://github.com/flatpark/publish-action).
- **Snap Store:** register the `potoo-ide` name. Configure the `SNAPCRAFT_STORE_CREDENTIALS` secret with scoped credentials from `snapcraft export-login`. The workflow uploads verified x86_64 and ARM64 Snaps to the stable channel. Add the screenshots from `data/screenshots/` in the store dashboard.

- **Microsoft Store:** create and publish the first free MSI/EXE listing in Partner Center with both signed, offline Windows installers and their versioned GitHub release URLs. Associate an Entra ID application with the Partner Center account and grant it the Manager role. Set the repository variable `MICROSOFT_STORE_PRODUCT_ID` to the product GUID and the secrets `MICROSOFT_STORE_TENANT_ID`, `MICROSOFT_STORE_CLIENT_ID`, `MICROSOFT_STORE_CLIENT_SECRET` and `MICROSOFT_STORE_SELLER_ID`. The workflow updates both package URLs, submits the draft and reports the submission ID. Certification and publication can take over a day. An active submission blocks a new one. Check Partner Center if a submission fails or a draft remains. Do not edit the same draft during a release. See [Microsoft submission API](https://learn.microsoft.com/en-us/windows/apps/publish/store-submission-api).

AppStream in `data/io.github.diegopn.potooide.metainfo.xml` owns descriptions, screenshots and links. After editing it, run `python3 packaging/linux/sync-metadata.py` and commit the generated Snap, RPM and Windows metadata. The test workflow checks that they match. The existing Flatpak manifest remains available for local development.
