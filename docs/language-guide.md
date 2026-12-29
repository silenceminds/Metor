# Metor 2 Language Guide

[← Back to Docs Home](index.html)

## Types & Bindings

Metor 2 is immutable by default (`let` / `const`). Use `let mut` only when reassignment is required.

```mtr
let name: str = "Metor"
let mut count: num = 0
const MAX_RETRIES: num = 3
let enabled: bool = true
let weights: array = [1.0, 2.0, 3.0]
```

Supported type annotations: `num`, `str`, `bool`, `array`, `void`.

## Control Flow

```mtr
if count == 0 && enabled {
    print "Ready"
} else if count > 10 {
    print "High load"
} else {
    print "Normal"
}

while count < 3 {
    count = count + 1
}

for x in weights {
    print x
}
```

## Component-Divided Architecture

Every piece of server logic lives inside a `component` with explicit capabilities:

```mtr
import std/crypto

component Auth [crypto] {
    pub fn verify(provided: str, expected: str): bool {
        return Crypto.equal(provided, expected)
    }

    fn internal_helper(): num {
        return 1
    }
}
```

- Only `pub fn` functions can be called from outside the component.
- Components cannot call `serve()` directly when `forbid_serve_in_component = true`.
- Circular dependencies between components are rejected at compile time.

## App Format, Power & Custom Rules

```mtr
import Auth

power {
    mode = "eco"          // "eco" | "balanced" | "turbo"
    idle_sleep_ms = 50    // select() sleep when idle
    cpu_budget_pct = 70
}

rule Modularity {
    require_components = true
    require_app_format = true
    max_component_lines = 120
    max_functions_per_component = 8
    forbid_serve_in_component = true
    max_nesting_depth = 5
}

app MyServer {
    route GET "/health" => Health.live

    pub fn start() {
        serve(8080)
    }
}
```

## Capabilities (Security Under the Hood)

| Capability | Guards |
|------------|--------|
| `net` | `serve`, `send_http`, `http_response`, `req_method`, `req_path`, `req_body` |
| `fs` | `file_read`, `file_write`, `file_append`, `file_exists` |
| `io` | `input_line`, `exit_code` |
| `crypto` | `secure_eq`, `hash_fnv`, `escape_html`, `safe_path` |
| `power` | `power_mode`, `set_power_mode`, `power_stats`, `sleep_ms`, `cpu_yield` |
| `env` | `env_get`, `env_set` |
| `json` | `json_get` |
| `tensor` | `matmul` |
