# Forge CLI Reference

[← Back to Docs Home](index.html)

| Command | Description |
|---------|-------------|
| `forge new <project_name>` | Scaffolds a component-divided Metor 2 app (`metos.toml`, `src/app.mtr`, `src/components/*.mtr`). |
| `forge component <name> --caps <list>` | Creates a new isolated component inside `src/components/<name>.mtr`. |
| `forge check [path] [--strict]` | Runs lexer, parser, type checker, capability security, cycle detection, and rule checks. |
| `forge rules [path]` | Displays active `[rules]`, `[power]`, and `[security]` configuration. |
| `forge std` | Lists all 22 built-in standard & server-room components. |
| `forge fmt [path]` | Formats `.mtr` files to canonical indentation and spacing. |
| `forge test [path]` | Compiles and runs all `test_*()` functions with `assert` and `assert_eq`. |
| `forge repl` | Launches the interactive Metor 2 REPL (`:help`, `:std`, `:clear`, `:exit`). |
| `forge doctor` | Checks the local C compiler backend, embedded stdlib, LLVM feature, and `metos.toml`. |
| `forge build <path> [-o out] [--strict]` | Compiles a `.mtr` file or project directory into a standalone native binary. |
| `forge run <path> [--strict]` | Compiles and executes a `.mtr` file or project directory. |
| `forge install` | Installs dependencies declared in `metos.toml` into `metos_modules/`. |
