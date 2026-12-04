# Potoo IDE 0.4.0: Performance and Functional Audit

Audit date: 2026-12-04 (measurements collected 2026-12-03 through 2026-12-04)
Audited checkout: branch `develop`, starting at `610a8c2`, plus the program-input layout correction described below.

## Executive summary

The strongest measured cost was opening large projects and materializing their file tree. The existing optimization in `ed43631` reduced CPU use and process memory in repeated comparisons. The same tree change also reduced memory while opening and editing a 25,007-line source in the large workspace. The edit-following CPU result did not improve, so it is not counted as a performance gain.

The broader audit found no additional hotspot with enough evidence to justify another performance code change. Idle CPU use is negligible after the first render. A representative 60 FPS game loop used little CPU in five repeated software-renderer runs. The packaged application payload is small; the shared desktop runtime dominates installed disk use and is not owned by the app. A later UI test found and fixed a program-input sizing defect; this is a usability correction, not a measured performance gain.

This audit validates all nine executable language profiles through their IDE adapters and starter scenarios, plus major UI workflows. It does not prove every grammar production or every standard-library call in every interpreter. The Linux file chooser could not be completed in this isolated environment, and physical GPU load during project editing or game execution was not measured.

## Scope and method

- Compared the release build at `fcaaf00` with the audited tree at `ed43631`, using the locked dependency set for the measured project and editor workloads.
- Repeated the 1,003-file project workload three times per revision and the 25,007-line editor workload in eight paired runs. Order was alternated for the paired runs.
- Read process CPU ticks from `/proc`, and sampled PSS, RSS, and private memory. PSS is the primary memory figure because it apportions shared pages.
- Ran isolated GUI sessions with disposable home and XDG directories. Manual UI checks used Xvfb and software rendering; physical desktop observations are identified separately.
- Ran release-mode language smoke programs through the IDE UI. Each language observation is one run and is not a ranking of interpreter speed.
- Did not modify interpreter repositories.

The test host for the repeated workload comparison was an Intel Core i7-1185G7 with 4 cores / 8 logical CPUs, Intel Iris Xe graphics, 29 GiB RAM, and Linux kernel `7.3.0-11-generic`. The system had about 14 GiB of available RAM during the measured round, while swap was nearly full. This can affect short timing windows.

## Repeated CPU and memory results

| Workload | Before (`fcaaf00`) | Audited tree (`ed43631`) | Change |
| --- | ---: | ---: | ---: |
| Open project with 1,003 files; process CPU accumulated by 4 s | 0.74 s | 0.41 s | −44.6% |
| Same project; PSS at 4 s | 218.7 MiB | 146.1 MiB | −72.7 MiB / −33.2% |
| Same project; RSS at 4 s | 316.0 MiB | 243.4 MiB | −72.6 MiB / −23.0% |
| Open a 25,007-line source in the large workspace; process CPU in a fixed 8 s window | 1.66 s | 1.29 s | −22.3% |
| Same workspace and source; PSS before editing | 254.2 MiB | 172.9 MiB | −81.2 MiB / −31.9% |
| Same workspace and source; PSS after a valid edit | 271.8 MiB | 192.2 MiB | −79.7 MiB / −29.3% |
| Process CPU in the 8 s after that edit | 1.06 s | 1.135 s | +0.075 s / +7.1%; no gain demonstrated |

The CPU windows begin after the interaction and are not end-to-end click-to-ready latency. The post-edit CPU medians have overlapping run variation; the small increase is a follow-up signal, not evidence of a regression by itself.

The tree expansion check changed 100,281 pixels in the tree region. PSS increased by 134 KiB when a folder was expanded and did not keep increasing when the folder was collapsed. This confirms the visible transition and that collapsed descendants are not retained as row widgets.

## Runtime observations across language profiles

All nine executable profiles opened a project, ran their starter scenario, and displayed the expected result through the IDE UI:

| Profile | Starter features exercised in automated cases | Observed GUI result |
| --- | --- | --- |
| Portugol Studio 2.0 | Input/output and even/odd branches | `O número é par` |
| VisuAlg | Multiple grade inputs, average, approved/study branches | `Aprovado com média` |
| Potigol Classic | Function, grade inputs, average, approved/recovery branches | `Aprovada:` |
| G-Portugol | Loop and even/odd branches | `2 é par.` |
| Calango | Array, loop, approved/study branches | `Aprovado` |
| Mapler | Grade inputs, average, sufficient/review branches | `Resultado suficiente` |
| PSeInt | Sentinel input, nested conditions, loop, approved/recovery/empty-class branches | `El curso tiene promedio suficiente` |
| SL (SLE) | Sentinel input, nested conditions, loop, approved/recovery/empty-class branches | `Resultado: aprobado` |
| AP CSP pseudocode | List, loop, approved/recovery/empty-list branches | `Turma aprovada` |

