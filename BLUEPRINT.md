# Technical Blueprint

## Purpose and product boundaries

Potoo IDE is a desktop environment for teaching and learning programming logic. It lets students and teachers create projects, edit source files, run educational programs, and inspect the result in one workspace.

The current application has thirteen language profiles: the Portugol dialects Portugol Studio 2.0, VisuAlg, G-Portugol, and Portugol Mapler; the pseudolanguages and notations Calango, PSeInt, AP CSP pseudocode, Glossa, Cambridge pseudocode, AlgoBox, and LSE; and the educational languages SL/SLE and Potigol. AP CSP and Cambridge are assessment notations. The candidates listed separately in `README.md` are not active IDE integrations.

Execution, code completion, learning guidance, and step debugging are profile capabilities. Shared UI must query or follow the language profile instead of assuming every integration provides the same tools.

## Startup and application shell

`src/main.rs` loads GTK and Relm4, registers bundled fonts and icons, configures bundled runtime paths where required, loads `data/potoo.css`, and starts the application. Platform-specific bootstrap and runtime setup remain behind Rust `cfg` boundaries.

The main window is the central state owner. Its Relm4 component connects initialization, messages, and view updates:

- `src/app/window/component/init.rs` builds the initial window state and widgets.
- `src/app/window/component/update/` handles messages for documents, projects, analysis, execution, and preferences.
- `src/app/window/component/view/` synchronizes document, project, panel, and settings views with that state.
- Other `src/app/window/` modules hold project and document state, persistence, settings, dialogs, localization, and execution events.

The main window composes reusable widgets from `src/ui/components/`. The content panel owns the editor and related completion, syntax, diagnostics, learning, output, and robot views. The header, sidebar, and start page provide the surrounding workspace and project actions.

## Main data and runtime flow

```mermaid
flowchart LR
    User[User actions] --> Window[Relm4 main window]
    Window --> Project[Project and document state]
    Window --> Profile[Language profile]
    Profile --> Editor[Editor capabilities]
    Profile --> Analysis[Diagnostics and learning adapters]
    Profile --> Runtime[Language runtime adapter]
    Runtime --> Worker[Execution worker thread]
    Worker --> Protocol[Output, input, debug, and result events]
    Protocol --> Window
    Window --> Panels[Workspace panels]
```

GTK widgets are created and updated on the UI thread. Long-running project scans and program execution run outside it and return results through messages or execution events. A worker does not update GTK directly.

## Language profile boundary

`src/languages/model.rs` defines the supported `Language` values, their stable ordering, file recognition, and common identity. `src/languages/profile.rs` maps each value to its `LanguageProfile`.

A profile holds the display name, source extension, starter sample, syntax keywords, diagnostics and source-analysis adapters, runtime adapter, and default project template. Completion and learning adapters are optional; debugger behavior includes profile-specific support and source-prefix handling. Add a new integration by extending the profile and its language module, then cover its declared capabilities and starter behavior in the integration tests.

Language-specific interpreter implementations live in separate repositories and are consumed as Cargo dependencies. The IDE repository owns its adapters, UI integration, and language-specific presentation. Do not move interpreter implementation code into shared UI or change an interpreter repository as part of an IDE-only task.

## Editing, projects, and analysis

Each open source file has document state, including its path, source text, and unsaved-change status. The editor applies source changes incrementally and shares immutable source snapshots with background analysis so diagnostics and learning checks do not need to copy the full buffer on each edit.

Projects are directories containing supported source files and other user files. `src/app/window/project_files.rs` scans the directory outside the UI thread and returns a file tree to the main window. Generation identifiers reject scan results that belong to an older project or refresh. Folder rows are materialized as the user expands them, so collapsed folders do not keep all descendants as widgets.

Diagnostics and learning guidance are presented alongside the source. Their exact availability and detail depend on each language adapter. Project changes, document changes, and analysis results are coordinated through main-window messages rather than direct widget-to-widget state mutation.

## Program execution

`src/features/execution/` defines the worker protocol, I/O bridge, cancellation, and event flow. The main window starts an execution worker with a source snapshot, language, file/project paths, and optional debugging mode. The language profile selects the runtime adapter.

The worker sends output, input prompts, diagnostics, debugger snapshots, and a final result back to the UI. Input and debugger controls travel from the UI to the worker through channels. `WorkerIo` is the integration boundary for console I/O and host requests such as media or robot behavior. Execution limits and cancellation are handled at this boundary.

## Presentation, localization, and resources

- `src/ui/components/` contains the reusable GTK views; application workflows remain in `src/app/window/`.
- `src/app/window/localization/` owns the interface translations and language selection.
- `data/potoo.css` defines scoped Potoo styles and the light and dark theme tokens.
- `data/` contains application metadata, icons, fonts, and other packaged resources.
- Keep platform-neutral behavior in shared modules. Add OS-specific behavior to the existing `cfg`-gated paths and platform packaging scripts.

## Packaging and release workflow

The Flatpak manifest is `io.github.diegopn.potooide.json`. Platform packaging scripts live in `packaging/linux/`, `packaging/windows/`, and `packaging/macos/`. `.github/workflows/release-installers.yml` builds the supported installers and assembles release assets. `.github/RELEASE_SIGNING.md` documents optional signing and verification. Missing signing credentials produce unsigned artifacts; the workflow reports their signing status.

Release readiness requires checking the version and AppStream metadata, confirming the locked dependency set, and reviewing the assets produced by the workflow. A Linux build does not establish that Windows or macOS installers work; those claims require their platform builds and checks.

## Maintenance and verification

- Keep implemented profiles and candidates clearly separated in `README.md` and AppStream metadata.
- Keep internal notes, measurements, and mockups under the local-only `docs/` directory. Do not add performance audits or one-off preview media at the repository root.
- For relevant Rust changes, run `cargo fmt --all` and `cargo check --locked`. Run focused tests for behavior changes and report the exact checks performed.
- Preserve the Flatpak manifest, release workflow, public root documents, and platform packaging files when making unrelated changes.
