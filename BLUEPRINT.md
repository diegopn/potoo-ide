# Technical Blueprint

## Purpose and scope
Potoo IDE is a desktop environment for students and teachers to create, edit, and run programs in supported educational languages. Execution, diagnostics, debugging, and other capabilities depend on each language integration.

## Application structure
- src/main.rs initializes GTK, registers bundled resources, loads styling, and starts the application.
- src/app/ and src/app/window/ coordinate the main window, dialogs, localization, and workflows.
- src/ui/components/ contains reusable interface components.
- src/features/ contains execution, diagnostics, debugging, learning, and media features.
- src/languages/ groups language profiles and their integrations.
- data/potoo.css defines shared visual tokens and widget styling.
- assets/, packaging/, and tests/ hold resources, platform packages, and checks.

## Runtime boundaries
The interface communicates with language integrations through their supported capabilities. Language-specific behavior stays in the corresponding profile or integration; shared UI does not assume every language supports the same tools. Platform-specific behavior follows the existing Rust configuration boundaries.

## Validation and maintenance
Keep source, project state, and user-visible messages aligned with documented language support. Use the repository's Cargo checks for Rust changes and preserve packaging and localization structure.
