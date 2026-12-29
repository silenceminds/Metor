// src/compiler/stdlib.rs
//! Metor 2 Standard & Server-Room Component Library (`v2.0.0`).
//! Embedded directly inside the Metor 2 library crate so `import std/<name>` works anywhere.

pub fn get_std_module(target: &str) -> Option<&'static str> {
    match target {
        // Core language components
        "std/fs" | "std.fs" => Some(STD_FS),
        "std/math" | "std.math" => Some(STD_MATH),
        "std/str" | "std.str" => Some(STD_STR),
        "std/time" | "std.time" => Some(STD_TIME),
        "std/crypto" | "std.crypto" => Some(STD_CRYPTO),
        "std/power" | "std.power" => Some(STD_POWER),
        "std/io" | "std.io" => Some(STD_IO),

        // Server-room & server-component building library
        "std/router" | "std.router" => Some(STD_ROUTER),
        "std/auth" | "std.auth" => Some(STD_AUTH),
        "std/ratelimit" | "std.ratelimit" => Some(STD_RATELIMIT),
        "std/logger" | "std.logger" => Some(STD_LOGGER),
        "std/metrics" | "std.metrics" => Some(STD_METRICS),
        "std/health" | "std.health" => Some(STD_HEALTH),
        "std/cache" | "std.cache" => Some(STD_CACHE),
        "std/config" | "std.config" => Some(STD_CONFIG),
        "std/firewall" | "std.firewall" => Some(STD_FIREWALL),
        "std/cluster" | "std.cluster" => Some(STD_CLUSTER),
        "std/thermal" | "std.thermal" => Some(STD_THERMAL),
        "std/ups" | "std.ups" => Some(STD_UPS),
        "std/queue" | "std.queue" => Some(STD_QUEUE),
        "std/db" | "std.db" => Some(STD_DB),
        "std/scheduler" | "std.scheduler" => Some(STD_SCHEDULER),
        _ => None,
    }
}

pub fn list_std_modules() -> &'static [&'static str] {
    &[
        // Core
        "std/fs",
        "std/math",
        "std/str",
        "std/time",
        "std/crypto",
        "std/power",
        "std/io",
        // Server-Room & Infrastructure
        "std/router",
        "std/auth",
        "std/ratelimit",
        "std/logger",
        "std/metrics",
        "std/health",
        "std/cache",
        "std/config",
        "std/firewall",
        "std/cluster",
        "std/thermal",
        "std/ups",
        "std/queue",
        "std/db",
        "std/scheduler",
    ]
}

// =========================================================================
// Core Components
// =========================================================================

pub const STD_FS: &str = r#"
component Fs [fs] {
    pub fn read(path: str): str { return file_read(path) }
    pub fn write(path: str, content: str): num { return file_write(path, content) }
    pub fn append(path: str, content: str): num { return file_append(path, content) }
    pub fn exists(path: str): bool { return file_exists(path) }
}
"#;

pub const STD_MATH: &str = r#"
component Math {
    pub fn sqrt(x: num): num { return math_sqrt(x) }
    pub fn abs(x: num): num { return math_abs(x) }
    pub fn floor(x: num): num { return math_floor(x) }
    pub fn ceil(x: num): num { return math_ceil(x) }
    pub fn round(x: num): num { return math_round(x) }
    pub fn pow(a: num, b: num): num { return math_pow(a, b) }
    pub fn min(a: num, b: num): num { return math_min(a, b) }
    pub fn max(a: num, b: num): num { return math_max(a, b) }
}
"#;

pub const STD_STR: &str = r#"
component Str {
    pub fn len(s: str): num { return str_len(s) }
    pub fn contains(s: str, sub: str): bool { return str_contains(s, sub) }
    pub fn starts_with(s: str, prefix: str): bool { return str_starts_with(s, prefix) }
    pub fn ends_with(s: str, suffix: str): bool { return str_ends_with(s, suffix) }
    pub fn upper(s: str): str { return str_upper(s) }
    pub fn lower(s: str): str { return str_lower(s) }
    pub fn trim(s: str): str { return str_trim(s) }
    pub fn replace(s: str, from: str, to: str): str { return str_replace(s, from, to) }
}
"#;

pub const STD_TIME: &str = r#"
component Time {
    pub fn now(): num { return now_ms() }
    pub fn uptime(): num { return uptime_ms() }
    pub fn iso(): str { return timestamp_iso() }
}
"#;

pub const STD_CRYPTO: &str = r#"
component Crypto [crypto] {
    pub fn equal(a: str, b: str): bool { return secure_eq(a, b) }
    pub fn hash(s: str): num { return hash_fnv(s) }
    pub fn escape(s: str): str { return escape_html(s) }
    pub fn sanitize_path(p: str): str { return safe_path(p) }
}
"#;

