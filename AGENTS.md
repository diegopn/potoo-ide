# Project Guidance

## Approved architecture and task entry

This guide defines the operating rules for the approved architectural migration. Read [BLUEPRINT.md](BLUEPRINT.md) for module ownership, data flows and migration status. In this workspace, the local plan at `docs/revisao-arquitetural/plano.md` contains the task order, acceptance criteria and individual prompts.

The documentation adoption is T00. It precedes the performance baseline in T01. Follow the dependencies of the authorized task or full implementation plan. Complete a task's checks before marking it done and moving to its consumers. Continue routine implementation within the scope already authorized.

BLUEPRINT identifies the implemented boundaries and remaining verification. Keep changes compilable and preserve compatibility where consumers still use an existing path.

## Permanent workspace rules

- Check the branch and working tree before editing. Stay on the current branch and preserve preexisting changes. Use neutral, task-based names when branch creation is explicitly authorized.
- Keep changes local unless commits or publication are explicitly authorized.
- Keep authored text, metadata and publications free of automated-assistant, model and provider names and contribution claims. Preserve human author identities. Review every changed file, diff, identity, message and trailer before an authorized Git mutation or publication.
- Each language or pseudolanguage uses one interpreter as the source of truth for syntax, commands, functions, and execution semantics. The IDE must consume that interpreter for normal execution, debugging, validation, syntax and command or function catalogs. Do not add a second lexer, parser, evaluator, semantic checker, source-rewriting debugger or independently maintained language catalog to the IDE. Use interpreter-owned APIs for source facts and capabilities. If an API is missing, implement it in the interpreter repository and pin the integration to a published revision. UI, host services, presentation, and pedagogical explanations remain in the IDE.
- Keep internal planning, measurements and one-off artifacts in the ignored `docs/` directory. Preserve its exclusion from version control.

## Product, technology and platforms

Potoo IDE serves students learning programming logic and the teachers who support them. The current registry contains thirteen profiles and fourteen starter models.

The profiles are Portugol Studio 2.0, VisuAlg, G-Portugol, Portugol Mapler, Calango, Potigol, PSeInt, SL/SLE, AP CSP pseudocode, Glossa, Cambridge pseudocode, AlgoBox and LSE. Potigol is an educational language. AP CSP and Cambridge are educational pseudocode notations. Keep the categories and implemented capabilities accurate in public descriptions.

Classic and Jerimum are starter models of one Potigol profile. Cambridge uses one profile and the existing interpreter API. Preserve these choices when extending templates.

The application uses Rust, GTK 4.20 and Relm4 0.11 with Potoo-owned styling. Linux and Windows are distribution targets for x86_64 and ARM64. Keep platform-specific work behind the existing `cfg` boundaries and packaging scripts. Describe a platform or capability as verified only after the relevant checks.

Preserve dependency choices unless an approved task demonstrates a concrete benefit. Keep `Cargo.lock` synchronized with `Cargo.toml` and use locked validation commands. The localization format is evaluated in T15 before its migration.

## Responsibility map

| Responsibility | Owner |
|---|---|
| Bootstrap, fonts, icons and bundled runtime setup | `src/main.rs` |
| Document, project and preference state | `src/app/window/` |
| Relm4 initialization, messages and view synchronization | `src/app/window/component/` |
| Widget construction and presentation | `src/ui/components/` |
| Language-specific adapters, rules, examples and teaching content | The corresponding directory under `src/languages/` |
| Static profile lookup and template composition | `src/languages/profile.rs` and `project_templates.rs` |
| Independent identity, diagnostic and execution contracts | `src/language_api/` |
| Pure source operations and coordinates | `src/features/source/` |
| Analysis, execution, debugging and media coordination | `src/features/` |
| Message resolution and interface-language selection | `src/localization/` and system selection in `src/app/window/localization/` |
| General translation resources | `data/locales/` |
| Pedagogical translation resources | Each integration's `messages/` directory |

## Mandatory language ownership

**Non-negotiable rule.** The IDE must never reimplement any part of a language or
pseudolanguage interpreter. The interpreter is the sole source of truth for
syntax, lexical rules, parsing, validation, semantics, execution, source facts,
and command and function catalogs. This applies to normal execution, debugging,
the editor, completion, diagnostics and Aprenda. Do not add or retain a second
implementation in the IDE, even as a fallback or for a single language.

The IDE may adapt interpreter results, provide host services, render debugger
state and program graphics, and write pedagogical explanations. Debugger
controls, game displays and Aprenda text may use interpreter-provided data and
callbacks. They must not infer or reproduce interpreter behavior. When an API
is missing, implement it in the interpreter repository and pin a published
revision before integrating it. Never rewrite source to emulate debugging.

All language and pseudolanguage-specific behavior must live in the corresponding `src/languages/` integration. This includes syntax, diagnostics, translation of interpreter messages, learning, completion, file conventions, templates, and tool capabilities. Shared application, feature, localization, and UI code must not branch on a particular language or import its implementation directly.

Expose only the small contracts actually needed through the profile and integration registry. The registry may map identities to implementations. Tests may name individual languages to verify their behavior. Generic defaults and identity selection belong in the registry or application configuration.

Review this boundary on every change. Add or extend ownership checks and regression tests when introducing integration behavior. A performance optimization must follow the same ownership rule.

