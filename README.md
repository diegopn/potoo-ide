<p align="center">
  <a href="https://diegopn.github.io/potoo-site/">
    <img src="data/icons/hicolor/scalable/apps/io.github.diegopn.potooide.svg" alt="Potoo IDE icon" width="112" />
  </a>
</p>

<h1 align="center">Potoo IDE</h1>

<!-- BEGIN STORE SUMMARY -->
<p align="center">Programming and pseudocode IDE for learning algorithms</p>
<!-- END STORE SUMMARY -->

<p align="center">
  <a href="https://github.com/diegopn/potoo-ide/releases/latest">Download</a> ·
  <a href="https://diegopn.github.io/potoo-site/">Website</a> ·
  <a href="https://diegopn.github.io/potoo-site/manual/">User manual</a>
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img alt="Rust" src="https://img.shields.io/badge/Rust-000000?style=for-the-badge&logo=rust&logoColor=white"></a>
  <a href="https://www.gtk.org/"><img alt="GTK 4" src="https://img.shields.io/badge/GTK-4A86CF?style=for-the-badge&logo=gnome&logoColor=white"></a>
  <a href="https://relm4.org/"><img alt="Relm4" src="https://img.shields.io/badge/Relm4-6A4C93?style=for-the-badge"></a>
</p>

<!-- BEGIN STORE DESCRIPTION -->
Potoo IDE is a desktop programming environment for students and teachers learning algorithms, pseudocode and introductory programming. Write and run programs, inspect their output and use contextual explanations while working through exercises.

What you can do

- Create a project by choosing a language profile, then organize its source files.
- Write code with syntax highlighting and use completion where the profile supports it.
- Run programs in the workspace and read diagnostics and learning guidance alongside the code.
- Step through execution and inspect values in profiles that support debugging.
- Explore visual exercises with the AP CSP robot simulator, AlgoBox plots or supported Potigol graphics.

Profiles include Portugol Studio 2.0, VisuAlg, G-Portugol, Portugol Mapler, Calango, Potigol, PSeInt, SL/SLE, AP CSP pseudocode, Glossa, Cambridge pseudocode, AlgoBox and LSE. AP CSP and Cambridge are educational pseudocode notations.

The interface is available in English, Brazilian Portuguese, Spanish, French, Russian, Arabic, German and Greek. Potoo IDE is distributed under GPL-3.0-or-later.

<details>
<summary>Application screenshots</summary>

<p><img src="data/screenshots/welcome.png" alt="Start a project or return to recent work" width="640"></p>
<p>Start a project or return to recent work</p>

<p><img src="data/screenshots/learning.png" alt="Explore code with contextual learning guidance" width="640"></p>
<p>Explore code with contextual learning guidance</p>

<p><img src="data/screenshots/robot.png" alt="Follow a robot program in the simulator" width="640"></p>
<p>Follow a robot program in the simulator</p>

<p><img src="data/screenshots/game-preview.png" alt="Run a Potigol program with the game preview" width="640"></p>
<p>Run a Potigol program with the game preview</p>

<p><img src="data/screenshots/project-wizard.png" alt="Choose a language when creating a project" width="640"></p>
<p>Choose a language when creating a project</p>

</details>
<!-- END STORE DESCRIPTION -->

Read the [store descriptions in all eight interface languages](packaging/stores/LISTINGS.md).

## Supported languages

The tables group supported interpreters by language type. Potoo runs each supported language through its own interpreter.

### Portugol dialects

Portugol is a family of related dialects, not a single language with one shared syntax.

