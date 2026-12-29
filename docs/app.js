// Metor 2 Documentation Interactivity

const COMPONENTS = [
  // Core (7)
  { name: "std/fs", cat: "core", desc: "Path-traversal-guarded file read, write, append, and exists checks." },
  { name: "std/math", cat: "core", desc: "sqrt, abs, floor, ceil, round, pow, min, and max helpers." },
  { name: "std/str", cat: "core", desc: "len, contains, starts_with, ends_with, upper, lower, trim, replace." },
  { name: "std/time", cat: "core", desc: "Epoch milliseconds, uptime tracking, and ISO-8601 timestamps." },
  { name: "std/io", cat: "core", desc: "Interactive input_line and process exit_code helpers (io capability)." },
  { name: "std/crypto", cat: "security", desc: "Constant-time secure_eq, FNV hash, HTML escaper, and safe_path." },
  { name: "std/power", cat: "power", desc: "Control eco/balanced/turbo modes, power_stats, sleep, and cpu_yield." },

  // Server-Room & Infrastructure (15)
  { name: "std/router", cat: "server", desc: "HTTP JSON/text/404/405/429 responses and request method/path helpers." },
  { name: "std/auth", cat: "security", desc: "Constant-time API key verification, token length check, and fingerprints." },
  { name: "std/ratelimit", cat: "server", desc: "Request throttling, retry-after backoff, and status JSON payloads." },
  { name: "std/logger", cat: "server", desc: "Structured JSON logs (INFO, WARN, ERROR, AUDIT) with ISO timestamps." },
  { name: "std/metrics", cat: "server", desc: "Uptime JSON, power telemetry, and Prometheus-style gauge formatting." },
  { name: "std/health", cat: "server", desc: "Liveness (/healthz) and readiness probes for load balancers." },
  { name: "std/cache", cat: "server", desc: "Namespaced key hashing, TTL freshness checks, and HIT/MISS headers." },
  { name: "std/config", cat: "server", desc: "Safe environment config loader with fallbacks and port validation." },
  { name: "std/firewall", cat: "security", desc: "Path sanitization, XSS escaping, method allowlist, and size limits." },
  { name: "std/cluster", cat: "server", desc: "Node/rack/role info, leader checks, and heartbeat timeout checks." },
  { name: "std/thermal", cat: "power", desc: "Rack temperature alerts and automatic eco/balanced/turbo throttling." },
  { name: "std/ups", cat: "power", desc: "Backup battery power-shedding and graceful shutdown policies." },
  { name: "std/queue", cat: "server", desc: "Job envelopes, exponential retry backoff, and backpressure checks." },
  { name: "std/db", cat: "server", desc: "SQL identifier safety checks and connection pool sizing budgets." },
  { name: "std/scheduler", cat: "server", desc: "Power-aware idle sleep and interval-based task tick checks." },
];

const catLabel = {
  core: "Core",
  server: "Server-Room",
  security: "Security",
  power: "Power",
};

const grid = document.getElementById("compGrid");
const pills = document.querySelectorAll("#filterPills .pill");
const searchInput = document.getElementById("compSearch");
let activeCat = "all";

function renderComponents() {
  const q = (searchInput.value || "").trim().toLowerCase();
  const items = COMPONENTS.filter((c) => {
    const matchesCat = activeCat === "all" || c.cat === activeCat;
    const matchesQ = !q || c.name.toLowerCase().includes(q) || c.desc.toLowerCase().includes(q);
    return matchesCat && matchesQ;
  });

  if (items.length === 0) {
    grid.innerHTML = `<p style="color:#57534e;grid-column:1/-1;text-align:center;">No components match "${q}".</p>`;
    return;
  }

  grid.innerHTML = items
    .map(
      (c) => `
    <div class="comp-card">
      <div class="comp-top">
        <span class="comp-name">${c.name}</span>
        <span class="comp-cat">${catLabel[c.cat]}</span>
      </div>
      <p>${c.desc}</p>
    </div>`
    )
    .join("");
}

pills.forEach((pill) => {
  pill.addEventListener("click", () => {
    pills.forEach((p) => p.classList.remove("active"));
    pill.classList.add("active");
    activeCat = pill.dataset.cat;
    renderComponents();
  });
});

searchInput.addEventListener("input", renderComponents);
renderComponents();

// Hero code tabs
const tabs = document.querySelectorAll(".code-tabs .tab");
const panes = document.querySelectorAll(".code-pane");
tabs.forEach((tab) => {
  tab.addEventListener("click", () => {
    tabs.forEach((t) => t.classList.remove("active"));
    panes.forEach((p) => p.classList.remove("active"));
    tab.classList.add("active");
    document.getElementById(`tab-${tab.dataset.tab}`).classList.add("active");
  });
});

// Copy buttons
function flashCopied(btn) {
  const old = btn.textContent;
  btn.textContent = "Copied!";
  setTimeout(() => (btn.textContent = old), 1400);
}

const heroCopyBtn = document.getElementById("heroCopyBtn");
if (heroCopyBtn) {
  heroCopyBtn.addEventListener("click", async () => {
    const activePane = document.querySelector(".code-pane.active");
    if (!activePane) return;
    await navigator.clipboard.writeText(activePane.innerText);
    flashCopied(heroCopyBtn);
  });
}

document.querySelectorAll("[data-copy-target]").forEach((btn) => {
  btn.addEventListener("click", async () => {
    const target = document.getElementById(btn.dataset.copyTarget);
    if (!target) return;
    await navigator.clipboard.writeText(target.innerText);
    flashCopied(btn);
  });
});

// Mobile nav toggle
const navToggle = document.getElementById("navToggle");
const navLinks = document.getElementById("navLinks");
if (navToggle && navLinks) {
  navToggle.addEventListener("click", () => {
    navLinks.classList.toggle("open");
  });
}
