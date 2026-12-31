# Technical Blueprint

## Approved architecture and migration status

This document records the approved architecture and its implementation boundaries. The root project guide is [AGENTS.md](AGENTS.md). Documentation adoption is the first migration step, T00. The local implementation checklist is maintained at `docs/revisao-arquitetural/plano.md` when available in the workspace.

The following boundaries are implemented in the working tree. Platform packaging and performance verification remain subject to the checks recorded in the local plan.

| Responsibility | Owner and behavior |
|---|---|
| Identity and diagnostic data | Independent types in `language_api/` |
| Execution host values | `language_api/execution.rs` and conversions in the language adapters |
| Source operations | Pure utilities in `features/source/` |
| Profile capabilities | Static registration in `languages/profile.rs` with optional adapters |
| Background analysis | Revision-bound workers in `app/window/analysis.rs`; separate analysis results |
| Learning selection | Integration teaching rules and catalogs with shared presentation |
| Translation | Fluent resources in `data/locales/` and each integration's `messages/` |
| Editing during Debug | End the edited document's session and reject late events |
| Flatpak HTTP | Network permission in the manifest and bounded HTTP host operations |
| Installer signing | Release workflow verifies Linux GPG signatures and Windows Authenticode before upload |

## Product and technology

Potoo IDE is a desktop environment for students learning programming logic and the teachers supporting them. It uses Rust, GTK 4.20 and Relm4 0.11. Linux and Windows are distribution targets for x86_64 and ARM64. Readiness depends on platform builds and runtime checks.

Thirteen profiles are registered. The Portugol group contains Studio 2.0, VisuAlg, G-Portugol and Mapler. The other integrations are Calango, Potigol, PSeInt, SL/SLE, AP CSP pseudocode, Glossa, Cambridge pseudocode, AlgoBox and LSE. Keep each educational language or notation accurately classified.

Potigol Classic and Jerimum are starter models of one profile. Cambridge uses a single profile with the existing interpreter API. Fourteen starter models are currently registered. All thirteen profiles expose step debugging. AlgoBox and LSE use interpreter callbacks for stepping and stopping. Cambridge also uses native debugger events and snapshots.

G-Portugol discovers function-only sources inside the active project. External diagnostics retain their file and position in the message. Multi-file debugging maps combined byte offsets to validated local positions and retains immutable source text for the read-only debugger excerpt. Events with unverifiable source locations are rejected. AlgoBox and LSE debugger events for external sources also carry a source path and immutable text.

Cambridge uses the 2027–2029 guide profile. Its random-record host uses a bounded, versioned IDE storage format. Compound input supports arrays, records, objects and sets through individual prompts. Pointer input accepts NULL, the current reference, or a same-type reference previously observed in input during the current execution. The interpreter validates reference lifetime on use. New target addresses require the interpreter. The native debugger reports execution events and structured values. The IDE presents declared values, nested fields and visible object fields within its display budget. Pointer values and reference validation come from the interpreter. Normal execution and debugging both support cancellation through the host.

PSeInt previews sample both ends of large arrays within a shared per-step budget. SL/SLE previews show the first and last entries of large structures and the number omitted, within the existing character and depth limits.

AlgoBox can load native formula functions from a project file. Structured insertion uses the shared completion interface. Step debugging uses interpreter events for local functions, parameters, variables and lists. Project formula functions execute through the existing host interface.

The AP CSP simulator accepts a validated grid configuration, persists its initial state and snapshots it for each execution. New starters use the configured position and direction. LSE provides a local-time query and rejects external program execution. Its graphics host maintains typed forms, pages and motifs, applies bounded vector transformations and displays page snapshots in a graphics window. TRACE supports RGB channel combinations with shape 1, captured when a form is inserted into a page. Other shapes and aspects are rejected until their behavior can be verified. The host uses provisional Cartesian geometry, radians and percentage device margins. The indexed reference does not establish all historical graphics semantics, and the API does not notify the host of variable reassignment or expose live variable state. Consequently, full historical graphics compatibility, target-name rebinding and the TZL, NIV, TYP and IND system queries remain unverified or unavailable. The interpreter provides step events and cancellation polling. A hostless expression can only stop at an interpreter polling boundary.

LSE uses native statement events for numbered lines, procedures, recursion and structured control flow. The IDE uses the native source columns and retains immutable text for external sources. Debug snapshots are bounded to 128 displayed values. Array previews sample both ends within the remaining budget and query at most 64 elements per request. Cambridge uses native structured snapshots and host cancellation without rewriting source.

