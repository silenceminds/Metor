# Metor 2 Standard & Server-Room Components

[← Back to Docs Home](index.html)

Metor 2 embeds **22 built-in components** directly inside the compiler. Import any component using `import std/<name>`.

## Core Components (7)

| Import | Component | Purpose |
|--------|-----------|---------|
| `std/fs` | `Fs` | Safe file `read`, `write`, `append`, `exists` (`fs` capability, path-traversal guarded) |
| `std/math` | `Math` | `sqrt`, `abs`, `floor`, `ceil`, `round`, `pow`, `min`, `max` |
| `std/str` | `Str` | `len`, `contains`, `starts_with`, `ends_with`, `upper`, `lower`, `trim`, `replace` |
| `std/time` | `Time` | `now()`, `uptime()`, `iso()` |
| `std/crypto` | `Crypto` | Constant-time `equal`, FNV `hash`, XSS `escape`, `sanitize_path` |
| `std/power` | `Power` | `mode`, `set_mode`, `stats`, `sleep`, `yield_cpu` |
| `std/io` | `Io` | `read_line(prompt)`, `quit(code)` |

## Server-Room & Infrastructure Components (15)

| Import | Component | Purpose |
|--------|-----------|---------|
| `std/router` | `Router` | `ok_json`, `ok_text`, `not_found`, `method_not_allowed`, `too_many_requests`, `current_method`, `current_path` |
| `std/auth` | `Auth` | `verify_key`, `is_valid_token`, `token_fingerprint` |
| `std/ratelimit` | `RateLimit` | `allow`, `retry_after_sec`, `status_json` |
| `std/logger` | `Logger` | Structured JSON `info`, `warn`, `error`, `audit` logs |
| `std/metrics` | `Metrics` | `uptime_json`, `power_json`, `prometheus_gauge` |
| `std/health` | `Health` | `live()` and `ready(deps_ok)` probes |
| `std/cache` | `Cache` | `key_hash`, `is_fresh`, `header_value` |
| `std/config` | `Config` | `get(key, fallback)`, `has(key)`, `port_valid(port)` |
| `std/firewall` | `Firewall` | `clean_path`, `clean_html`, `allow_method`, `within_size` |
| `std/cluster` | `Cluster` | `node_info`, `is_leader`, `heartbeat_ok` |
| `std/thermal` | `Thermal` | `recommend_mode`, `apply_policy`, `alert_needed` |
| `std/ups` | `Ups` | `on_battery_action`, `is_critical` |
| `std/queue` | `Queue` | `envelope`, `backoff_ms`, `should_apply_backpressure` |
| `std/db` | `Db` | `is_safe_ident`, `pool_budget` |
| `std/scheduler` | `Scheduler` | `idle_sleep`, `due` |
