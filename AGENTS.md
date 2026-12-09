# Project Guidance

## Product and supported scope

- Potoo IDE is a desktop IDE for students learning programming logic and for the teachers who support them.
- Portugol dialects remain a central learning focus, alongside other implemented educational profiles.
- The application currently exposes nine language profiles: Portugol Studio 2.0, VisuAlg, G-Portugol, Portugol Mapler, Calango, PSeInt, AP CSP pseudocode, SL/SLE, and Potigol.
- Keep language categories accurate. AP CSP is an educational pseudocode notation, and Potigol is a separate educational language rather than a Portugol dialect.
- `README.md` distinguishes implemented profiles from candidates. Do not describe a candidate integration as available.
- Language capabilities vary. Check `src/languages/profile.rs` and the relevant adapter before describing completion, learning guidance, or debugging as supported.
- Do not describe an interpreter, debugger, or cross-platform installer as available unless it is implemented and verified.

## Technology and platforms

- The application is written in Rust and uses GTK 4.20 with Relm4 0.11. The interface does not use Libadwaita.
- Linux, Windows, and macOS are target platforms. Keep platform-specific behavior behind the existing Rust `cfg` boundaries and avoid GNOME-only assumptions in shared UI.
- Preserve the current dependency choices and keep `Cargo.lock` synchronized with `Cargo.toml`. Use locked Cargo commands for release validation.
- Report which platform checks were run. Do not claim Windows or macOS validation without building or running on those platforms.

## Architecture and ownership

- `src/main.rs` initializes GTK, registers bundled fonts and icons, loads the application stylesheet, and starts the Relm4 application.
- Main-window state and workflows live under `src/app/window/`. Relm4 initialization, message handling, and view synchronization are separated under `src/app/window/component/`.
- Reusable GTK components live in `src/ui/components/`. Keep component-specific view and model code with its component where practical.
- Cross-cutting execution, diagnostics, debugging, learning, and media behavior lives in `src/features/`.
- Language profiles and IDE adapters live in `src/languages/`. Keep dialect-specific behavior with its language integration.
- Interpreter implementations are maintained in separate repositories. Change an interpreter repository only when the user explicitly requests it; keep IDE adapters and integration work in this repository.

## Interface and visual design

- Treat `docs/mockups/potoo-interface-study.html` as the visual reference for layout, colors, typography, and component states.
- Keep the interface platform-neutral and visually consistent across Linux desktop environments, Windows, and macOS. Use GTK widgets with Potoo-owned styling.
- Preserve light and dark themes and keep their color tokens and component states in `data/potoo.css` aligned with the mockup.
- Prefer scoped `potoo-*` CSS classes. Avoid broad widget selectors that unintentionally restyle unrelated controls.
- Preserve the established square-corner visual language, neutral large surfaces, and restrained green accent.

## Project files and documentation

- Keep public-facing Markdown documentation in English.
- `docs/` contains internal notes, audits, and mockups. It is intentionally excluded from version control; keep internal measurements there and do not force-add them or place them at the repository root.
- Preserve root-level public project documents, the Flatpak manifest, packaging files, and `.github/` configuration when making unrelated changes.
- Package application resources under `data/` or the relevant platform packaging directory. Keep one-off previews and measurement artifacts out of the tracked repository unless the user explicitly asks to include them.

## Release and verification

- `.github/workflows/release-installers.yml` builds platform installers. `.github/RELEASE_SIGNING.md` documents optional signing credentials and verification; never commit certificates, private keys, passwords, or decoded signing material.
- Format Rust changes with `cargo fmt --all` and check the Linux build with `cargo check --locked` when appropriate.
- Run and report only the checks needed for the requested change. Do not claim a check passed unless it was run on the relevant tree and platform.
