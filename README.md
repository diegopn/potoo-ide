<p align="center">
  <a href="https://diegopn.github.io/potoo-site/">
    <img src="data/icons/hicolor/scalable/apps/io.github.diegopn.potooide.svg" alt="Potoo IDE icon" width="112" />
  </a>
</p>

<h1 align="center">Potoo IDE</h1>

<p align="center">Potoo IDE helps students and teachers practice programming logic by writing and running algorithms in Portugol dialects, pseudolanguages, and educational languages.</p>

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

- Create projects and organize programs across multiple source files.
- Edit with syntax highlighting and code completion where supported.
- Run programs and inspect output in the same workspace.
- Review diagnostics and learning guidance alongside the code, where available.
- Step through execution for languages that support debugging.
- Use the interface in Portuguese, English, Spanish, French, Russian, Arabic, German, or Greek.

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

| Platform | Package |
| --- | --- |
| Linux x86_64 | GPG-signed Flatpak bundle with a signed checksum manifest. If needed, [set up Flatpak](https://flatpak.org/setup) first. |
| Linux ARM64 | GPG-signed Flatpak bundle with a signed checksum manifest. If needed, [set up Flatpak](https://flatpak.org/setup) first. |
| Windows x64 | Authenticode-signed setup installer with the GTK, GtkSourceView, and GStreamer runtime files. SmartScreen may still warn about new downloads. |
| Windows ARM64 | Authenticode-signed setup installer with the GTK, GtkSourceView, and GStreamer runtime files. SmartScreen may still warn about new downloads. |
| macOS Apple Silicon (ARM64) | Developer ID-signed and notarized DMG installer. |
| macOS Intel | Installer is not available yet. |

Release v0.3.0 predates this signing setup. Starting with v0.3.1, the release workflow requires every available installer to pass its platform signature checks before publishing.

Download the [latest release](https://github.com/diegopn/potoo-ide/releases/latest). To install the Linux bundle:

```sh
flatpak install --user --bundle ./Potoo-IDE-<version>-linux-<arch>.flatpak
flatpak run io.github.diegopn.potooide
```

For `<arch>`, use `x86_64` or `aarch64` to match your Linux computer.

The first Flatpak installation may download the GNOME 51 runtime. Release downloads include a signed `SHA256SUMS` manifest. Verify its GPG signature and compare the key fingerprint with the release notes before checking the file hashes:

```sh
gpg --import Potoo-IDE-release-signing-key.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum -c SHA256SUMS
```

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