These were smoke runs with small educational programs, not equivalent benchmarks: each program has different input and control flow. One CPU observation per profile ranged from 10 ms to 260 ms during the run interaction. PSeInt's 260 ms is a single observation and does not identify a bottleneck. In these isolated Xvfb sessions, opening the small project brought PSS to roughly 143–145 MiB and running the sample kept it within roughly 143–145 MiB. These figures include the virtual display and software-rendering environment.

A separate 60 FPS Potigol Jerimum loop was measured for five 5-second windows. Process CPU was `[0.08, 0.07, 0.07, 0.07, 0.08]` seconds, a median of **0.07 s (1.4% of one logical CPU)**. PSS was `[150.1, 149.9, 150.3, 150.0, 149.9]` MiB, a median of **150.0 MiB**, with no within-window growth. This was rendered by Mesa `llvmpipe`, so it measures the app under software rendering, not the physical GPU path.

## Startup, idle, GPU, and app-owned disk

### Startup and idle

Three paired Xvfb startup observations showed median time to a mapped window of 0.261 s before and 0.313 s after the earlier startup changes. The 52 ms difference is below the 50 ms polling interval used to detect the window and is not a reliable gain or regression. PSS at 10 seconds was 146.6 MiB and 147.7 MiB, respectively. CPU in the 7 seconds after the first render was 0% in both builds.

The latest available physical-display sample predates the final removal of an experimental deferred-analysis change and the file-tree change. It covers only the start screen and idle period, so it does not measure the changed workspace tree. Across three 5-second idle intervals, CPU was 0.00 s and DRM render-engine time was 0.00 ms. Median PSS was 109.3 MiB, RSS 192.1 MiB, and private memory 99.1 MiB. During the first three seconds after mapping, the median was 0.53 s of process CPU and 2.045 ms of Iris Xe render-engine time. This physical sample does not cover project editing or game execution.

The Xvfb renderer reports `llvmpipe` and is not hardware accelerated. An idle Potoo process there had 31 threads, including eight `llvmpipe` worker threads. Therefore, the Xvfb thread count and memory readings must not be compared directly with the physical-display sample as if they were app-only deltas.

### GPU and profiling limits

No physical-GPU workload sample was obtained for opening a project, editing a large document, or running the game loop. The game-loop measurement above uses software rendering. Linux had `perf_event_paranoid=4`, which blocked hardware-counter and stack sampling. A Callgrind run attributed 99.39% of instructions to an unnamed GTK function because system GTK symbols were unavailable; it did not identify a Potoo function hot spot. These constraints prevent a defensible function-level CPU or workload-GPU optimization claim.

### App-owned installed size

| Measurement | Size |
| --- | ---: |
| 0.4.0 Flatpak installed size (`flatpak info --show-size`) | 8,666,624 bytes / 8.27 MiB |
| 0.4.0 installed deployment directory (`du -sb`) | 8,643,506 bytes / 8.24 MiB |
| 0.4.0 generated Flatpak bundle, compressed | 2,811,496 bytes / 2.68 MiB |
| 0.4.0 staged app payload, app-owned files | 8,588,927 bytes / 8.19 MiB |
| Release executable in the staged payload | 7,140,616 bytes / 6.81 MiB |
| 0.3.1 Flatpak installed size (`flatpak info --show-size`) | 7,828,480 bytes / 7.47 MiB |
| 0.3.1 installed deployment directory (`du -sb`) | 7,806,810 bytes / 7.44 MiB |
| Shared system `org.gnome.Platform` 51 runtime | 1,119,313,920 bytes / 1.04 GiB |

The 0.4.0 Flatpak was built from the current `develop` checkout, bundled, and installed locally as the `develop` branch. The existing 0.3.1 `stable` installation was preserved. By deployment-directory measurement, the installed app-owned files are 836,696 bytes (0.80 MiB) larger than 0.3.1; the Flatpak-reported size difference is 838,144 bytes (also 0.80 MiB). This version-to-version difference includes all product changes between those releases. Isolating the file-tree performance change, the staged app payload increased by 4 KiB. The release profile already strips symbols; a second strip pass did not reduce the executable. The shared runtime is installed system-wide and is reported separately from app-owned size.