pub const STD_POWER: &str = r#"
component Power [power] {
    pub fn mode(): str { return power_mode() }
    pub fn set_mode(m: str): num { return set_power_mode(m) }
    pub fn stats(): str { return power_stats() }
    pub fn sleep(ms: num): num { return sleep_ms(ms) }
    pub fn yield_cpu(): num { return cpu_yield() }
}
"#;

pub const STD_IO: &str = r#"
component Io [io] {
    pub fn read_line(prompt: str): str { return input_line(prompt) }
    pub fn quit(code: num): num { return exit_code(code) }
}
"#;

// =========================================================================
// Server-Room & Server-Component Building Library
// =========================================================================

pub const STD_ROUTER: &str = r#"
component Router [net] {
    pub fn ok_json(body: str): num {
        return http_response(200, "application/json", body)
    }
    pub fn ok_text(body: str): num {
        return http_response(200, "text/plain; charset=utf-8", body)
    }
    pub fn not_found(): num {
        return http_response(404, "application/json", "{\"error\":\"Not Found\"}")
    }
    pub fn method_not_allowed(): num {
        return http_response(405, "application/json", "{\"error\":\"Method Not Allowed\"}")
    }
    pub fn too_many_requests(): num {
        return http_response(429, "application/json", "{\"error\":\"Rate limit exceeded\"}")
    }
    pub fn current_method(): str { return req_method() }
    pub fn current_path(): str { return req_path() }
}
"#;

pub const STD_AUTH: &str = r#"
component Auth [crypto] {
    pub fn verify_key(provided: str, expected: str): bool {
        return secure_eq(provided, expected)
    }
    pub fn is_valid_token(tok: str): bool {
        return str_len(tok) >= 16
    }
    pub fn token_fingerprint(tok: str): num {
        return hash_fnv(tok)
    }
}
"#;

pub const STD_RATELIMIT: &str = r#"
component RateLimit {
    pub fn allow(current_count: num, max_per_window: num): bool {
        return current_count <= max_per_window
    }
    pub fn retry_after_sec(over_by: num): num {
        if over_by <= 0 {
            return 0
        }
        return math_min(60, over_by * 2)
    }
    pub fn status_json(allowed: bool, limit: num): str {
        if allowed {
            return "{\"allowed\":true,\"limit\":" + num_to_str(limit) + "}"
        }
        return "{\"allowed\":false,\"limit\":" + num_to_str(limit) + "}"
    }
}
"#;

pub const STD_LOGGER: &str = r#"
component Logger {
    pub fn info(service: str, msg: str): str {
        let line = "{\"ts\":\"" + timestamp_iso() + "\",\"level\":\"INFO\",\"service\":\"" + service + "\",\"msg\":\"" + msg + "\"}"
        print line
        return line
    }
    pub fn warn(service: str, msg: str): str {
        let line = "{\"ts\":\"" + timestamp_iso() + "\",\"level\":\"WARN\",\"service\":\"" + service + "\",\"msg\":\"" + msg + "\"}"
        print line
        return line
    }
    pub fn error(service: str, msg: str): str {
        let line = "{\"ts\":\"" + timestamp_iso() + "\",\"level\":\"ERROR\",\"service\":\"" + service + "\",\"msg\":\"" + msg + "\"}"
        print line
        return line
    }
    pub fn audit(actor: str, action: str): str {
        let line = "{\"ts\":\"" + timestamp_iso() + "\",\"level\":\"AUDIT\",\"actor\":\"" + actor + "\",\"action\":\"" + action + "\"}"
        print line
        return line
    }
}
"#;

pub const STD_METRICS: &str = r#"
component Metrics [power] {
    pub fn uptime_json(): str {
        return "{\"uptime_ms\":" + num_to_str(uptime_ms()) + ",\"ts\":\"" + timestamp_iso() + "\"}"
    }
    pub fn power_json(): str {
        return power_stats()
    }
    pub fn prometheus_gauge(name: str, val: num): str {
        return name + " " + num_to_str(val) + "\n"
    }
}
"#;

pub const STD_HEALTH: &str = r#"
component Health [power] {
    pub fn live(): str {
        return "{\"status\":\"alive\",\"engine\":\"metor-2\",\"ts\":\"" + timestamp_iso() + "\"}"
    }
    pub fn ready(deps_ok: bool): str {
        if deps_ok {
            return "{\"status\":\"ready\",\"power_mode\":\"" + power_mode() + "\"}"
        }
        return "{\"status\":\"degraded\",\"power_mode\":\"" + power_mode() + "\"}"
    }
}
"#;

