// src/compiler/runtime.rs
//! Hardened, power-aware, zero-dependency C runtime for Metor native executables.

pub const CORE_C_RUNTIME: &str = r#"
#include <ctype.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#ifdef _WIN32
  #define WIN32_LEAN_AND_MEAN
  #include <winsock2.h>
  #include <ws2tcpip.h>
  #include <windows.h>
  typedef SOCKET metor_socket_t;
  #define METOR_INVALID_SOCKET INVALID_SOCKET
  #define METOR_CLOSE_SOCKET(s) closesocket(s)
  #define METOR_SEND(s, buf, len) send(s, buf, (int)(len), 0)
  #define METOR_RECV(s, buf, len) recv(s, buf, (int)(len), 0)
  #define METOR_SLEEP_MS(ms) Sleep((DWORD)(ms))
  #define METOR_YIELD() SwitchToThread()
#else
  #include <arpa/inet.h>
  #include <sys/select.h>
  #include <sys/socket.h>
  #include <sys/time.h>
  #include <unistd.h>
  #include <sched.h>
  typedef int metor_socket_t;
  #define METOR_INVALID_SOCKET (-1)
  #define METOR_CLOSE_SOCKET(s) close(s)
  #define METOR_SEND(s, buf, len) write(s, buf, len)
  #define METOR_RECV(s, buf, len) read(s, buf, len)
  static inline void METOR_SLEEP_MS(unsigned int ms) {
      usleep(ms * 1000u);
  }
  #define METOR_YIELD() sched_yield()
#endif

/* =========================================================================
 * Runtime State: Power Management & Security Policy
 * ========================================================================= */
static int g_power_mode = 0;            /* 0=eco, 1=balanced, 2=turbo */
static unsigned int g_idle_sleep_ms = 50;
static unsigned int g_max_threads = 4;
static unsigned int g_max_memory_mb = 128;
static unsigned int g_cpu_budget_pct = 65;

static int g_security_headers = 1;
static unsigned int g_rate_limit_per_min = 120;
static unsigned int g_max_request_bytes = 65536;
static unsigned int g_socket_timeout_ms = 5000;

static unsigned long long g_total_requests = 0;
static unsigned long long g_idle_cycles = 0;
static time_t g_window_start = 0;
static unsigned int g_window_count = 0;

static metor_socket_t current_client_socket = METOR_INVALID_SOCKET;
static char g_req_raw[65536];
static char g_req_method[16];
static char g_req_path[1024];
static char g_req_body[65536];
static int g_response_sent = 0;

/* Expose global_request_body symbol for legacy compatibility */
char global_request_body[4096];

void metor_init_power(int mode, unsigned int idle_sleep_ms, unsigned int max_threads,
                      unsigned int max_memory_mb, unsigned int cpu_budget_pct) {
    if (mode < 0 || mode > 2) mode = 0;
    g_power_mode = mode;
    g_idle_sleep_ms = idle_sleep_ms;
    g_max_threads = max_threads > 0 ? max_threads : 1;
    g_max_memory_mb = max_memory_mb > 0 ? max_memory_mb : 64;
    g_cpu_budget_pct = (cpu_budget_pct >= 5 && cpu_budget_pct <= 100) ? cpu_budget_pct : 65;
}

void metor_init_security(int security_headers, unsigned int rate_limit_per_min,
                         unsigned int max_request_bytes, unsigned int socket_timeout_ms) {
    g_security_headers = security_headers ? 1 : 0;
    g_rate_limit_per_min = rate_limit_per_min;
    if (max_request_bytes < 1024) max_request_bytes = 1024;
    if (max_request_bytes > sizeof(g_req_raw) - 1) max_request_bytes = (unsigned int)(sizeof(g_req_raw) - 1);
    g_max_request_bytes = max_request_bytes;
    g_socket_timeout_ms = socket_timeout_ms >= 100 ? socket_timeout_ms : 1000;
}