Studio graphics opacity accepts integral real values at the integration boundary. Audio playback uses independent handles and limits retained simultaneous playbacks. The source handle continues to address its most recent playback for existing programs.

Data-file operations use regular-file checks before truncation. Unix opens also reject final symbolic links and avoid blocking on special files. Path resolution does not protect against concurrent replacement of an ancestor directory.

The 0.5.0 release workflow prepares Linux DEB, RPM and Snap packages and Windows x64 and ARM64 installers. AppStream owns shared package descriptions and links. Each published release triggers FlatPark, Snap Store and Microsoft Store publication. The existing Flatpak manifest and macOS packaging scripts remain available locally. macOS is outside the distribution and CI workflows.

Repository-enabled DEB packages remove their APT source and dedicated signing key on package removal or purge. Upgrades retain the repository. Reinstallation restores missing repository files from the package templates.

Each language or pseudolanguage has one interpreter responsible for syntax, commands, functions and execution semantics. Normal and debug execution use that same interpreter. The IDE supplies host services, user interface and educational presentation. Missing interpreter capabilities are implemented in the corresponding interpreter repository and consumed through its API. This includes parsing, validation, source facts and command and function catalogs. The IDE must not maintain a second lexer, parser, evaluator, semantic checker or source-rewriting debugger. Adapters may convert interpreter results for display. Educational examples and explanations remain in the IDE.

## Ownership and dependencies

The architecture combines language-owned semantics with shared application services. Contracts describe only data and operations required by real consumers. Static profile registration keeps discovery and distribution predictable.

```mermaid
flowchart TD
    A[Application and UI] --> F[Feature coordinators]
    A --> C[Independent contracts]
    F --> L[Profile registry and integrations]
    F --> C
    L --> C
    F --> S[Pure source utilities]
    L --> S
    S --> C
    L --> I[Independent interpreters]
```

Arrows represent code dependencies. Integrations can invoke host operations declared by the independent contracts and implemented by the IDE. Workers return events to the application through channels.

| Owner | Responsibility |
|---|---|
| `src/main.rs` | GTK startup, bundled fonts and icons, stylesheet, platform runtime setup and Relm4 launch |
| `src/language_api/` | Small identity, capability, source, diagnostic, learning, debugging and execution contracts introduced during migration |
| `src/languages/` | Registry, interpreter adapters, syntax rules, examples, completion, exclusive libraries and pedagogical behavior |
| `src/features/source/` | Pure coordinate, scanning and source operations shared by integrations and features |
| Other `src/features/` modules | Diagnostic, learning, execution, debugging, media and simulator coordination |
| `src/localization/` | Resource loading, validation, message formatting and locale selection |
| `src/app/window/` | Projects, documents, preferences, persistence, sessions and application workflows |
| `src/ui/components/` | Widget construction, component state and presentation |
| `data/` | General translations, stylesheet, metadata, fonts, icons and packaged resources |
| `packaging/` | Platform runtime assembly, installers and signing operations |

Contracts are independent of GTK and interpreter value types. Pure source utilities depend on source contracts and explicit lexical configuration. Feature coordinators select integrations through the registry. Shared UI receives presentation data and capabilities. Keep interpreter adapters and presentation in the relevant language module, with language semantics in the interpreter.

The Rust module layout and narrow visibility enforce ownership. Focused checks protect specific dependency boundaries. Introduce a new file or abstraction only when it has a distinct responsibility and active consumers.

## Mandatory integration boundary

The IDE must never reimplement language or pseudolanguage behavior owned by an
interpreter. This rule covers lexing, parsing, validation, execution, source
inspection, completion facts, and debugging. It applies to fallbacks as well as
primary paths. Use the interpreter API for these facts and operations. If a
capability is missing, add it to the interpreter and pin a published revision.

The IDE owns presentation and host services. Aprenda may explain interpreter
facts, the debugger may display snapshots and send controls, and a game or
graphics view may render host state. None of these may reproduce language
semantics or rewrite source for execution or debugging.

Language and pseudolanguage semantics belong exclusively to their interpreter repositories. IDE integration directories adapt interpreter APIs and provide presentation and host services. Shared modules must not inspect a specific language identity to implement behavior or import a concrete integration. The profile and integration registry map identities to contracts and capabilities. Tests may refer to concrete integrations.

`language_api/learning.rs` owns the platform-independent learning data and prepared-analysis contract. Integrations may provide a prepared-analysis factory through `languages/integration.rs`. The application owns cache lifetime and cancellation. The integration owns its parsed representation and interpretation. File conventions, diagnostic adaptations and optional workspace tools follow the same boundary.