The Flatpak installation and its installed-size measurements completed successfully. The installed `develop` branch was subsequently opened in the local Wayland session and its window was confirmed through the accessibility tree. A second run used a disposable home directory and temporary X11 filesystem access; the app opened at 1008 × 729 and remained usable. That run emitted Mesa DRI2 warnings, but no persistent Flatpak permissions were changed. The GTK tests in this revalidation passed individually in Xvfb with software rendering; Mesa reported that DRI3 acceleration was unavailable, as expected for the virtual display. No remote host or remote display was used.

## Functional verification

- `cargo fmt --all -- --check`, `cargo check --locked`, and `CARGO_NET_OFFLINE=true cargo build --release --locked` passed in the final revalidation.
- `CARGO_NET_OFFLINE=true cargo test --locked` passed 387 tests. All eight GTK tests normally ignored without a display were run individually in local Xvfb sessions and passed: **395 passed, 0 failed** combined. Each GTK test used a separate process because GTK initialization is thread-bound. Cargo was explicitly kept offline.
- The profile and template tests cover all nine executable profiles and all ten project templates, including identifiers, extensions, categories, ordering, and starter metadata. The adapter suite runs 20 starter scenarios across the nine profiles, including both branches where applicable, in normal and step-debug modes (40 scenario executions). Separate tests exercise input/output, loops, conditions, arrays, cancellation, diagnostics, debugger recovery, learning explanations, syntax highlighting, and library host requests for file, HTTP, audio, and graphics behavior.
- In the GUI, the new-project flow and recent-project opening were exercised. A new `.mapler` file and a folder were created in a disposable project. An invalid source line was saved and shown in the editor and Problems panel. The Mapler debugger started, stepped, showed variable values, and stopped. Dark theme settings updated the workspace; the About page reported 0.4.0.
- In a fresh disposable project created through the installed Flatpak UI, the generated Mapler starter program was edited and saved, then run with values that exercised both the true and false condition branches. The debugger paused on the assignment, exposed `media = 7` after stepping, and completed the selected branch. A deliberately invalid expression appeared in Problems with a line/column diagnostic, and a new `apoio.mapler` file was created with the project extension. The temporary project and test home directory were removed afterward. The UI input prompt appeared, but automated submission of a value through that prompt did not complete; typed-input behavior is covered by the adapter tests, not claimed as a successful GUI interaction.
- The input field measured 18 × 10 px in the output panel's accessibility tree because the widget lacked horizontal expansion. It now requests expansion. A GTK regression test presents it in a 640 px window and verifies at least 500 px of allocated width; the observed width is 598 px. This corrects the field's natural-width layout without changing execution behavior.
- Potigol Jerimum rendered in the embedded preview, moved in response to a keyboard event, opened in a separate window, rendered there, responded to a key there, and stopped when the external window closed.
- The native open-folder/open-file chooser could not be completed in this sandbox: the document portal could not mount its FUSE path because the session had no permission on `/run/user/1000/doc`. Related state and callback tests passed, but this is not a completed manual picker test.

This verifies the IDE integration paths and representative language examples. It is not an exhaustive conformance run of every grammar production, built-in function, or library call in the independent interpreters. Windows and macOS were not built or run.

## Findings and next decision

The file-tree optimization is supported by the strongest repeatable data: lower CPU and PSS on the large-project workload, with the expected folder expansion/collapse behavior. It also lowers PSS in the large-workspace session that opens and edits the very large source. The edit-following CPU number did not improve. No new code optimization was justified by this broader pass: idle use is negligible, the sample game loop is light in the measured environment, and no attributable hot function was identified.

GTK emitted a `GtkButton` / `GtkPopover` finalization warning during file-tree teardown in both compared revisions. The warning count followed the number of materialized rows (1,001 for the flattened baseline, 1 for a collapsed optimized tree, and 101 after expanding a folder with 100 children). The UI checks completed without a functional failure. This is a separate lifecycle cleanup candidate, not a demonstrated performance bottleneck.

Further optimization should start with new comparable workloads: current physical-GPU capture during game rendering, native file-picker completion on a normal desktop session, and repeated edit CPU profiling with usable symbols. The app should not be changed on the basis of the software-renderer-only readings or the inconclusive post-edit CPU result.