/* =========================================================================
 * Safe Arithmetic & Array Helpers
 * ========================================================================= */
double metor_div(double a, double b) {
    if (b == 0.0 || !isfinite(b)) {
        fprintf(stderr, "[Metor Security] Division by zero prevented.\n");
        return 0.0;
    }
    return a / b;
}

double metor_mod(double a, double b) {
    if (b == 0.0 || !isfinite(b)) {
        fprintf(stderr, "[Metor Security] Modulo by zero prevented.\n");
        return 0.0;
    }
    return fmod(a, b);
}

typedef struct {
    double* data;
    size_t len;
} MetorArray;

MetorArray metor_arr_make(const double* elems, size_t len) {
    MetorArray a;
    a.len = len;
    a.data = (double*)calloc(len > 0 ? len : 1, sizeof(double));
    if (a.data && elems && len > 0) {
        memcpy(a.data, elems, len * sizeof(double));
    }
    return a;
}

double metor_arr_get(MetorArray arr, double idx_f) {
    if (!arr.data || !isfinite(idx_f) || idx_f < 0.0) {
        return 0.0;
    }
    size_t idx = (size_t)idx_f;
    if (idx >= arr.len) {
        fprintf(stderr, "[Metor Security] Array index %zu out of bounds (len %zu).\n", idx, arr.len);
        return 0.0;
    }
    return arr.data[idx];
}

double arr_len(MetorArray arr) {
    return (double)arr.len;
}

/* =========================================================================
 * String Utilities (rotating buffer pool — safe for adjacent expressions)
 * ========================================================================= */
static char* metor_next_str_slot(void) {
    static char slots[16][4096];
    static int idx = 0;
    char* s = slots[idx];
    idx = (idx + 1) % 16;
    s[0] = '\0';
    return s;
}

const char* metor_str_concat(const char* a, const char* b) {
    char* out = metor_next_str_slot();
    if (!a) a = "";
    if (!b) b = "";
    snprintf(out, 4096, "%s%s", a, b);
    return out;
}

int metor_str_eq(const char* a, const char* b) {
    if (!a) a = "";
    if (!b) b = "";
    return strcmp(a, b) == 0;
}

double str_len(const char* s) {
    return s ? (double)strlen(s) : 0.0;
}

const char* num_to_str(double n) {
    char* out = metor_next_str_slot();
    if (floor(n) == n && fabs(n) < 1e15) {
        snprintf(out, 4096, "%.0f", n);
    } else {
        snprintf(out, 4096, "%g", n);
    }
    return out;
}

/* =========================================================================
 * Power Management Built-ins
 * ========================================================================= */
const char* power_mode(void) {
    if (g_power_mode == 1) return "balanced";
    if (g_power_mode == 2) return "turbo";
    return "eco";
}

double set_power_mode(const char* mode) {
    if (!mode) return -1.0;
    if (strcmp(mode, "eco") == 0 || strcmp(mode, "low") == 0) {
        g_power_mode = 0;
        g_idle_sleep_ms = 50;
        return 0.0;
    } else if (strcmp(mode, "balanced") == 0 || strcmp(mode, "normal") == 0) {
        g_power_mode = 1;
        g_idle_sleep_ms = 15;
        return 0.0;
    } else if (strcmp(mode, "turbo") == 0 || strcmp(mode, "high") == 0) {
        g_power_mode = 2;
        g_idle_sleep_ms = 2;
        return 0.0;
    }
    return -1.0;
}

const char* power_stats(void) {
    char* out = metor_next_str_slot();
    snprintf(out, 4096,
             "{\"mode\":\"%s\",\"requests\":%llu,\"idle_cycles\":%llu,\"idle_sleep_ms\":%u,\"cpu_budget_pct\":%u,\"max_memory_mb\":%u,\"max_threads\":%u}",
             power_mode(), g_total_requests, g_idle_cycles, g_idle_sleep_ms,
             g_cpu_budget_pct, g_max_memory_mb, g_max_threads);
    return out;
}