Studio and Potigol reuse a prepared program across cursor movements in the
same source revision. The learning worker drops it when the source changes or
after two seconds without a request.

Changes that cross this boundary require an ownership review and focused regression checks. Preserve independent interpreter repositories.

## Integration layout and registry

A language directory contains its profile declaration in `mod.rs`, runtime adapter, diagnostics, completion, learning rules and examples. Larger lexical implementations may use `syntax_analysis/`. Exclusive host services such as Studio HTTP or Jerimum audio remain near their integration. Glossa execution and debugging use its interpreter API.

Pedagogical resources will live under the integration's `messages/` directory. Each language owns every explanation and auxiliary instruction. English, Portuguese, Spanish, French, Russian, Arabic, German and Greek catalogs are kept independently for each integration.

`src/languages/profile.rs` remains the static profile lookup during migration. `project_templates.rs` composes starter models. Common types move incrementally from their current owners into `language_api/`. Preserve stored identity keys, extension recognition and template behavior.

Optional capabilities are represented by implemented adapters. A profile with step debugging must satisfy the corresponding contracts. The capability model must allow integrations with different levels of editor, learning and runtime support.

## Startup, project state and interface

`main.rs` initializes the toolkit and resources, applies the stylesheet and starts the Relm4 application. Platform setup remains behind Rust `cfg` boundaries.

The window owns document and project state. `component/init.rs` initializes it, `component/update/` handles messages and `component/view/` synchronizes views. Dialog workflows and persistence remain in `app/window/`. Components in `ui/` present results and emit actions.

Preserve incremental buffer updates, immutable source snapshots, on-demand widget initialization and lazy project-tree materialization. A single on-demand project scan worker keeps the latest request and checks for cancellation while traversing directories. Results still carry their generation so older results can be discarded. Session recovery and preferences retain compatibility with existing user data.

The interface keeps Potoo-owned GTK styling, light and dark themes, square corners, neutral surfaces and restrained green accents. Component changes must preserve keyboard navigation and accessibility.

## Source analysis and diagnostics

Each analysis request identifies the document, revision and language. The integration produces the facts and diagnostics available through its interpreter API and IDE-specific recovery. These facts can serve diagnostics, learning and completion where their semantics agree.

Preserve debounce, cancellation and stale-result rejection. Share immutable results only after measuring equivalent repeated work and the memory cost of retention. T13 can retain separate analysis when measurements support that choice. Incremental highlighting may continue to use a dedicated lexical path.

A common fact describes an actual need such as a declaration, call or source interval. Interpreter-specific syntax trees remain owned by their integrations. Coordinate types and conversions must explicitly handle byte offsets, character offsets, line conventions and GTK positions. Test Unicode and line endings.

Diagnostics preserve the original interpreter message and any reliable location. Represent missing locations explicitly. Convert severity and presentation data through the integration and common diagnostic service.

## Execution and Debug lifecycle

The execution worker receives a source snapshot, language and relevant paths. The profile selects its runtime adapter. Host operations provide console I/O, files, graphics, audio and simulator services through contracts.

Workers send output, input prompts, diagnostics, debug snapshots and completion events. GTK updates occur on the UI thread. Commands return through channels. Keep output batching, queue limits and existing cancellation behavior under test.

When static validation fails, debugging reports the interpreter's diagnostic location without executing a rewritten or partial program.

The approved edit behavior ends the session when its source document changes. Clear the debug highlight and discard subsequent events from the old session. Another document can be edited independently. Session identity distinguishes a new run from late events of an older one.

Test cancellation during input, execution and host operations. Use interpreter polling where available. Cambridge checks cancellation through its native host interface. Glossa normal and debug execution use the same interpreter and need tests comparing observable output, values and diagnostics for representative programs.

## Learning lifecycle

The common service coordinates requests and renders structured learning results. Each integration interprets the available facts and selects its own explanations, examples and instructions.

Each integration supplies teaching rules and its own translated messages. The shared service renders structured results using message identifiers. The Studio 2.0 flow and the other registered profiles are covered by the learning and localization tests.

Static code facts and runtime values retain their separate identities. Associate runtime observations with the running source and session. Code snippets, identifiers and student output remain literal when used in explanations.

## Localization and resources

English is the reference language and every application message must have an English entry. A saved interface preference takes precedence over system language detection. When no supported system language is available, use English. Missing translations fall back to the English message.

The selection code lives in `src/app/window/localization/`. General resources use Fluent messages under `data/locales/`. The interface catalogs use single-line messages, and diagnostic fragments have separate catalogs. Arabic uses a right-to-left interface with a left-to-right source editor. The interface indexes literal messages and formats expressions on demand. Each integration owns its Fluent catalogs under `messages/`. Add entries to all supported locales and extend the catalog tests when introducing messages.

