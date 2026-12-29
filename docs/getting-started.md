# Getting Started with Metor 2

[← Back to Docs Home](index.html)

## Prerequisites

- **Rust & Cargo** (stable)
- **C Compiler** (`cc`, `gcc`, or `clang`) for linking native executables
- *Optional*: LLVM 15 (only needed if you build with `--features llvm`)

## 1. Install Metor 2 (One-Line Installer)

Install **Metor 2** globally — no cloning required:

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/silenceminds/Metor/main/scripts/install.ps1 | iex
```

**macOS / Linux:**
```bash
curl -fsSL https://raw.githubusercontent.com/silenceminds/Metor/main/scripts/install.sh | sh
```

**Or via Cargo directly:**
```bash
cargo install --git https://github.com/silenceminds/Metor.git
```

Verify your toolchain:
```bash
forge doctor
forge std
```

## 2. Create a Component-Divided App

```bash
cargo run -- new my_server
cd my_server
```

This creates the standard Metor 2 **component-divided app layout**:

```text
my_server/
├── metos.toml              # Power, security, and custom rule settings
├── metos_modules/          # Installed dependencies
└── src/
    ├── app.mtr             # Application root & HTTP routes
    └── components/
        ├── health.mtr      # Isolated health component
        └── api.mtr         # Isolated API component
```

## 3. Add a New Component Piece

```bash
cargo run --manifest-path ../Cargo.toml -- component auth --caps crypto
```

## 4. Validate, Format, Test & Run

```bash
cargo run --manifest-path ../Cargo.toml -- fmt .
cargo run --manifest-path ../Cargo.toml -- check . --strict
cargo run --manifest-path ../Cargo.toml -- test .
cargo run --manifest-path ../Cargo.toml -- run .
```

## Next Steps

- [Language Guide](language-guide.md) — syntax, `component`, `app`, `rule`, and `power` blocks
- [Components Reference](components.md) — all 22 built-in standard & server-room components
- [Forge CLI Reference](cli-reference.md) — every command and flag