double sleep_ms(double ms) {
    if (!isfinite(ms) || ms <= 0.0) return 0.0;
    if (ms > 60000.0) ms = 60000.0;
    METOR_SLEEP_MS((unsigned int)ms);
    return 0.0;
}

double cpu_yield(void) {
    METOR_YIELD();
    return 0.0;
}

/* =========================================================================
 * Security & Crypto Built-ins
 * ========================================================================= */
/* Constant-time string comparison to resist timing side-channels */
int secure_eq(const char* a, const char* b) {
    if (!a || !b) return 0;
    size_t la = strlen(a);
    size_t lb = strlen(b);
    size_t maxl = la > lb ? la : lb;
    unsigned char diff = (unsigned char)(la ^ lb);
    for (size_t i = 0; i < maxl; i++) {
        unsigned char ca = i < la ? (unsigned char)a[i] : 0;
        unsigned char cb = i < lb ? (unsigned char)b[i] : 0;
        diff |= (unsigned char)(ca ^ cb);
    }
    return diff == 0;
}

/* FNV-1a 32-bit hash */
double hash_fnv(const char* s) {
    if (!s) return 0.0;
    unsigned int h = 2166136261u;
    while (*s) {
        h ^= (unsigned char)(*s++);
        h *= 16777619u;
    }
    return (double)h;
}

/* HTML escaper to prevent XSS */
const char* escape_html(const char* input) {
    char* out = metor_next_str_slot();
    if (!input) return out;
    size_t j = 0;
    for (size_t i = 0; input[i] && j < 4080; i++) {
        switch (input[i]) {
            case '<': memcpy(out + j, "&lt;", 4); j += 4; break;
            case '>': memcpy(out + j, "&gt;", 4); j += 4; break;
            case '&': memcpy(out + j, "&amp;", 5); j += 5; break;
            case '"': memcpy(out + j, "&quot;", 6); j += 6; break;
            case '\'': memcpy(out + j, "&#39;", 5); j += 5; break;
            default: out[j++] = input[i]; break;
        }
    }
    out[j] = '\0';
    return out;
}

/* Path sanitizer blocking traversal attempts */
const char* safe_path(const char* p) {
    char* out = metor_next_str_slot();
    if (!p) return "";
    if (strstr(p, "..") != NULL || strchr(p, '\0') == NULL) {
        return "";
    }
    size_t j = 0;
    for (size_t i = 0; p[i] && j < 4094; i++) {
        char c = p[i];
        if (c == '\\') c = '/';
        if (c == ':' || (unsigned char)c < 32) continue;
        out[j++] = c;
    }
    out[j] = '\0';
    return out;
}

const char* env_get(const char* key) {
    if (!key || !*key) return "";
    const char* val = getenv(key);
    return val ? val : "";
}

double env_set(const char* key, const char* val) {
    if (!key || !*key || !val) return -1.0;
#ifdef _WIN32
    return _putenv_s(key, val) == 0 ? 0.0 : -1.0;
#else
    return setenv(key, val, 1) == 0 ? 0.0 : -1.0;
#endif
}

/* =========================================================================
 * Assertions & Built-in Test Support
 * ========================================================================= */
static int g_test_failures = 0;

double metor_assert(int cond, const char* msg) {
    if (!cond) {
        g_test_failures++;
        fprintf(stderr, "  [FAIL] %s\n", msg && *msg ? msg : "Assertion failed");
        fflush(stderr);
        return 0.0;
    }
    return 1.0;
}

double metor_assert_eq_num(double a, double b, const char* msg) {
    if (fabs(a - b) > 1e-9) {
        g_test_failures++;
        fprintf(stderr, "  [FAIL] %s (expected %g, got %g)\n",
                msg && *msg ? msg : "assert_eq failed", b, a);
        fflush(stderr);
        return 0.0;
    }
    return 1.0;
}