pub const STD_CACHE: &str = r#"
component Cache [crypto] {
    pub fn key_hash(ns: str, key: str): num {
        return hash_fnv(ns + ":" + key)
    }
    pub fn is_fresh(age_ms: num, ttl_ms: num): bool {
        return age_ms < ttl_ms
    }
    pub fn header_value(hit: bool): str {
        if hit {
            return "HIT"
        }
        return "MISS"
    }
}
"#;

pub const STD_CONFIG: &str = r#"
component Config [env] {
    pub fn get(key: str, fallback: str): str {
        let v = env_get(key)
        if str_len(v) == 0 {
            return fallback
        }
        return v
    }
    pub fn has(key: str): bool {
        return str_len(env_get(key)) > 0
    }
    pub fn port_valid(port: num): bool {
        return port >= 1 && port <= 65535
    }
}
"#;

pub const STD_FIREWALL: &str = r#"
component Firewall [crypto] {
    pub fn clean_path(p: str): str {
        return safe_path(p)
    }
    pub fn clean_html(input: str): str {
        return escape_html(input)
    }
    pub fn allow_method(method: str): bool {
        return method == "GET" || method == "POST" || method == "PUT" || method == "DELETE"
    }
    pub fn within_size(body: str, max_bytes: num): bool {
        return str_len(body) <= max_bytes
    }
}
"#;

pub const STD_CLUSTER: &str = r#"
component Cluster {
    pub fn node_info(id: str, rack: str, role: str): str {
        return "{\"node\":\"" + id + "\",\"rack\":\"" + rack + "\",\"role\":\"" + role + "\",\"ts\":\"" + timestamp_iso() + "\"}"
    }
    pub fn is_leader(role: str): bool {
        return role == "leader"
    }
    pub fn heartbeat_ok(last_seen_ms: num, timeout_ms: num): bool {
        return (now_ms() - last_seen_ms) <= timeout_ms
    }
}
"#;

pub const STD_THERMAL: &str = r#"
component Thermal [power] {
    pub fn recommend_mode(temp_c: num): str {
        if temp_c >= 75 {
            return "eco"
        }
        if temp_c >= 55 {
            return "balanced"
        }
        return "turbo"
    }
    pub fn apply_policy(temp_c: num): str {
        let target = "turbo"
        if temp_c >= 75 {
            set_power_mode("eco")
            return "eco"
        }
        if temp_c >= 55 {
            set_power_mode("balanced")
            return "balanced"
        }
        set_power_mode(target)
        return target
    }
    pub fn alert_needed(temp_c: num, max_c: num): bool {
        return temp_c >= max_c
    }
}
"#;

pub const STD_UPS: &str = r#"
component Ups [power] {
    pub fn on_battery_action(battery_pct: num): str {
        if battery_pct <= 15 {
            set_power_mode("eco")
            return "graceful_shutdown"
        }
        if battery_pct <= 40 {
            set_power_mode("eco")
            return "shed_non_critical"
        }
        set_power_mode("balanced")
        return "continue_eco"
    }
    pub fn is_critical(battery_pct: num): bool {
        return battery_pct <= 15
    }
}
"#;

pub const STD_QUEUE: &str = r#"
component Queue {
    pub fn envelope(topic: str, payload: str, priority: num): str {
        return "{\"topic\":\"" + topic + "\",\"priority\":" + num_to_str(priority) + ",\"ts\":\"" + timestamp_iso() + "\",\"payload\":" + payload + "}"
    }
    pub fn backoff_ms(attempt: num): num {
        if attempt <= 0 {
            return 50
        }
        return math_min(30000, 50 * math_pow(2, attempt))
    }
    pub fn should_apply_backpressure(depth: num, max_depth: num): bool {
        return depth >= max_depth
    }
}
"#;

pub const STD_DB: &str = r#"
component Db {
    pub fn is_safe_ident(name: str): bool {
        if str_len(name) == 0 {
            return false
        }
        if str_contains(name, ";") || str_contains(name, "--") || str_contains(name, " ") {
            return false
        }
        return true
    }
    pub fn pool_budget(max_threads: num, per_worker: num): num {
        return math_max(1, max_threads * per_worker)
    }
}
"#;

pub const STD_SCHEDULER: &str = r#"
component Scheduler [power] {
    pub fn idle_sleep(queue_depth: num): num {
        if queue_depth == 0 {
            return sleep_ms(50)
        }
        return cpu_yield()
    }
    pub fn due(last_run_ms: num, interval_ms: num): bool {
        return (now_ms() - last_run_ms) >= interval_ms
    }
}
"#;
