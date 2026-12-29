# Metor 2 Programming Language (`.mtr`) — `v2.0.0`

**Metor 2** is a **component-divided, secure-by-default, power-aware** server-room programming language and embeddable Rust library (`src/lib.rs`). It ships with its own toolchain (**Forge**), package manager (**Metos**), **22 built-in standard & server-room components**, hardened C runtime (plus optional LLVM backend via `--features llvm`), VS Code extension, and interactive documentation site.

## 📚 Documentation

- **Documentation Home**: [`docs/index.html`](docs/index.html)
- **Guides**:
  - [Getting Started](docs/getting-started.md) — install, scaffold, build & run your first app
  - [Language Guide](docs/language-guide.md) — syntax, `component`, `app`, `rule`, `power`, and capabilities
  - [Components Reference](docs/components.md) — all 22 built-in standard & server-room components
  - [Forge CLI Reference](docs/cli-reference.md) — all commands and flags

---

## What's New in Metor 2 (`v2.0.0`)

* **Metor 2 Embeddable Library (`src/lib.rs`)**: Use `metor` as a Rust library crate (`check_file`, `compile_file`, `load_program`, `run_tests`, `format_source`, `enforce_rules`, `get_std_module`).
* **22 Built-in Standard & Server-Room Components (`import std/<name>`)**:
  * **Core (7)**: `std/fs`, `std/math`, `std/str`, `std/time`, `std/crypto`, `std/power`, `std/io`
  * **Server-Room & Infrastructure (15)**: `std/router`, `std/auth`, `std/ratelimit`, `std/logger`, `std/metrics`, `std/health`, `std/cache`, `std/config`, `std/firewall`, `std/cluster`, `std/thermal`, `std/ups`, `std/queue`, `std/db`, `std/scheduler`
  * See [`lib/README.md`](lib/README.md) and [`examples/datacenter_app/`](examples/datacenter_app/).
* **Component-Divided App Format (`component` + `app`)**:
  * Enforces splitting logic into small, isolated `component <Name> [caps] { ... }` pieces composed inside `app <Name> { route GET "/path" => Comp.fn ... }`.
  * Includes circular dependency detection (`[Rule:CircularComponentDep]`), capability sandboxing (`net`, `fs`, `io`, `json`, `crypto`, `power`, `tensor`, `env`), line/function/nesting limits, and `forbid_serve_in_component`.
* **Power Management & Server Security**:
  * `eco` / `balanced` / `turbo` power modes with `select()` idle sleep.
  * Automatic security headers, socket timeouts, bounded request buffers, rate limiting (`429`), constant-time `secure_eq`, `escape_html`, `safe_path`, safe division/modulo, and bounds-checked arrays.
* **Complete Forge Toolchain**:
  * `forge new <name>` — scaffold a component-divided Metor 2 app
  * `forge component <name> --caps ...` — add a new component piece
  * `forge std` — list all 22 built-in standard & server-room components
  * `forge check <path> [--strict]` — type, capability, cycle, and rule checks
  * `forge rules [path]` — inspect active `[rules]`, `[power]`, and `[security]` config
  * `forge fmt [path]` — canonical `.mtr` code formatter
  * `forge test [path]` — run built-in `test_*()` functions with `assert`/`assert_eq`
  * `forge repl` — interactive REPL shell
  * `forge doctor` — diagnose local compiler toolchain
  * `forge build <path> [-o out]` / `forge run <path>` — build & run native executables

---

## Quick Install (No Cloning Required)

Install **Metor 2** (`forge` / `metor`) just like Rust or Go with a single command:

**Windows (PowerShell):**
```powershell
irm https://raw.githubusercontent.com/silenceminds/Metor/main/scripts/install.ps1 | iex
```

**macOS / Linux:**
```bash
curl -fsSL https://raw.githubusercontent.com/silenceminds/Metor/main/scripts/install.sh | sh
```

**Or via Cargo:**
```bash
cargo install --git https://github.com/silenceminds/Metor.git
```

After installing, restart your terminal and run:

```bash
forge doctor                    # Verify toolchain
forge std                       # List all 22 built-in components
forge new my_server             # Create a component-divided Metor 2 app
forge run my_server             # Check, compile & run natively
```

Optional LLVM 15 backend:

```bash
cargo build --features llvm
```

## License

MIT License. Built under [AROM](https://arom.adityaaadi.cv) · Maintained by [silenceminds](https://github.com/silenceminds).