double metor_assert_eq_str(const char* a, const char* b, const char* msg) {
    if (!a) a = "";
    if (!b) b = "";
    if (strcmp(a, b) != 0) {
        g_test_failures++;
        fprintf(stderr, "  [FAIL] %s (expected \"%s\", got \"%s\")\n",
                msg && *msg ? msg : "assert_eq failed", b, a);
        fflush(stderr);
        return 0.0;
    }
    return 1.0;
}

int metor_test_failures(void) {
    return g_test_failures;
}

/* =========================================================================
 * File System Built-ins (capability: fs, guarded against path traversal)
 * ========================================================================= */
const char* file_read(const char* raw_path) {
    char* out = metor_next_str_slot();
    const char* p = safe_path(raw_path);
    if (!p || !*p) return "";
    FILE* f = fopen(p, "rb");
    if (!f) return "";
    size_t n = fread(out, 1, 4095, f);
    out[n] = '\0';
    fclose(f);
    return out;
}

double file_write(const char* raw_path, const char* content) {
    const char* p = safe_path(raw_path);
    if (!p || !*p) return -1.0;
    FILE* f = fopen(p, "wb");
    if (!f) return -1.0;
    if (content) {
        size_t len = strlen(content);
        if (fwrite(content, 1, len, f) != len) {
            fclose(f);
            return -1.0;
        }
    }
    fclose(f);
    return 0.0;
}

double file_append(const char* raw_path, const char* content) {
    const char* p = safe_path(raw_path);
    if (!p || !*p) return -1.0;
    FILE* f = fopen(p, "ab");
    if (!f) return -1.0;
    if (content) {
        size_t len = strlen(content);
        if (fwrite(content, 1, len, f) != len) {
            fclose(f);
            return -1.0;
        }
    }
    fclose(f);
    return 0.0;
}

int file_exists(const char* raw_path) {
    const char* p = safe_path(raw_path);
    if (!p || !*p) return 0;
    FILE* f = fopen(p, "rb");
    if (!f) return 0;
    fclose(f);
    return 1;
}

/* =========================================================================
 * Time & Clock Built-ins
 * ========================================================================= */
static double g_start_time_ms = 0.0;

static double current_epoch_ms(void) {
#ifdef _WIN32
    FILETIME ft;
    GetSystemTimeAsFileTime(&ft);
    unsigned long long t = ((unsigned long long)ft.dwHighDateTime << 32) | ft.dwLowDateTime;
    /* Convert 100ns intervals since 1601 to ms since 1970 */
    return (double)((t - 116444736000000000ULL) / 10000ULL);
#else
    struct timeval tv;
    gettimeofday(&tv, NULL);
    return (double)tv.tv_sec * 1000.0 + (double)tv.tv_usec / 1000.0;
#endif
}

double now_ms(void) {
    return current_epoch_ms();
}

double uptime_ms(void) {
    if (g_start_time_ms == 0.0) g_start_time_ms = current_epoch_ms();
    return current_epoch_ms() - g_start_time_ms;
}

const char* timestamp_iso(void) {
    char* out = metor_next_str_slot();
    time_t now = time(NULL);
    struct tm* tm_info = gmtime(&now);
    if (!tm_info) return "";
    strftime(out, 64, "%Y-%m-%dT%H:%M:%SZ", tm_info);
    return out;
}

/* =========================================================================
 * Math Built-ins
 * ========================================================================= */
double math_sqrt(double x)  { return x >= 0.0 ? sqrt(x) : 0.0; }
double math_abs(double x)   { return fabs(x); }
double math_floor(double x) { return floor(x); }
double math_ceil(double x)  { return ceil(x); }
double math_round(double x) { return floor(x + 0.5); }
double math_pow(double a, double b) { return pow(a, b); }
double math_min(double a, double b) { return a < b ? a : b; }
double math_max(double a, double b) { return a > b ? a : b; }
double math_rand(void) {
    static int seeded = 0;
    if (!seeded) { srand((unsigned int)time(NULL)); seeded = 1; }
    return (double)rand() / (double)RAND_MAX;
}

