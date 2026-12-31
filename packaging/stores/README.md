# Store listings

The AppStream file in `data/io.github.diegopn.potooide.metainfo.xml` is the source for the product name, descriptions, search terms, screenshot order and captions. The listings include English, Brazilian Portuguese, Spanish, Arabic, German, Greek, French and Russian. Screenshots are shared across listings.

After editing AppStream, run from the repository root

```sh
python3 packaging/linux/sync-metadata.py
python3 packaging/linux/sync-metadata.py --check
```

Commit the generated files together with AppStream. The generator updates the README, Cargo description, desktop entry, RPM, Snap, Windows installer metadata, `listings.json` and the readable [listings](LISTINGS.md). Keep the screenshot files in `data/screenshots/` and their AppStream URLs in sync.

## Distribution

- **FlatPark** maintains its own listing and package. Provide the upstream AppStream text and screenshot URLs when requesting the listing, then check the published presentation.
- **Snap Store** receives the English title, summary, description, search terms and the shared screenshots after the stable release. Its listing API does not provide separate translated descriptions.
- **Microsoft Store** can use the translated listings and shared screenshots after the initial Partner Center setup. Submission requires signed Windows installers and Store credentials. Reserve the same product name for every listing language and provide the required Store logos in Partner Center.

The 1080 × 1080 [Microsoft Store logo](potoo-ide-store-logo.png) uses the project symbol from `data/icons/hicolor/scalable/apps/io.github.diegopn.potooide.svg` on a light background. Use the same logo for every listing language.

For discovery, select Education and Development in the Snap Store when available. In Partner Center, Education with Instructional Tools is a suitable starting category. Keep the Snap listing public and listed if it should appear in searches.

The release setup and required credentials are described in [Installer releases](../../.github/RELEASE_SIGNING.md).