| Dialect | File extension |
| --- | --- |
| [Portugol Studio 2.0](https://github.com/diegopn/potoo-portugol-studio-2-interpreter) | `.por` |
| [VisuAlg 3.0.5.2](https://github.com/diegopn/potoo-portugol-visualg-interpreter) | `.alg` |
| [G-Portugol 1.4.0](https://github.com/diegopn/potoo-gportugol-interpreter) | `.gpt` |
| [Portugol Mapler](https://github.com/diegopn/potoo-portugol-mapler-interpreter) | `.mapler` |

### Pseudolanguages

Pseudolanguages use educational notation to express algorithms. They run in Potoo through interpreters, but that does not make them general-purpose programming languages.

| Pseudolanguage or notation | File extension |
| --- | --- |
| [Calango](https://github.com/diegopn/potoo-calango-interpreter) | `.clg` |
| [PSeInt (Spanish pseudolanguage, default profile)](https://github.com/diegopn/potoo-pseint-interpreter) | `.psc` |
| [AP CSP pseudocode (exam notation, not a standalone programming language)](https://github.com/diegopn/potoo-ap-csp-pseudocode-interpreter) | `.apcsp` |
| [Glossa (Greek curriculum pseudolanguage)](https://github.com/diegopn/potoo-glossa-interpreter) | `.glossa` |
| [Cambridge pseudocode (Cambridge 9618 exam notation)](https://github.com/diegopn/potoo-cambridge-pseudocode-interpreter) | `.cpseudo` |
| [AlgoBox (French algorithm-building notation)](https://github.com/diegopn/potoo-algobox-interpreter) | `.algobox` |
| [LSE (historical French teaching language)](https://github.com/diegopn/potoo-lse-interpreter) | `.lse` |

All listed profiles support execution, diagnostics, completion and learning guidance. Glossa supports step debugging. Cambridge, AlgoBox and LSE currently lack step debugging. Cambridge uses the 2027–2029 guide profile. Its text and random-record files are supported, while compound input is unavailable. LSE graphics remain unavailable. The IDE provides the documented local-time query where supported and rejects external program execution. AlgoBox supports point and segment plotting.

AP CSP robot commands use the IDE's robot simulator. The grid, starting position and obstacles can be configured before execution.

### Project resources

G-Portugol can use function-only `.gpt` files within the project. The active file is the main program. Additional files are discovered within the project, and errors in those files include their path and position. Step debugging with additional files is currently unavailable.

AlgoBox can load native formulas from `algobox-formulas.algobox` at the project root. Define `formuleF1` and `formuleF2` as functions and leave the main block empty. Programs can then call `F1(x)` and `F2(x, y)`.

```text
FONCTION formuleF1(x)
VARIABLES_FONCTION
DEBUT_FONCTION
RENVOYER x * x
FIN_FONCTION
FONCTION formuleF2(x, y)
VARIABLES_FONCTION
DEBUT_FONCTION
RENVOYER x + y
FIN_FONCTION
VARIABLES
DEBUT_ALGORITHME
FIN_ALGORITHME
```

Formula files are read at execution start. Formulas accept and return finite numbers. Input, output, drawing, pauses and randomness are unavailable during formula evaluation.

### Educational languages

SL is a Spanish educational language for algorithmics. Potigol is an educational functional programming language with Portuguese syntax; it is separate from the Portugol dialect family.

| Language | Paradigm | File extension |
| --- | --- | --- |
| [SL/SLE](https://github.com/diegopn/potoo-sl-interpreter) | Educational | `.sl` |
| [Potigol 1.0.0-RC2 core](https://github.com/diegopn/potoo-potigol-interpreter) | Functional | `.poti` |

Programming languages and educational environments under evaluation, with their planned Potoo IDE source extensions:

| Candidate | Planned source extension |
| --- | --- |
| [Linotte (French educational programming language)](https://github.com/diegopn/potoo-linotte-interpreter) | `.liv` |
| [C0 (Simplified C)](https://github.com/diegopn/potoo-c0-interpreter) | `.c0` |
| [Karel](https://github.com/diegopn/potoo-karel-interpreter) | `.karel` |
| [Égua](https://github.com/diegopn/potoo-egua-interpreter) | `.egua` |
| [Logic Basic](https://github.com/diegopn/potoo-logic-basic-interpreter) | `.lbc` |
| [Kalimat (Arabic programming language)](https://github.com/diegopn/potoo-kalimat-interpreter) | `.kalimat` |
| [Jeem (Arabic procedural programming language)](https://github.com/diegopn/potoo-jeem-interpreter) | `.jeem` |
| [Kumir (Russian school algorithmic language and programming system)](https://github.com/diegopn/potoo-kumir-interpreter) | `.kumir` |
| [Robot Karol (German educational programming environment)](https://github.com/diegopn/potoo-robot-karol-interpreter) | `.robot-karol` |
| [Hedy (multilingual gradual programming language)](https://github.com/diegopn/potoo-hedy-interpreter) | `.hedy` |

These extension choices record the current naming plan for possible integrations; the candidates remain under evaluation and are not implementation commitments. AP CSP and Cambridge pseudocode are assessment notations rather than standalone programming languages. Robot Karol is a separate German learning environment from the Karel the Robot reference already listed above. The app interface is available in Portuguese, English, Spanish, French, Russian, Arabic, German, and Greek.

## Install

Download the [latest release](https://github.com/diegopn/potoo-ide/releases/latest). The 0.5.0 release workflow prepares these packages for x86_64 and ARM64.

| Platform | Package |
| --- | --- |
| Linux x86_64 | DEB, RPM and Snap |
| Linux ARM64 | DEB, RPM and Snap |
| Windows x64 | Authenticode-signed setup installer |
| Windows ARM64 | Authenticode-signed setup installer |

Linux packages require GTK 4.20 or newer when installed natively. Verify the signed checksums using the instructions in [release signing](.github/RELEASE_SIGNING.md).

On Ubuntu 26.04 and Fedora 44, the new DEB and RPM installers configure the Potoo IDE package repository. After installation, updates appear in the system package manager. Verify the release signature before installing the first package. Replace the example version with the version you downloaded:

```sh
sudo apt install ./Potoo-IDE-0.5.0-linux-x86_64.deb
# or, on Fedora
sudo dnf install ./Potoo-IDE-0.5.0-linux-x86_64.rpm
```

Use the file for your architecture. Older installations without the repository need one installation of a new package. Other distributions may have different runtime requirements.

The release workflow uploads Snaps to Snap Store and notifies FlatPark after a release. Once the app is listed, FlatPark can package the official DEB. Microsoft Store updates begin after the initial listing and product ID are configured. Store setup is described in [release signing](.github/RELEASE_SIGNING.md). The local Flatpak manifest remains available for development.

## Building from source on Linux

Requirements: Rust 1.93 or later, GTK 4.20 or later, and GtkSourceView 5 development files. Package versions vary by release; check that your distribution provides GTK 4.20 before building.

### Fedora and compatible RPM distributions

```sh
sudo dnf install gcc rustup pkgconf-pkg-config gtk4-devel gtksourceview5-devel
```

On Fedora, run `rustup-init` once after installing `rustup`.

### Debian, Ubuntu, and derivatives

```sh
sudo apt-get install build-essential rustup pkg-config libgtk-4-dev libgtksourceview-5-dev
```

### Arch-based distributions

```sh
sudo pacman -S --needed base-devel rustup pkgconf gtk4 gtksourceview5
```

### openSUSE Tumbleweed

```sh
sudo zypper install gcc rustup pkgconf-pkg-config gtk4-devel gtksourceview5-devel
```

### Build and run

```sh
cargo run --locked
```

To build and install a local Flatpak, with Flatpak and Flatpak Builder installed:

```sh
flatpak-builder --user --install --force-clean _build io.github.diegopn.potooide.json
```

## Contributing

Bug reports, suggestions, and contributions are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for development guidance.

## Support

If Potoo is useful in your classes or studies, you can support its continued development:

<p align="left">
  <a href="https://github.com/sponsors/diegopn"><img alt="Become a sponsor" src="https://img.shields.io/badge/Become_a_sponsor-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white"></a>
</p>

## License

Potoo IDE is distributed under the GNU General Public License, version 3 or (at your option) any later version. See [LICENSE](LICENSE).