/* =========================================================================
 * Extended String & URL Helpers
 * ========================================================================= */
int str_contains(const char* s, const char* sub) {
    if (!s || !sub) return 0;
    return strstr(s, sub) != NULL;
}

int str_starts_with(const char* s, const char* prefix) {
    if (!s || !prefix) return 0;
    size_t lp = strlen(prefix);
    return strncmp(s, prefix, lp) == 0;
}

int str_ends_with(const char* s, const char* suffix) {
    if (!s || !suffix) return 0;
    size_t ls = strlen(s);
    size_t lf = strlen(suffix);
    if (lf > ls) return 0;
    return strcmp(s + (ls - lf), suffix) == 0;
}

const char* str_upper(const char* s) {
    char* out = metor_next_str_slot();
    if (!s) return out;
    size_t i = 0;
    while (s[i] && i < 4095) { out[i] = (char)toupper((unsigned char)s[i]); i++; }
    out[i] = '\0';
    return out;
}

const char* str_lower(const char* s) {
    char* out = metor_next_str_slot();
    if (!s) return out;
    size_t i = 0;
    while (s[i] && i < 4095) { out[i] = (char)tolower((unsigned char)s[i]); i++; }
    out[i] = '\0';
    return out;
}

const char* str_trim(const char* s) {
    char* out = metor_next_str_slot();
    if (!s) return out;
    while (*s && isspace((unsigned char)*s)) s++;
    size_t len = strlen(s);
    while (len > 0 && isspace((unsigned char)s[len - 1])) len--;
    if (len > 4095) len = 4095;
    memcpy(out, s, len);
    out[len] = '\0';
    return out;
}

const char* str_substr(const char* s, double start_f, double len_f) {
    char* out = metor_next_str_slot();
    if (!s || start_f < 0.0 || len_f <= 0.0) return out;
    size_t slen = strlen(s);
    size_t start = (size_t)start_f;
    if (start >= slen) return out;
    size_t n = (size_t)len_f;
    if (start + n > slen) n = slen - start;
    if (n > 4095) n = 4095;
    memcpy(out, s + start, n);
    out[n] = '\0';
    return out;
}

const char* str_replace(const char* s, const char* from, const char* to) {
    char* out = metor_next_str_slot();
    if (!s || !from || !*from) return s ? s : "";
    if (!to) to = "";
    size_t flen = strlen(from);
    size_t tlen = strlen(to);
    size_t j = 0;
    const char* p = s;
    while (*p && j < 4094) {
        if (strncmp(p, from, flen) == 0 && j + tlen < 4095) {
            memcpy(out + j, to, tlen);
            j += tlen;
            p += flen;
        } else {
            out[j++] = *p++;
        }
    }
    out[j] = '\0';
    return out;
}

const char* url_encode(const char* s) {
    char* out = metor_next_str_slot();
    if (!s) return out;
    static const char hex[] = "0123456789ABCDEF";
    size_t j = 0;
    for (size_t i = 0; s[i] && j < 4090; i++) {
        unsigned char c = (unsigned char)s[i];
        if (isalnum(c) || c == '-' || c == '_' || c == '.' || c == '~') {
            out[j++] = (char)c;
        } else {
            out[j++] = '%';
            out[j++] = hex[(c >> 4) & 0xF];
            out[j++] = hex[c & 0xF];
        }
    }
    out[j] = '\0';
    return out;
}

/* =========================================================================
 * Interactive I/O & Process Helpers (capability: io)
 * ========================================================================= */
const char* input_line(const char* prompt) {
    char* out = metor_next_str_slot();
    if (prompt && *prompt) {
        printf("%s", prompt);
        fflush(stdout);
    }
    if (!fgets(out, 4096, stdin)) return "";
    size_t len = strlen(out);
    while (len > 0 && (out[len - 1] == '\n' || out[len - 1] == '\r')) {
        out[--len] = '\0';
    }
    return out;
}