Use small contracts with explicit ownership. Contract modules contain platform-independent types and operations. Keep widget state and interpreter-specific value types in their owning modules. Pure source utilities may be used by both integrations and feature coordinators. Integration adapters call host operations through contracts implemented by the IDE.

## Adding or extending an integration

1. Inspect the interpreter API and the existing profile. Establish which capabilities the integration actually provides.
2. Implement its adapter, lexical configuration, diagnostics, completion, examples and teaching rules inside its language directory. Keep exclusive libraries and simulator behavior with that integration.
3. Add the identity, profile lookup and starter template using the existing registries. Preserve saved keys and extension behavior. Introduce a shared capability only when an actual consumer requires it.
4. Add focused regression tests beside the owning code. Exercise shared contracts for every declared capability. Register tests through the existing Rust test modules.
5. Give each integration its own pedagogical messages, including auxiliary instructions. Add English, Portuguese and Spanish resources when migrating to external catalogs.
6. Update the public profile list and BLUEPRINT when supported behavior or responsibilities change. Keep candidates identified separately in README.

A new model of an existing language should reuse its profile when semantics and capabilities remain the same. Future variants with distinct semantics require a specific design decision.

## Reuse, learning and debugging

Share behavior when real consumers have equivalent semantics and tests cover their differences. Preserve small duplications when a common implementation would obscure the rules. Introduce files and abstractions for defined responsibilities with actual consumers.

The integration selects its learning explanation. The common service coordinates analysis and the UI presents structured results. Each language owns all of its pedagogical texts and translations.

Background results carry document, revision and language identity. Execution events carry session identity. The approved Debug behavior ends the session when its source document is edited, clears the highlight and rejects late events. T06 implements that behavior. Editing another document preserves the active session.

Step debugging is optional. Preserve existing support and prepare contracts for later expansion of Cambridge, AlgoBox and LSE. Test observable equivalence between normal and debug execution through the same interpreter.

## Localization

A saved interface preference takes precedence. Otherwise select a supported system language and fall back to English. English is the reference language and must cover every application message. Validate missing identifiers, duplicate identifiers, parameters and resource references.

External text resources are included in the distribution. General interface messages belong to their domains. Pedagogical messages belong to their integration, even when wording coincides. Preserve program output, code, operators, identifiers and values. For free-form interpreter diagnostics, retain the original text and translate only reliably recognized messages.

Use the T17 Studio 2.0 migration to verify the full learning flow before T18–T29. Remove transitional calls only after their consumers migrate.

## Performance and code quality

Preserve the existing optimizations for response latency, RAM, CPU, GPU and installed size. Review ownership, error handling, cancellation, allocations, copies, queues and redraws as part of changes to critical paths. Prefer straightforward implementations and optimize measured bottlenecks.

T01 records the exact working tree used for the build, including local changes and new source files. Compare affected workloads on equivalent hardware, build settings and inputs. Record cold and warm startup, editing response, analysis, cancellation, idle activity and resource use where relevant.

Measure installed or packaged files per platform. Report shared runtimes separately. Exclude build directories and dependency caches from installation measurements. Record unavailable GPU or platform measurements as limitations.

Derive tolerances from repeated baseline measurements and observed variability. Investigate regressions and document any deliberate trade-off required for correctness or security. Require evidence for performance claims. Keep blocking work off the UI thread, cancel superseded work and bound retained snapshots and queues. Preserve incremental updates and on-demand initialization where already implemented.

## Interface and resources

Preserve the current visual design, square corners, neutral surfaces, restrained green accent and light and dark themes. Prefer scoped `potoo-*` classes in `data/potoo.css`. Check keyboard navigation and accessibility when changing component behavior.

The local visual reference is `docs/mockups/potoo-interface-study.html` when available. The current workspace lacks that file. Use the implemented UI and stylesheet as the working reference until it is available.

Keep platform-neutral widgets and component-owned state together. Introduce component-specific events where they reduce concrete dependencies. Package application assets under `data/` or the appropriate platform directory. Pedagogical catalogs remain with their integrations and are bundled by the localization implementation.

## Verification, distribution and documentation

Format changed Rust with `cargo fmt --all`. Use `cargo fmt --all -- --check`, `cargo check --locked` and focused tests as appropriate. Run shared contracts when changing a shared boundary. Confirm that test filters execute the intended cases and run GTK tests in the required environment. Report the tree and platforms checked.

Every distributable installer must pass signature and expected-identity verification before upload, including manual validation builds. The workflow and packaging scripts enforce these requirements. Inspect the current configuration when changing release behavior. Keep credentials in authorized protected storage and clean temporary signing material. Development compilation and tests remain available when credentials are missing, while installer distribution stays blocked.

T33 enables network access for Studio HTTP programs in the installed Flatpak. Preserve request limits and cancellation, and verify the packaged behavior.

Update this guide when procedures change and BLUEPRINT when boundaries, contracts or migration status change. Public Markdown stays in English. Maintain the local checklist with evidence and pending checks. Historical proposals under `docs/revisao-arquitetural/propostas/` record earlier drafts. The root documents provide the active guidance.

Resolve routine implementation differences within the authorized scope. If a discrepancy requires changing an approved contract, compatibility guarantee or product decision, pause that part for review and continue independent authorized work.