Resources are authored in FTL files and included at build time. Catalogs are loaded on demand and retained for the process lifetime. The interface catalog is initialized once.

Validate resource syntax, duplicate identifiers, English coverage, parameters and references. Translation changes should require editing the resource when identifiers and parameters remain stable. A new interface language adds its general catalogs and the thirteen integration catalogs, registers locale selection and passes the coverage and fallback checks. Writing systems with additional layout requirements need corresponding UI checks.

For free-form interpreter diagnostics, retain the original text and translate only recognized messages with reliable context. Student output, values, operators and source text pass through unchanged.

## Performance and code quality

Responsiveness and resource efficiency are architectural requirements. Preserve optimizations in memory use, latency, CPU, GPU and installed size. Favor clear ownership, small contracts and straightforward implementations. Evaluate allocation, copying, synchronization, rendering and package growth when changing critical paths.

T01 records the exact compiled inputs, including local modifications and new files, along with hardware, system, toolchain, build profile, workloads and interaction sequences. Store measurements locally. Compare changes with the same inputs and conditions. Distinguish cold and warm startup, editing response, diagnostics, learning, cancellation, execution and idle activity.

Measure steady-state and peak memory, CPU consumption, GPU activity where observable and installed or packaged size per platform. Report shared runtimes separately. Installation measurements exclude build directories and dependency caches.

Keep blocking work off the UI thread. Cancel obsolete requests, bound queues and retained revisions, and avoid unnecessary polling or redraws. Introduce caching when evidence supports its benefit and retention cost.

Derive regression tolerances from baseline variability. Record the rationale for trade-offs required by correctness or security. Report unavailable measurements and validate platform-specific behavior on the relevant platform. Verification effort follows the impact of the change.

## Tests and architectural checks

Tests near an integration cover its syntax, diagnostics, examples, completion, learning and exclusive services. Shared contracts in `src/languages/contract_tests.rs`, introduced by T08, exercise all thirteen profiles and each declared capability.

Regression cases include lexical delimiters, Unicode coordinates, new-file extension selection, missing diagnostic positions, editing during Debug, stale events, cancellation, locale selection and preserved project state. Confirm that filtered commands actually execute the intended tests. GTK tests use the process isolation required by the toolkit and fail when an expected selection is empty.

Run focused checks for local changes and shared contracts for changed boundaries. Record exact platforms and results. The local measurement report records the baseline comparison and outstanding platform checks.

## Packaging and installer policy

The Flatpak manifest is `io.github.diegopn.potooide.json`. Distribution scripts live under `packaging/linux/` and `packaging/windows/`. The build and publication workflow is `.github/workflows/release-installers.yml`.

The approved policy requires verified signatures for every distributable installer before artifact upload, including manual builds. Verify the expected signing identity. Linux packages and checksums use GPG, RPM packages also carry an internal signature, and Windows uses Authenticode.

The workflow and `.github/RELEASE_SIGNING.md` enforce this policy. Missing or invalid credentials block installer distribution while compilation and tests remain available. Linux signing is tested with a temporary key locally. Positive verification with official credentials requires the corresponding platform runners. Keep signing secrets in protected storage and clean temporary material.

The Flatpak manifest grants application-wide network access for Studio programs using HTTP libraries. Verify requests from an installed package and preserve response limits and cancellation. Installed-package verification requires the declared runtime and SDK.

## Extension procedures and documentation

| Change | Primary owner and verification |
|---|---|
| Add a language | Integration directory, static registry, identity, template, catalogs and capability contracts |
| Add a starter model | Integration examples and template registration, with starter validation |
| Add a shared capability | Minimal contract, feature service and participating adapters, with consumer tests |
| Add an exclusive resource | Its integration and any necessary host operation |
| Correct a syntax rule | Integration lexical or diagnostic adapter and focused regression cases |
| Add a learning explanation | Integration selection and its own translated resources |
| Add Debug support | Integration runtime adapter and session, cancellation and equivalence contracts |
| Add an interface language | Locale registration, general and integration catalogs, layout and fallback checks |
| Change a translation | Owning resource and parameter validation |

AGENTS provides the operating procedure. This document owns the architecture and migration status. Update both as verified tasks change responsibilities or procedures. Public documentation stays in English. The ignored `docs/` directory holds internal plans, evidence and historical proposals.

Resolve implementation details within the approved scope. Escalate discrepancies that change an approved contract, compatibility guarantee or product decision while continuing independent authorized work.