double exit_code(double code) {
    exit((int)code);
    return 0.0;
}

/* =========================================================================
 * Dynamic Array Mutation
 * ========================================================================= */
MetorArray arr_push(MetorArray arr, double val) {
    size_t new_len = arr.len + 1;
    double* buf = (double*)calloc(new_len, sizeof(double));
    if (buf) {
        if (arr.data && arr.len > 0) {
            memcpy(buf, arr.data, arr.len * sizeof(double));
        }
        buf[arr.len] = val;
    }
    MetorArray out = {buf, buf ? new_len : 0};
    return out;
}

/* =========================================================================
 * Tensor & JSON Engine
 * ========================================================================= */
MetorArray matmul(MetorArray A, MetorArray B, double rows_f, double cols_f) {
    MetorArray empty = {NULL, 0};
    if (!A.data || !B.data || !isfinite(rows_f) || !isfinite(cols_f)) return empty;
    if (rows_f <= 0.0 || cols_f <= 0.0 || rows_f > 4096.0 || cols_f > 4096.0) return empty;
    size_t rows = (size_t)rows_f;
    size_t cols = (size_t)cols_f;
    if (rows > SIZE_MAX / cols) return empty;
    size_t count = rows * cols;
    if (count > A.len || count > B.len) return empty;

    double* result = (double*)calloc(count, sizeof(double));
    if (!result) return empty;
    for (size_t i = 0; i < rows; i++) {
        for (size_t j = 0; j < cols; j++) {
            double sum = 0.0;
            for (size_t k = 0; k < cols; k++) {
                sum += A.data[i * cols + k] * B.data[k * cols + j];
            }
            result[i * cols + j] = sum;
        }
    }
    MetorArray out = {result, count};
    return out;
}

const char* json_get(const char* json, const char* key) {
    char* result = metor_next_str_slot();
    if (!json || !key || !*key) return result;

    size_t key_len = strlen(key);
    const char* p = json;
    while ((p = strchr(p, '"')) != NULL) {
        const char* kstart = p + 1;
        if (strncmp(kstart, key, key_len) == 0 && kstart[key_len] == '"') {
            const char* after = kstart + key_len + 1;
            while (*after && isspace((unsigned char)*after)) after++;
            if (*after == ':') {
                after++;
                while (*after && isspace((unsigned char)*after)) after++;
                if (*after == '"') {
                    after++;
                    size_t out = 0;
                    while (*after && out < 4095) {
                        if (*after == '\\' && after[1] != '\0') {
                            after++;
                            switch (*after) {
                                case 'n': result[out++] = '\n'; break;
                                case 'r': result[out++] = '\r'; break;
                                case 't': result[out++] = '\t'; break;
                                default: result[out++] = *after; break;
                            }
                            after++;
                        } else if (*after == '"') {
                            break;
                        } else {
                            result[out++] = *after++;
                        }
                    }
                    result[out] = '\0';
                    return result;
                } else {
                    size_t out = 0;
                    while (*after && *after != ',' && *after != '}' && *after != ']' &&
                           !isspace((unsigned char)*after) && out < 4095) {
                        result[out++] = *after++;
                    }
                    result[out] = '\0';
                    return result;
                }
            }
        }
        p = kstart;
    }
    return result;
}

/* =========================================================================
 * HTTP Request / Response Engine
 * ========================================================================= */
const char* req_method(void) { return g_req_method; }
const char* req_path(void)   { return g_req_path; }
const char* req_body(void)   { return g_req_body; }

static void parse_http_request(const char* raw) {
    g_req_method[0] = '\0';
    g_req_path[0] = '\0';
    g_req_body[0] = '\0';
    if (!raw || !*raw) return;

    const char* sp1 = strchr(raw, ' ');
    if (sp1) {
        size_t mlen = (size_t)(sp1 - raw);
        if (mlen >= sizeof(g_req_method)) mlen = sizeof(g_req_method) - 1;
        memcpy(g_req_method, raw, mlen);
        g_req_method[mlen] = '\0';

        const char* pstart = sp1 + 1;
        const char* sp2 = strpbrk(pstart, " ?\r\n");
        size_t plen = sp2 ? (size_t)(sp2 - pstart) : strlen(pstart);
        if (plen >= sizeof(g_req_path)) plen = sizeof(g_req_path) - 1;
        memcpy(g_req_path, pstart, plen);
        g_req_path[plen] = '\0';
    }

    const char* body = strstr(raw, "\r\n\r\n");
    if (body) {
        snprintf(g_req_body, sizeof(g_req_body), "%s", body + 4);
    }
}

double send_http(const char* response) {
    if (current_client_socket == METOR_INVALID_SOCKET || !response) {
        return -1.0;
    }
    size_t total = strlen(response);
    size_t sent = 0;
    while (sent < total) {
        long n = (long)METOR_SEND(current_client_socket, response + sent, total - sent);
        if (n <= 0) return -1.0;
        sent += (size_t)n;
    }
    g_response_sent = 1;
    return 0.0;
}

double http_response(double status_f, const char* content_type, const char* body) {
    int status = (int)status_f;
    const char* reason = "OK";
    if (status == 201) reason = "Created";
    else if (status == 400) reason = "Bad Request";
    else if (status == 401) reason = "Unauthorized";
    else if (status == 403) reason = "Forbidden";
    else if (status == 404) reason = "Not Found";
    else if (status == 429) reason = "Too Many Requests";
    else if (status >= 500) reason = "Internal Server Error";

    if (!content_type || !*content_type) content_type = "text/plain; charset=utf-8";
    if (!body) body = "";
    size_t blen = strlen(body);

    char header[1024];
    if (g_security_headers) {
        snprintf(header, sizeof(header),
                 "HTTP/1.1 %d %s\r\n"
                 "Content-Type: %s\r\n"
                 "Content-Length: %zu\r\n"
                 "X-Content-Type-Options: nosniff\r\n"
                 "X-Frame-Options: DENY\r\n"
                 "Referrer-Policy: no-referrer\r\n"
                 "Cache-Control: no-store\r\n"
                 "Connection: close\r\n\r\n",
                 status, reason, content_type, blen);
    } else {
        snprintf(header, sizeof(header),
                 "HTTP/1.1 %d %s\r\n"
                 "Content-Type: %s\r\n"
                 "Content-Length: %zu\r\n"
                 "Connection: close\r\n\r\n",
                 status, reason, content_type, blen);
    }
    if (send_http(header) < 0.0) return -1.0;
    if (blen > 0) return send_http(body);
    return 0.0;
}

static int check_rate_limit(void) {
    if (g_rate_limit_per_min == 0) return 1;
    time_t now = time(NULL);
    if (now - g_window_start >= 60) {
        g_window_start = now;
        g_window_count = 0;
    }
    g_window_count++;
    return g_window_count <= g_rate_limit_per_min;
}

static void apply_socket_timeouts(metor_socket_t fd) {
#ifdef _WIN32
    DWORD tv = (DWORD)g_socket_timeout_ms;
    setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, (const char*)&tv, sizeof(tv));
    setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, (const char*)&tv, sizeof(tv));
#else
    struct timeval tv;
    tv.tv_sec = (long)(g_socket_timeout_ms / 1000);
    tv.tv_usec = (long)((g_socket_timeout_ms % 1000) * 1000);
    setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, (const char*)&tv, sizeof(tv));
    setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, (const char*)&tv, sizeof(tv));
#endif
}

#if defined(__GNUC__) || defined(__clang__)
__attribute__((weak))
#endif
double handle_req(void) {
    return http_response(404, "application/json", "{\"error\":\"No route handler defined\"}");
}

double serve(double port_float) {
    if (!isfinite(port_float) || port_float < 1.0 || port_float > 65535.0) {
        fprintf(stderr, "Invalid port: %f\n", port_float);
        return -1.0;
    }
    int port = (int)port_float;

#ifdef _WIN32
    WSADATA wsa_data;
    if (WSAStartup(MAKEWORD(2, 2), &wsa_data) != 0) {
        fprintf(stderr, "WSAStartup failed\n");
        return -1.0;
    }
#endif

    metor_socket_t server_fd = socket(AF_INET, SOCK_STREAM, 0);
    if (server_fd == METOR_INVALID_SOCKET) {
        perror("socket failed");
        return -1.0;
    }

    int opt = 1;
    setsockopt(server_fd, SOL_SOCKET, SO_REUSEADDR, (const char*)&opt, sizeof(opt));
#ifdef SO_REUSEPORT
    setsockopt(server_fd, SOL_SOCKET, SO_REUSEPORT, (const char*)&opt, sizeof(opt));
#endif

    struct sockaddr_in address;
    memset(&address, 0, sizeof(address));
    address.sin_family = AF_INET;
    address.sin_addr.s_addr = htonl(INADDR_ANY);
    address.sin_port = htons((unsigned short)port);

    if (bind(server_fd, (struct sockaddr*)&address, sizeof(address)) < 0) {
        perror("bind failed");
        METOR_CLOSE_SOCKET(server_fd);
        return -1.0;
    }
    if (listen(server_fd, 64) < 0) {
        perror("listen failed");
        METOR_CLOSE_SOCKET(server_fd);
        return -1.0;
    }

    printf("\n[Metor Engine] Live on http://localhost:%d | power=%s (idle_sleep=%ums) | security=ON (headers=%s, rate_limit=%u/min)\n",
           port, power_mode(), g_idle_sleep_ms, g_security_headers ? "on" : "off", g_rate_limit_per_min);
    fflush(stdout);

    while (1) {
        /* Power-aware wait using select() so idle CPU sleeps cleanly */
        fd_set readfds;
        FD_ZERO(&readfds);
        FD_SET(server_fd, &readfds);
        struct timeval wait_tv;
        unsigned int sleep_ms_val = g_idle_sleep_ms > 0 ? g_idle_sleep_ms : 1;
        wait_tv.tv_sec = (long)(sleep_ms_val / 1000);
        wait_tv.tv_usec = (long)((sleep_ms_val % 1000) * 1000);

        int ready = select((int)(server_fd + 1), &readfds, NULL, NULL, &wait_tv);
        if (ready == 0) {
            g_idle_cycles++;
            continue;
        }
        if (ready < 0) {
            METOR_SLEEP_MS(5);
            continue;
        }

        metor_socket_t client_fd = accept(server_fd, NULL, NULL);
        if (client_fd == METOR_INVALID_SOCKET) continue;

        apply_socket_timeouts(client_fd);
        current_client_socket = client_fd;
        g_response_sent = 0;

        memset(g_req_raw, 0, sizeof(g_req_raw));
        size_t max_read = g_max_request_bytes < sizeof(g_req_raw) - 1
                              ? g_max_request_bytes
                              : sizeof(g_req_raw) - 1;
        long n = (long)METOR_RECV(current_client_socket, g_req_raw, max_read);
        if (n > 0) {
            g_req_raw[n] = '\0';
        } else {
            g_req_raw[0] = '\0';
        }

        snprintf(global_request_body, sizeof(global_request_body), "%s", g_req_raw);
        parse_http_request(g_req_raw);
        g_total_requests++;

        if (!check_rate_limit()) {
            http_response(429, "application/json", "{\"error\":\"Rate limit exceeded\"}");
        } else {
            handle_req();
            if (!g_response_sent) {
                http_response(200, "text/plain; charset=utf-8", "OK");
            }
        }

        METOR_CLOSE_SOCKET(current_client_socket);
        current_client_socket = METOR_INVALID_SOCKET;
    }
    return 0.0;
}
"#;
