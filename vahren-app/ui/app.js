"use strict";

// Real Tauri v2 IPC bridge (CSP sets connect-src 'none'; zero outbound network).
const invoke = (cmd, args = {}) => {
  if (!window.__TAURI__ || !window.__TAURI__.core || !window.__TAURI__.core.invoke) {
    return Promise.reject(new Error("Vahren desktop IPC runtime unavailable."));
  }
  return window.__TAURI__.core.invoke(cmd, args);
};

const state = {
  status: null,
  uiMode: "calm", // "calm" | "proof"
  activeTab: "inner-hearth",
  listSubView: "active", // "active" | "trash"
  records: [],
  trashedRecords: [],
  detachedPbee: [],
  attachments: [],
  selectedId: null,
  draftTitle: "",
  draftBody: "",
  draftUsePbee: false,
  dirty: false,
  saveStatusText: "",
  searchQuery: "",
  diskProof: null,
  transientGuide: null,
  aiStatus: null,
  exportedShards: [],
  modal: null, // null | { type: 'recovery', report, shardPaths } | { type: 'shred', id, title } | { type: 'unpair', count }
  lastFocusEl: null,
  busy: false,
  authError: "",
};

let autoSaveTimer = null;
let lastActivityMs = Date.now();

const REAL_TABS = [
  { id: "inner-hearth", calm: "Inner Hearth", proof: "Inner Hearth", calmTag: "Private", proofTag: "INCINERATE", tagClass: "gold" },
  { id: "family-estate", calm: "Family & Life", proof: "Family & Life", calmTag: "Family", proofTag: "BEQUEATH", tagClass: "emerald" },
  { id: "home-box", calm: "USB Safety Key", proof: "Home Box (PBEE)", calmTag: "", proofTag: "Tier-0", tagClass: "" },
  { id: "heirloom", calm: "Family Handoff", proof: "Heirloom Plan", calmTag: "", proofTag: "3-of-5", tagClass: "" },
  { id: "local-ai", calm: "Private Reflection", proof: "Local AI", calmTag: "", proofTag: "127.0.0.1", tagClass: "" },
  { id: "security", calm: "Security & Import", proof: "Vault & Decoy", calmTag: "", proofTag: "Argon2id", tagClass: "" },
];

const DECOY_TABS = [
  { id: "decoy-notes", label: "Notes" },
  { id: "decoy-packing", label: "Packing" },
  { id: "decoy-recipes", label: "Recipes" },
];

function esc(str) {
  return String(str ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function fmtDate(epochSecs) {
  if (!epochSecs) return "Just now";
  const d = new Date(epochSecs * 1000);
  return d.toLocaleString(undefined, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
}

function fmtBytes(n) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MB`;
}

function measureStrength(pw) {
  let score = 0;
  if (pw.length >= 6) score += 20;
  if (pw.length >= 12) score += 25;
  if (pw.length >= 18) score += 20;
  if (/[A-Z]/.test(pw) && /[a-z]/.test(pw)) score += 15;
  if (/\d/.test(pw) || /[^A-Za-z0-9]/.test(pw)) score += 20;
  if (score < 40) return { pct: Math.max(15, score), label: "Weak — use a longer memorable phrase", color: "#f43f5e" };
  if (score < 75) return { pct: score, label: "Good — adding another word makes it stronger", color: "#d9ab54" };
  return { pct: 100, label: "Strong passphrase", color: "#10b981" };
}

function showToast(message, kind = "info", action = null) {
  const root = document.getElementById("toast-root");
  const el = document.createElement("div");
  el.className = `toast ${kind}`;
  const span = document.createElement("span");
  span.textContent = message;
  el.appendChild(span);

  if (action) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "btn btn-sm";
    btn.style.minHeight = "34px";
    btn.textContent = action.label;
    btn.addEventListener("click", () => {
      action.onClick();
      el.remove();
    });
    el.appendChild(btn);
  }
  root.appendChild(el);
  setTimeout(() => {
    el.remove();
  }, action ? 5500 : 3800);
}

function syncBodyAura() {
  const s = state.status;
  if (!s || !s.unlocked) {
    document.body.setAttribute("data-aura", "local");
    document.body.setAttribute("data-mode", "calm");
    return;
  }
  if (s.mode === "decoy") {
    document.body.setAttribute("data-aura", "decoy");
    document.body.setAttribute("data-mode", "calm");
    return;
  }
  document.body.setAttribute("data-mode", state.uiMode);
  if (s.paired_token_dir && s.token_dir_connected) {
    document.body.setAttribute("data-aura", "pbee");
  } else if (s.paired_token_dir && !s.token_dir_connected) {
    document.body.setAttribute("data-aura", "detached");
  } else {
    document.body.setAttribute("data-aura", "local");
  }
}

function isJournalTab(tabId) {
  return (
    tabId === "inner-hearth" ||
    tabId === "family-estate" ||
    tabId === "decoy-notes" ||
    tabId === "decoy-packing" ||
    tabId === "decoy-recipes"
  );
}

function updateSaveIndicator(text, cls = "") {
  state.saveStatusText = text;
  const el = document.getElementById("saveStatus");
  if (el) {
    el.textContent = text;
    el.className = `save-status ${cls}`;
  }
}

function scheduleAutoSave() {
  state.dirty = true;
  updateSaveIndicator("Unsaved changes…", "dirty");
  if (autoSaveTimer) clearTimeout(autoSaveTimer);
  autoSaveTimer = setTimeout(() => {
    if (state.dirty && state.status && state.status.unlocked && isJournalTab(state.activeTab)) {
      if (state.draftTitle.trim() || state.draftBody.trim()) {
        flushSaveSilent();
      }
    }
  }, 1500);
}

async function flushSaveSilent() {
  if (autoSaveTimer) {
    clearTimeout(autoSaveTimer);
    autoSaveTimer = null;
  }
  if (!state.dirty || !state.status || !state.status.unlocked || !isJournalTab(state.activeTab)) {
    return true;
  }
  if (!state.draftTitle.trim() && !state.draftBody.trim()) {
    state.dirty = false;
    updateSaveIndicator("", "");
    return true;
  }
  if (state.listSubView === "trash") {
    state.dirty = false;
    return true;
  }
  updateSaveIndicator("Encrypting to disk…", "dirty");
  try {
    const saved = await invoke("save_entry", {
      chamber: state.activeTab,
      existingId: state.selectedId,
      title: state.draftTitle,
      body: state.draftBody,
      usePbee: state.draftUsePbee,
    });
    state.selectedId = saved.id;
    state.dirty = false;
    const res = await invoke("list_chamber", { chamber: state.activeTab });
    state.records = res.records || [];
    state.trashedRecords = res.trashed_records || [];
    state.detachedPbee = res.detached_pbee_records || [];
    updateListScrollOnly();
    updateSaveIndicator("Encrypted on disk", "saved");
    if (state.uiMode === "proof") {
      await refreshDiskProof();
      renderProofBoxOnly();
    }
    return true;
  } catch (err) {
    updateSaveIndicator("Auto-save failed", "dirty");
    showToast(String(err), "error");
    return false;
  }
}

async function refreshStatusAndView() {
  state.status = await invoke("vault_status");
  if (state.status.unlocked) {
    if (state.status.mode === "decoy") {
      if (!DECOY_TABS.some((t) => t.id === state.activeTab)) {
        state.activeTab = "decoy-notes";
      }
    } else if (!REAL_TABS.some((t) => t.id === state.activeTab)) {
      state.activeTab = "inner-hearth";
    }
    if (isJournalTab(state.activeTab)) {
      await loadActiveChamber();
    }
    if (state.status.mode === "real" && !state.aiStatus) {
      invoke("probe_local_ai")
        .then((res) => {
          state.aiStatus = res;
          if (state.activeTab === "local-ai") render();
        })
        .catch(() => {});
    }
  }
  syncBodyAura();
  render();
}

async function loadActiveChamber() {
  const res = await invoke("list_chamber", { chamber: state.activeTab });
  state.records = res.records || [];
  state.trashedRecords = res.trashed_records || [];
  state.detachedPbee = res.detached_pbee_records || [];
  state.transientGuide = null;

  const pool = state.listSubView === "trash" ? state.trashedRecords : state.records;
  if (state.selectedId) {
    const found = pool.find((r) => r.id === state.selectedId);
    if (found) {
      loadRecordIntoEditor(found);
      await loadRecordSideData();
      return;
    }
  }
  if (pool.length > 0) {
    loadRecordIntoEditor(pool[0]);
    await loadRecordSideData();
  } else {
    startNewDraft();
  }
}

function loadRecordIntoEditor(rec) {
  state.selectedId = rec.id;
  state.draftTitle = rec.title;
  state.draftBody = rec.body;
  state.draftUsePbee = Boolean(rec.pbee_sealed);
  state.dirty = false;
  state.saveStatusText = "Encrypted on disk";
}

function startNewDraft() {
  state.selectedId = null;
  state.draftTitle = "";
  state.draftBody = "";
  state.draftUsePbee =
    state.activeTab === "inner-hearth" &&
    Boolean(state.status && state.status.token_dir_connected);
  state.dirty = false;
  state.saveStatusText = "";
  state.attachments = [];
  state.diskProof = null;
  state.transientGuide = null;
}

async function loadRecordSideData() {
  if (!state.selectedId || !isJournalTab(state.activeTab)) {
    state.attachments = [];
    state.diskProof = null;
    return;
  }
  try {
    state.attachments = await invoke("list_attachments", {
      chamber: state.activeTab,
      recordId: state.selectedId,
    });
  } catch {
    state.attachments = [];
  }
  await refreshDiskProof();
}

async function refreshDiskProof() {
  if (
    !state.selectedId ||
    !state.status ||
    state.status.mode !== "real" ||
    !isJournalTab(state.activeTab)
  ) {
    state.diskProof = null;
    return;
  }
  try {
    state.diskProof = await invoke("inspect_disk_proof", {
      chamber: state.activeTab,
      recordId: state.selectedId,
    });
  } catch {
    state.diskProof = null;
  }
}

function render() {
  syncBodyAura();
  const root = document.getElementById("app");
  if (!state.status) {
    root.innerHTML = `<div class="boot-state">Opening local sanctuary…</div>`;
    return;
  }
  if (!state.status.unlocked) {
    root.innerHTML = renderAuthScreen();
    bindAuthEvents();
    renderModal();
    return;
  }
  if (state.status.mode === "decoy") {
    root.innerHTML = renderDecoyWorkspace();
    bindWorkspaceEvents();
    renderModal();
    return;
  }
  root.innerHTML = renderRealWorkspace();
  bindWorkspaceEvents();
  renderModal();
}

function renderAuthScreen() {
  const s = state.status;
  const errHtml = state.authError
    ? `<div class="auth-error" role="alert">${esc(state.authError)}</div>`
    : "";

  if (!s.initialized) {
    return `
      <div class="auth-shell">
        <div class="auth-card">
          <div class="crest-row">
            <div class="crest-badge" aria-hidden="true">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9">
                <path d="M12 3l7 3v6c0 5-3.2 8.2-7 9-3.8-.8-7-4-7-9V6l7-3z"/>
              </svg>
            </div>
            <div>
              <h1 class="crest-title">Vahren</h1>
              <p class="crest-sub">v0.1.1 Local-First Encrypted Sanctuary</p>
            </div>
          </div>

          <div class="alpha-banner">
            <strong>Pre-Audit Local Alpha:</strong> Real local encryption runs on disk today, but this build has not yet completed an external security audit. Do not rely on alpha software for life-critical secrets prior to Audit #1.
          </div>

          <h2 class="auth-heading">Create your sanctuary.</h2>
          <p class="auth-copy">
            Everything stays encrypted on your own hardware. Zero accounts, zero cloud servers, zero trackers.
          </p>

          <form id="createForm">
            <div class="field">
              <label for="realPw">Sanctuary Passphrase</label>
              <div class="pw-wrap">
                <input id="realPw" class="input" type="password" autocomplete="new-password" placeholder="Choose a strong memorable phrase (6+ characters)" required />
                <button type="button" class="pw-toggle" data-toggle-pw="realPw">Show</button>
              </div>
              <div class="strength-meter" id="strengthMeter" aria-live="polite">
                <div class="strength-track"><div class="strength-fill" id="strengthFill" style="width:0%;"></div></div>
                <span id="strengthLabel">Use 3–4 unrelated words for best security</span>
              </div>
            </div>
            <div class="field">
              <label for="realPwConfirm">Confirm Passphrase</label>
              <div class="pw-wrap">
                <input id="realPwConfirm" class="input" type="password" autocomplete="new-password" placeholder="Repeat passphrase" required />
                <button type="button" class="pw-toggle" data-toggle-pw="realPwConfirm">Show</button>
              </div>
            </div>

            <details class="decoy-details">
              <summary>+ Optional: Add Travel Decoy Passphrase (Border Protection)</summary>
              <p style="margin:0 0 10px;font-size:12.5px;color:var(--text-muted);">
                Entering this separate passphrase opens an ordinary Personal Notes / Packing / Recipes notebook with zero indication that a deeper sanctuary exists.
              </p>
              <div class="field" style="margin-bottom:0;">
                <label for="decoyPw">Travel Decoy Passphrase (Optional)</label>
                <div class="pw-wrap">
                  <input id="decoyPw" class="input" type="password" autocomplete="new-password" placeholder="Leave blank to fill Slot 1 with random noise" />
                  <button type="button" class="pw-toggle" data-toggle-pw="decoyPw">Show</button>
                </div>
              </div>
            </details>

            ${errHtml}

            <button type="submit" class="btn btn-gold btn-full" ${state.busy ? "disabled" : ""}>
              ${state.busy ? "Deriving Argon2id Keys…" : "Create Encrypted Sanctuary"}
            </button>
          </form>

          <div class="auth-footer-actions">
            <button type="button" class="btn btn-sm" id="btnOpenVault">Open Existing Vault File…</button>
          </div>

          <div class="vault-meta-line">
            Vault location: ${esc(s.db_path)}<br/>
            Cipher: ${esc(s.kdf_summary)}
          </div>
        </div>
      </div>
    `;
  }

  return `
    <div class="auth-shell">
      <div class="auth-card">
        <div class="crest-row">
          <div class="crest-badge" aria-hidden="true">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9">
              <path d="M12 3l7 3v6c0 5-3.2 8.2-7 9-3.8-.8-7-4-7-9V6l7-3z"/>
            </svg>
          </div>
          <div>
            <h1 class="crest-title">Vahren</h1>
            <p class="crest-sub">Offline Encrypted Sanctuary</p>
          </div>
        </div>

        <h2 class="auth-heading">Enter your passphrase.</h2>
        <p class="auth-copy">
          Keys live strictly in memory while unlocked and are scrubbed immediately when locked.
        </p>

        <form id="unlockForm">
          <div class="field">
            <label for="unlockPw">Passphrase</label>
            <div class="pw-wrap">
              <input id="unlockPw" class="input" type="password" autocomplete="current-password" placeholder="Enter passphrase" autofocus required />
              <button type="button" class="pw-toggle" data-toggle-pw="unlockPw">Show</button>
            </div>
          </div>
          ${errHtml}
          <button type="submit" class="btn btn-primary btn-full" ${state.busy ? "disabled" : ""}>
            ${state.busy ? "Unlocking with Argon2id…" : "Unlock"}
          </button>
        </form>

        <div class="auth-footer-actions">
          <button type="button" class="btn btn-sm" id="btnOpenVault">Switch Vault…</button>
          <button type="button" class="btn btn-sm" id="btnNewVault">New Vault File…</button>
          <button type="button" class="btn btn-sm" id="btnHeirRecoveryLocked">Recover with 3 Shards…</button>
        </div>

        <div class="vault-meta-line">
          Vault: ${esc(s.db_path)}
        </div>
      </div>
    </div>
  `;
}

function renderRealWorkspace() {
  const s = state.status;
  const isProof = state.uiMode === "proof";
  let auraClass = "local";
  let auraLabel = isProof ? "Offline · Tier-1 XChaCha20" : "Offline & Private";
  if (s.paired_token_dir && s.token_dir_connected) {
    auraClass = "pbee";
    auraLabel = isProof ? "Home Box Connected · Tier-0 PBEE" : "USB Safety Key Connected";
  } else if (s.paired_token_dir && !s.token_dir_connected) {
    auraClass = "detached";
    auraLabel = isProof ? "Token Disconnected · Tier-0 Sealed" : "USB Safety Key Unplugged";
  }

  const navHtml = REAL_TABS.map((t) => {
    const active = state.activeTab === t.id ? "active" : "";
    const label = isProof ? t.proof : t.calm;
    const tagText = isProof ? t.proofTag : t.calmTag;
    const tagHtml = tagText ? `<span class="nav-tag ${t.tagClass}">${esc(tagText)}</span>` : "";
    return `<button type="button" class="nav-btn ${active}" data-tab="${t.id}">
      <span>${esc(label)}</span>
      ${tagHtml}
    </button>`;
  }).join("");

  return `
    <div class="workspace-shell">
      <aside class="sidebar">
        <div class="sidebar-brand">
          <div class="crest-badge" style="width:32px;height:32px;border-radius:9px;">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M12 3l7 3v6c0 5-3.2 8.2-7 9-3.8-.8-7-4-7-9V6l7-3z"/>
            </svg>
          </div>
          <div>
            <h1>Vahren</h1>
            <p>v0.1.1 Local Alpha</p>
          </div>
        </div>

        <div class="nav-group-label">Sanctuary</div>
        ${navHtml}

        <div class="sidebar-footer">
          <button type="button" class="btn btn-sm" id="btnExportMd">Export Markdown (.md)</button>
          <button type="button" class="btn btn-sm" id="btnExportJson">Export JSON (.json)</button>
          <button type="button" class="btn btn-danger btn-sm" id="btnLockSidebar">Lock Now (⌘⇧L)</button>
        </div>
      </aside>

      <div class="main-col">
        <header class="aura-bar">
          <div class="aura-pill ${auraClass}" id="auraPill">
            <span class="aura-dot"></span>
            <span>${esc(auraLabel)}</span>
          </div>
          <div class="bar-right">
            <div class="mode-switch" role="group" aria-label="View mode">
              <button type="button" class="mode-btn" data-mode-val="calm" aria-pressed="${state.uiMode === "calm"}">Calm</button>
              <button type="button" class="mode-btn" data-mode-val="proof" aria-pressed="${state.uiMode === "proof"}">Proof</button>
            </div>
            <button type="button" class="btn btn-danger btn-sm" id="btnLockTop">Lock</button>
          </div>
        </header>

        ${renderRealMainPanel()}
      </div>
    </div>
  `;
}

function renderDecoyWorkspace() {
  // ZERO coercion tells: ordinary Personal Notes notebook, zero Vahren/PBEE/Heirloom/Proof references.
  const navHtml = DECOY_TABS.map((t) => {
    const active = state.activeTab === t.id ? "active" : "";
    return `<button type="button" class="nav-btn ${active}" data-tab="${t.id}">
      <span>${esc(t.label)}</span>
    </button>`;
  }).join("");

  return `
    <div class="workspace-shell">
      <aside class="sidebar">
        <div class="sidebar-brand">
          <div>
            <h1>Personal Notes</h1>
            <p>Offline Notebook</p>
          </div>
        </div>
        ${navHtml}
        <div class="sidebar-footer">
          <button type="button" class="btn btn-sm" id="btnExportMd">Export Notes (.md)</button>
          <button type="button" class="btn btn-sm" id="btnLockSidebar">Lock</button>
        </div>
      </aside>

      <div class="main-col">
        <header class="aura-bar">
          <div style="font-weight:600;color:var(--text-secondary);font-size:13.5px;">Local Notebook</div>
          <div class="bar-right">
            <button type="button" class="btn btn-sm" id="btnLockTop">Lock</button>
          </div>
        </header>
        ${renderJournalSplit()}
      </div>
    </div>
  `;
}

function renderRealMainPanel() {
  if (isJournalTab(state.activeTab)) return renderJournalSplit();
  if (state.activeTab === "home-box") return renderHomeBoxPanel();
  if (state.activeTab === "heirloom") return renderHeirloomPanel();
  if (state.activeTab === "local-ai") return renderLocalAiPanel();
  return renderSecurityPanel();
}

function buildEntryListInnerHtml() {
  const pool = state.listSubView === "trash" ? state.trashedRecords : state.records;
  const q = state.searchQuery.trim().toLowerCase();
  const filtered = q
    ? pool.filter((r) => r.title.toLowerCase().includes(q) || r.body.toLowerCase().includes(q))
    : pool;

  const isProof = state.uiMode === "proof";
  const cardsHtml = filtered
    .map((r) => {
      const active = r.id === state.selectedId ? "active" : "";
      const pbeeBadge = r.pbee_sealed
        ? `<span class="nav-tag gold">${isProof ? "Tier-0 PBEE" : "USB Sealed"}</span>`
        : "";
      return `
        <button type="button" class="entry-card ${active}" data-entry-id="${esc(r.id)}">
          <div class="entry-card-title">${esc(r.title)}</div>
          <div class="entry-card-preview">${esc(r.body || "Empty entry")}</div>
          <div class="entry-card-meta">
            <span>${esc(fmtDate(r.updated_at))}</span>
            ${pbeeBadge}
          </div>
        </button>
      `;
    })
    .join("");

  const detachedHtml =
    state.listSubView === "active"
      ? state.detachedPbee
          .map(
            (stub) => `
          <div class="detached-card">
            <strong>${isProof ? "Tier-0 Sealed · Token Disconnected" : "Locked on USB Safety Key"}</strong>
            <div style="font-size:12px;color:var(--text-secondary);margin-bottom:6px;">
              Reconnect your paired USB folder to read this entry (${stub.ciphertext_bytes} B).
            </div>
            <code class="proof-only">S_node: ${esc(stub.node_share_preview_hex)}…</code>
          </div>
        `
          )
          .join("")
      : "";

  return (
    detachedHtml +
    (cardsHtml ||
      `<div class="empty-state">${
        state.listSubView === "trash"
          ? "Trash is empty."
          : "No entries yet. Write freely on the right."
      }</div>`)
  );
}

function updateListScrollOnly() {
  const el = document.getElementById("entryListScroll");
  if (!el) return;
  el.innerHTML = buildEntryListInnerHtml();
  bindEntryCardClicks();
}

function renderProofBoxInnerHtml() {
  if (!state.status || state.status.mode === "decoy" || !state.diskProof) return "";
  const p = state.diskProof;
  return `
    <div class="proof-card proof-only">
      <h3>Live On-Disk Cryptographic Proof (vault.db)</h3>
      <div class="proof-grid">
        <div class="proof-kv"><span>Opaque SQLite Bucket Tag (BLAKE3)</span><code>${esc(p.bucket_tag_hex)}</code></div>
        <div class="proof-kv"><span>192-bit XChaCha20 Nonce</span><code>${esc(p.nonce_hex)}</code></div>
        <div class="proof-kv"><span>512-Byte Padded Ciphertext (${p.blob_bytes} B)</span><code>${esc(p.blob_preview_hex)}…</code></div>
        <div class="proof-kv"><span>Tier-0 PBEE Status</span><code>${p.pbee_sealed ? `SPLIT ON DISK (S_token: ${esc(p.token_file_path || "missing")})` : "Tier-1 XChaCha20-Poly1305 (Single-Drive)"}</code></div>
      </div>
    </div>
  `;
}

function renderProofBoxOnly() {
  const host = document.getElementById("proofBoxHost");
  if (host) host.innerHTML = renderProofBoxInnerHtml();
}

function renderJournalSplit() {
  const isDecoy = state.status.mode === "decoy";
  const isProof = state.uiMode === "proof";
  const isHearth = state.activeTab === "inner-hearth";
  const isFamily = state.activeTab === "family-estate";
  const inTrash = state.listSubView === "trash";

  const heading = isHearth
    ? "Inner Hearth"
    : isFamily
      ? "Family & Life"
      : DECOY_TABS.find((t) => t.id === state.activeTab)?.label || "Notes";

  const eyebrow = isHearth
    ? `<div class="eyebrow">${isProof ? "INNER HEARTH · INCINERATE ROOT (NEVER SPLIT)" : "INNER HEARTH · PRIVATE TO YOU FOREVER"}</div>`
    : isFamily
      ? `<div class="eyebrow emerald">${isProof ? "FAMILY & LIFE · BEQUEATH ROOT (3-OF-5 SHAMIR)" : "FAMILY & LIFE · PASSES CLEANLY TO LOVED ONES"}</div>`
      : "";

  const pool = inTrash ? state.trashedRecords : state.records;
  const activeRecord = pool.find((r) => r.id === state.selectedId) || null;

  const starterTemplatesHtml =
    !isDecoy && isFamily && !inTrash && state.records.length === 0 && !state.selectedId
      ? `
        <div style="margin-bottom:14px;">
          <div style="font-size:13px;color:var(--text-secondary);margin-bottom:8px;">
            Start quickly with a guided family card (or write your own below):
          </div>
          <div class="template-grid">
            <button type="button" class="template-btn" data-template="financial-map">
              <strong>Household Financial Map</strong>
              <span>Banks, mortgage, CPA &amp; auto-pays</span>
            </button>
            <button type="button" class="template-btn" data-template="will-legal">
              <strong>Will, Deeds &amp; Directives</strong>
              <span>Attach signed PDF scans cleanly</span>
            </button>
            <button type="button" class="template-btn" data-template="emergency-contacts">
              <strong>Insurance &amp; Contacts</strong>
              <span>Policies &amp; who to call first</span>
            </button>
            <button type="button" class="template-btn" data-template="farewell-letter">
              <strong>Letter to My Family</strong>
              <span>Personal words for loved ones</span>
            </button>
          </div>
        </div>
      `
      : "";

  const pbeeCheckboxHtml =
    !isDecoy && !inTrash && isHearth && state.status.token_dir_connected
      ? `<label class="pbee-toggle">
          <input type="checkbox" id="chkPbee" ${state.draftUsePbee ? "checked" : ""} />
          <span>${isProof ? "Seal with Tier-0 PBEE XOR Split" : "Require USB Safety Key to Read"}</span>
        </label>`
      : "";

  const reflectBtnHtml =
    !isDecoy && !inTrash && isHearth && (state.selectedId || state.draftBody.trim())
      ? `<button type="button" class="btn" id="btnReflect" ${state.busy ? "disabled" : ""}>
          ${state.busy ? "Reflecting Locally…" : isProof ? "Reflect Quietly (127.0.0.1)" : "Reflect Quietly"}
        </button>`
      : "";

  const trashOrActionHtml = inTrash
    ? state.selectedId
      ? `<div class="toolbar-left">
           <button type="button" class="btn btn-primary" id="btnRestoreEntry">Restore Entry</button>
           <button type="button" class="btn btn-danger" id="btnShredEntry">Shred Permanently…</button>
         </div>`
      : ""
    : `<div class="toolbar-left">
         <button type="button" class="btn btn-primary" id="btnSaveEntry" ${state.busy ? "disabled" : ""}>
           ${state.selectedId ? "Save (⌘S)" : "Save Privately (⌘S)"}
         </button>
         ${reflectBtnHtml}
         ${pbeeCheckboxHtml}
       </div>
       <div class="toolbar-right">
         ${state.selectedId ? `<button type="button" class="btn btn-danger btn-sm" id="btnTrashEntry">Move to Trash</button>` : ""}
       </div>`;

  // Attachments box (shown when an entry is saved on disk)
  const attachmentsHtml =
    !inTrash && state.selectedId
      ? `<div class="attachments-box">
          <div class="attachments-head">
            <h3>Encrypted Attachments (${state.attachments.length})</h3>
            <button type="button" class="btn btn-sm" id="btnAttachFile">+ Attach PDF / Photo…</button>
          </div>
          ${
            state.attachments.length > 0
              ? `<div class="att-list">
                  ${state.attachments
                    .map(
                      (a) => `
                    <div class="att-row">
                      <div class="att-meta">
                        <div class="att-name">${esc(a.filename)}</div>
                        <div class="att-sub">${esc(a.mime_type)} · ${esc(fmtBytes(a.size_bytes))}</div>
                      </div>
                      <div class="att-actions">
                        <button type="button" class="btn btn-sm" data-download-att="${esc(a.id)}" data-att-name="${esc(a.filename)}">Save Copy…</button>
                        <button type="button" class="btn btn-danger btn-sm" data-delete-att="${esc(a.id)}">Remove</button>
                      </div>
                    </div>
                  `
                    )
                    .join("")}
                </div>`
              : `<div style="font-size:12.5px;color:var(--text-muted);">${
                  isFamily
                    ? "Attach PDF wills, home deeds, or family photos — they decrypt cleanly for your heir via 3 recovery shards."
                    : "Attached files are encrypted in 4 KiB padded blocks under this folder's key."
                }</div>`
          }
        </div>`
      : "";

  const transientHtml = state.transientGuide
    ? `<div class="reflection-list">
        <div class="reflection-card transient">
          <div class="reflection-top">
            <div class="reflection-meta">Offline Reflective Guide (not saved to your entry)</div>
            <button type="button" class="btn btn-sm" id="btnDismissGuide" style="min-height:34px;">Dismiss</button>
          </div>
          <div class="reflection-body">${esc(state.transientGuide.response)}</div>
        </div>
      </div>`
    : "";

  const reflectionsHtml =
    activeRecord && activeRecord.reflections && activeRecord.reflections.length > 0
      ? `<div class="reflection-list">
          ${activeRecord.reflections
            .map(
              (rf, idx) => `
            <div class="reflection-card">
              <div class="reflection-top">
                <div class="reflection-meta">${esc(rf.engine)} · ${esc(rf.model)} · ${esc(fmtDate(rf.created_at))}</div>
                ${
                  !inTrash
                    ? `<button type="button" class="btn btn-sm" data-del-refl="${idx}" style="min-height:34px;" aria-label="Remove reflection">×</button>`
                    : ""
                }
              </div>
              <div class="reflection-body">${esc(rf.response)}</div>
            </div>
          `
            )
            .join("")}
        </div>`
      : "";

  return `
    <div class="journal-split">
      <div class="entry-list-col">
        <div class="list-header">
          <div class="list-header-top">
            <h2>${esc(heading)}</h2>
            <button type="button" class="btn btn-sm btn-primary" id="btnNewEntry">+ New</button>
          </div>
          <div class="sub-tabs" role="tablist">
            <button type="button" class="sub-tab ${!inTrash ? "active" : ""}" data-subview="active">Entries (${state.records.length})</button>
            <button type="button" class="sub-tab ${inTrash ? "active" : ""}" data-subview="trash">Trash (${state.trashedRecords.length})</button>
          </div>
          <input id="searchInput" class="input" type="search" placeholder="Search unlocked entries…" value="${esc(state.searchQuery)}" />
        </div>
        <div class="list-scroll" id="entryListScroll">
          ${buildEntryListInnerHtml()}
        </div>
      </div>

      <main class="editor-col">
        <div class="editor-header-row">
          ${eyebrow || "<span></span>"}
          <span class="save-status ${state.dirty ? "dirty" : state.saveStatusText ? "saved" : ""}" id="saveStatus">${esc(state.saveStatusText)}</span>
        </div>

        ${starterTemplatesHtml}

        <input id="entryTitle" class="editor-title" type="text" placeholder="A quiet headline…" value="${esc(state.draftTitle)}" ${inTrash ? "readonly" : ""} />
        <textarea id="entryBody" class="editor-body" placeholder="Write freely — auto-saves encrypted on your own hardware…" ${inTrash ? "readonly" : ""}>${esc(state.draftBody)}</textarea>

        <div class="editor-toolbar">
          ${trashOrActionHtml}
        </div>

        ${attachmentsHtml}
        ${transientHtml}
        ${reflectionsHtml}
        <div id="proofBoxHost">${renderProofBoxInnerHtml()}</div>
      </main>
    </div>
  `;
}

function renderHomeBoxPanel() {
  const s = state.status;
  const isProof = state.uiMode === "proof";
  return `
    <main class="panel-scroll">
      <div class="eyebrow">${isProof ? "TIER-0 PRESENCE-BOUND EPHEMERAL EXISTENCE (PBEE)" : "PHYSICAL PRESENCE PROTECTION"}</div>
      <h2 class="panel-title">${isProof ? "Home Box & Physical Token Pairing" : "USB Safety Key"}</h2>
      <p class="panel-sub">
        ${
          isProof
            ? "Pair an external USB drive, SD card, or folder as your physical token. Sealed Inner Hearth entries XOR-split ciphertext (<code>M = S_node ⊕ S_token</code>) using OS CSPRNG pads so <code>vault.db</code> alone holds uniform noise while disconnected."
            : "Optional extra protection: pair any USB drive or external folder so your most private Inner Hearth entries can only be read while that physical drive is plugged into your computer."
        }
      </p>

      <div class="card">
        <h3>Paired USB / Token Folder</h3>
        <div class="mono-box">
          Status: <strong>${s.paired_token_dir ? (s.token_dir_connected ? "CONNECTED — USB Protection Active" : "UNPLUGGED — Sealed entries hidden until reconnected") : "Not paired yet"}</strong><br/>
          Sealed Entries: ${s.pbee_record_count}<br/>
          Path (encrypted inside vault): ${esc(s.paired_token_dir || "None selected")}
        </div>
        <div style="display:flex;flex-wrap:wrap;gap:10px;">
          <button type="button" class="btn btn-gold" id="btnPairToken">Choose USB Drive / Folder…</button>
          ${s.paired_token_dir ? `<button type="button" class="btn btn-danger" id="btnDetachToken">Unpair Folder…</button>` : ""}
        </div>
      </div>

      <div class="card">
        <h3>How it works (and how to test it)</h3>
        <p>
          1. Pair an external USB drive or test folder above (connection status updates automatically every 3 seconds).<br/>
          2. Save an entry in <strong>Inner Hearth</strong> with <em>${isProof ? "Seal with Tier-0 PBEE XOR Split" : "Require USB Safety Key to Read"}</em> checked.<br/>
          3. Unplug the drive — the entry immediately disappears from view until the physical drive returns. (Keep a backup copy of your USB key so losing the drive never locks you out!)
        </p>
      </div>
    </main>
  `;
}

function renderHeirloomPanel() {
  const isProof = state.uiMode === "proof";
  const shardsHtml =
    state.exportedShards.length > 0
      ? `<div class="shard-list">
          ${state.exportedShards
            .map(
              (sh) => `
            <div class="shard-row">
              <div>
                <strong>${esc(sh.label)}</strong><br/>
                <code>${esc(sh.path)}</code>
              </div>
              <code>BLAKE3:${esc(sh.checksum_short)}</code>
            </div>
          `
            )
            .join("")}
        </div>`
      : "";

  return `
    <main class="panel-scroll">
      <div class="eyebrow emerald">${isProof ? "3-OF-5 GF(256) SHAMIR ESTATE PROTOCOL" : "FAMILY CONTINUITY & DIGNITY"}</div>
      <h2 class="panel-title">${isProof ? "Heirloom Plan & Cryptographic Separation" : "Family Handoff Plan"}</h2>
      <p class="panel-sub">
        Your sanctuary keeps two separate lockboxes: your private <strong>Inner Hearth</strong> journal stays strictly yours forever, while <strong>Family &amp; Life</strong> notes and attached PDFs can be unlocked cleanly by loved ones using any 3 of 5 recovery shards.
      </p>

      <div class="card">
        <h3>1. Export 5 Recovery Shards (.vahren-shard)</h3>
        <p>
          Creates 5 blind recovery files. <strong>Important:</strong> After exporting, move each file to a <em>separate</em> trusted location or guardian (never leave all 5 together in one folder!). Any 1 or 2 shards reveal zero information.
        </p>
        <button type="button" class="btn btn-gold" id="btnGenerateShards">Export 5 Recovery Shards…</button>
        ${shardsHtml}
      </div>

      <div class="card">
        <h3>2. Live Fire Drill: Preview &amp; Export What Family Receives</h3>
        <p>
          Select any <strong>3</strong> <code>.vahren-shard</code> files to test recovery right now. You can verify that <strong>Family &amp; Life</strong> entries and PDF attachments unlock cleanly — and save a ready-to-read Family Pack folder — while confirming <strong>Inner Hearth</strong> stays completely unreadable.
        </p>
        <button type="button" class="btn btn-primary" id="btnVerifyRecovery">Select 3 Shards &amp; Preview Family Recovery…</button>
      </div>
    </main>
  `;
}

function renderLocalAiPanel() {
  const ai = state.aiStatus;
  const s = state.status;
  const modelPickerHtml =
    ai && ai.models && ai.models.length > 0
      ? `<div class="field" style="margin-top:12px;">
          <label for="aiModelSelect">Preferred Local Chat Model (embedding models automatically filtered out)</label>
          <select id="aiModelSelect" class="select">
            <option value="">Auto-select first chat model (${esc(ai.models[0])})</option>
            ${ai.models
              .map(
                (m) => `<option value="${esc(m)}" ${s.preferred_ai_model === m ? "selected" : ""}>${esc(m)}</option>`
              )
              .join("")}
          </select>
        </div>`
      : "";

  return `
    <main class="panel-scroll">
      <div class="eyebrow">100% OFFLINE · LOOPBACK 127.0.0.1 ONLY</div>
      <h2 class="panel-title">Private Local Reflection</h2>
      <p class="panel-sub">
        Vahren blocks all internet traffic (<code>connect-src 'none'</code>) and only talks to local models running on your own computer (Ollama on port 11434 or llama.cpp/LM Studio on 8080/1234).
      </p>

      <div class="card">
        <h3>Local Model Status</h3>
        <div class="mono-box">
          Engine: <strong>${ai ? esc(ai.kind) : "Probing…"}</strong><br/>
          Endpoint: ${ai ? esc(ai.endpoint) : "127.0.0.1"}<br/>
          Active Chat Model: ${ai && ai.active_model ? esc(ai.active_model) : "None detected"}<br/>
          Available Chat Models: ${ai && ai.models.length ? esc(ai.models.join(", ")) : "—"}
        </div>
        <p>${ai ? esc(ai.guidance) : "Checking 127.0.0.1…"}</p>
        ${modelPickerHtml}
        <button type="button" class="btn btn-primary" id="btnProbeAi">Re-Scan Local Models Now</button>
      </div>
    </main>
  `;
}

function renderSecurityPanel() {
  const s = state.status;
  return `
    <main class="panel-scroll">
      <div class="eyebrow">VAULT SECURITY, MIGRATION &amp; TRAVEL DECOY</div>
      <h2 class="panel-title">Security, Auto-Lock &amp; Offline Importers</h2>
      <p class="panel-sub">
        Your vault uses two identical-length header slots, zero plaintext settings, and constant-size chaff rows so no disk inspection reveals whether a Travel Decoy exists.
      </p>

      <div class="card">
        <h3>Offline Migration Importers (100% Local)</h3>
        <p>Bring your existing notes or past AI reflections straight into Vahren with zero cloud servers.</p>
        <div style="display:flex;flex-wrap:wrap;gap:10px;">
          <button type="button" class="btn btn-primary" id="btnImportVahren">Import Vahren JSON Export…</button>
          <button type="button" class="btn" id="btnImportMd">Import Markdown / Obsidian Folder…</button>
          <button type="button" class="btn" id="btnImportChatGpt">Import ChatGPT conversations.json…</button>
        </div>
      </div>

      <div class="card">
        <h3>Idle Auto-Lock &amp; Vault File</h3>
        <div class="field">
          <label for="idleLockSelect">Automatically lock and scrub RAM keys after inactivity</label>
          <select id="idleLockSelect" class="select">
            <option value="5" ${s.idle_lock_minutes === 5 ? "selected" : ""}>5 minutes</option>
            <option value="15" ${s.idle_lock_minutes === 15 ? "selected" : ""}>15 minutes (Recommended)</option>
            <option value="30" ${s.idle_lock_minutes === 30 ? "selected" : ""}>30 minutes</option>
            <option value="0" ${s.idle_lock_minutes === 0 ? "selected" : ""}>Never (Manual lock only)</option>
          </select>
        </div>
        <div class="mono-box">
          Vault File: ${esc(s.db_path)}<br/>
          Cipher: ${esc(s.kdf_summary)}
        </div>
        <div style="display:flex;flex-wrap:wrap;gap:10px;">
          <button type="button" class="btn" id="btnOpenVault">Switch Vault File…</button>
          <button type="button" class="btn" id="btnNewVault">Create New Vault File…</button>
        </div>
      </div>

      <div class="card">
        <h3>Change Sanctuary Passphrase (Slot 0)</h3>
        <p>Re-wraps your sanctuary key with a new passphrase while preserving every entry, attachment, and exported recovery shard intact.</p>
        <form id="changePwForm">
          <div class="field">
            <label for="chgCurPw">Current Sanctuary Passphrase</label>
            <input id="chgCurPw" class="input" type="password" required />
          </div>
          <div class="field">
            <label for="chgNewPw">New Sanctuary Passphrase</label>
            <input id="chgNewPw" class="input" type="password" required />
          </div>
          <button type="submit" class="btn btn-primary" ${state.busy ? "disabled" : ""}>Update Passphrase</button>
        </form>
      </div>

      <div class="card">
        <h3>Configure or Rotate Travel Decoy Passphrase (Slot 1)</h3>
        <p>Enter your existing Travel Decoy passphrase (if already set) to preserve all your edited decoy notes when rotating.</p>
        <form id="decoyConfigForm">
          <div class="field">
            <label for="cfgRealPw">Current Sanctuary Passphrase</label>
            <input id="cfgRealPw" class="input" type="password" required />
          </div>
          <div class="field">
            <label for="cfgOldDecoyPw">Existing Travel Decoy Passphrase (Optional — preserves decoy notes)</label>
            <input id="cfgOldDecoyPw" class="input" type="password" placeholder="Leave blank if setting up Decoy for the first time" />
          </div>
          <div class="field">
            <label for="cfgDecoyPw">New Travel Decoy Passphrase</label>
            <input id="cfgDecoyPw" class="input" type="password" required />
          </div>
          <button type="submit" class="btn btn-gold" ${state.busy ? "disabled" : ""}>Save Travel Decoy Slot</button>
        </form>
      </div>
    </main>
  `;
}

function openModal(modalObj) {
  state.lastFocusEl = document.activeElement;
  state.modal = modalObj;
  renderModal();
}

function closeModal() {
  state.modal = null;
  renderModal();
  if (state.lastFocusEl && typeof state.lastFocusEl.focus === "function") {
    state.lastFocusEl.focus();
  }
  state.lastFocusEl = null;
}

function renderModal() {
  const root = document.getElementById("modal-root");
  if (!state.modal) {
    root.innerHTML = "";
    return;
  }

  if (state.modal.type === "recovery") {
    const rep = state.modal.report;
    const unlockedCards = rep.recovered_bequeath_records
      .map(
        (r) => `
        <div class="card" style="margin-bottom:10px;border-color:rgba(16,185,129,0.35);">
          <h3 style="margin:0 0 6px;">${esc(r.title)}</h3>
          <div style="white-space:pre-wrap;color:var(--text-secondary);font-size:13.5px;">${esc(r.body)}</div>
        </div>
      `
      )
      .join("");
    const attChips =
      rep.recovered_attachments && rep.recovered_attachments.length > 0
        ? `<div class="mono-box" style="border-color:rgba(16,185,129,0.35);">
            <strong>Unlocked Family Attachments (${rep.recovered_attachments.length}):</strong><br/>
            ${rep.recovered_attachments.map((a) => `${esc(a.filename)} (${esc(fmtBytes(a.size_bytes))})`).join(" · ")}
          </div>`
        : "";

    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox">
          <div class="modal-head">
            <h2 id="modalTitle">Family Handoff Verified (3-of-5 Shards)</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Close (Esc)</button>
          </div>
          <div class="mono-box">
            ${esc(rep.incineration_proof_summary)}<br/>
            Shards verified: ${esc(rep.shards_used.join(" · "))}
          </div>
          ${attChips}
          <div class="eyebrow emerald" style="margin-bottom:10px;">
            UNLOCKED CLEANLY FOR FAMILY (${rep.recovered_bequeath_records.length})
          </div>
          ${unlockedCards || `<p style="color:var(--text-muted);">No Family &amp; Life entries exist in this vault yet.</p>`}
          <div class="eyebrow" style="margin-top:16px;color:#fda4af;">
            CRYPTOGRAPHICALLY UNREADABLE / KEPT PRIVATE (${rep.unreadable_private_records_count} rows, ${rep.unreadable_private_attachments_count} private files)
          </div>
          <div class="modal-actions">
            <button type="button" class="btn btn-gold" id="btnExportHeirPack">Save Recovered Family Pack to Folder (.md + Files)…</button>
          </div>
        </div>
      </div>
    `;
    document.getElementById("btnExportHeirPack")?.addEventListener("click", async () => {
      try {
        const res = await invoke("export_heir_recovery_pack_dialog", {
          shardPaths: state.modal.shardPaths,
        });
        if (res) {
          showToast(
            `Saved Family Pack (${res.records_written} entries, ${res.attachments_written} files) to ${res.output_dir}`,
            "success"
          );
        }
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  } else if (state.modal.type === "shred") {
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:480px;">
          <div class="modal-head">
            <h2 id="modalTitle">Shred Entry Permanently?</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Cancel</button>
          </div>
          <p style="color:var(--text-secondary);">
            <strong>"${esc(state.modal.title)}"</strong> and any attached files will be permanently deleted from <code>vault.db</code> (and its USB token share shredded if present). This cannot be undone.
          </p>
          <div class="modal-actions">
            <button type="button" class="btn btn-danger" id="btnConfirmShred">Shred Permanently</button>
            <button type="button" class="btn" id="btnCancelShred">Keep in Trash</button>
          </div>
        </div>
      </div>
    `;
    document.getElementById("btnCancelShred")?.addEventListener("click", closeModal);
    document.getElementById("btnConfirmShred")?.addEventListener("click", async () => {
      const id = state.modal.id;
      closeModal();
      try {
        await invoke("permanently_shred_entry", { chamber: state.activeTab, recordId: id });
        state.selectedId = null;
        await loadActiveChamber();
        showToast("Entry permanently shredded.", "info");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  } else if (state.modal.type === "unpair") {
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:520px;">
          <div class="modal-head">
            <h2 id="modalTitle">Unpair USB Safety Key?</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Cancel</button>
          </div>
          <p style="color:var(--text-secondary);">
            You currently have <strong>${state.modal.count}</strong> entry/entries sealed with this USB Safety Key. Unpairing without converting will hide those entries until you re-pair the exact same folder.
          </p>
          <div class="modal-actions">
            ${
              state.status && state.status.token_dir_connected
                ? `<button type="button" class="btn btn-primary" id="btnConvertUnpair">Convert to Standard Encryption &amp; Unpair (Recommended)</button>`
                : ""
            }
            <button type="button" class="btn btn-danger" id="btnForceUnpair">Unpair Without Converting</button>
          </div>
        </div>
      </div>
    `;
    document.getElementById("btnConvertUnpair")?.addEventListener("click", async () => {
      closeModal();
      try {
        state.status = await invoke("detach_token_dir", { convertToStandardFirst: true });
        showToast("Converted entries to standard encryption and unpaired USB folder.", "success");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
    document.getElementById("btnForceUnpair")?.addEventListener("click", async () => {
      closeModal();
      try {
        state.status = await invoke("detach_token_dir", { convertToStandardFirst: false });
        showToast("USB folder unpaired.", "info");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  }

  document.getElementById("btnCloseModal")?.addEventListener("click", closeModal);
  document.getElementById("modalBackdrop")?.addEventListener("click", (e) => {
    if (e.target.id === "modalBackdrop") closeModal();
  });
  const firstBtn = document.querySelector("#modalBox button");
  if (firstBtn) firstBtn.focus();
}

function bindAuthEvents() {
  document.querySelectorAll("[data-toggle-pw]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.getAttribute("data-toggle-pw");
      const inp = document.getElementById(id);
      if (!inp) return;
      const showing = inp.type === "text";
      inp.type = showing ? "password" : "text";
      btn.textContent = showing ? "Show" : "Hide";
    });
  });

  document.getElementById("realPw")?.addEventListener("input", (e) => {
    const val = e.target.value;
    const fill = document.getElementById("strengthFill");
    const label = document.getElementById("strengthLabel");
    if (!fill || !label) return;
    if (!val) {
      fill.style.width = "0%";
      label.textContent = "Use 3–4 unrelated words for best security";
      return;
    }
    const res = measureStrength(val);
    fill.style.width = `${res.pct}%`;
    fill.style.background = res.color;
    label.textContent = res.label;
  });

  document.getElementById("createForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const realPw = document.getElementById("realPw").value;
    const confirmPw = document.getElementById("realPwConfirm").value;
    const decoyPw = document.getElementById("decoyPw").value;

    if (realPw !== confirmPw) {
      state.authError = "Passphrases do not match.";
      render();
      return;
    }

    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("create_sanctuary", {
        realPassphrase: realPw,
        decoyPassphrase: decoyPw.trim() ? decoyPw : null,
      });
      state.busy = false;
      showToast("Encrypted sanctuary created locally.", "success");
      await refreshStatusAndView();
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });

  document.getElementById("unlockForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const pw = document.getElementById("unlockPw").value;
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("unlock_sanctuary", { passphrase: pw });
      state.busy = false;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });

  document.getElementById("btnOpenVault")?.addEventListener("click", () => switchVault(false));
  document.getElementById("btnNewVault")?.addEventListener("click", () => switchVault(true));
  document.getElementById("btnHeirRecoveryLocked")?.addEventListener("click", runHeirRecovery);
}

function bindEntryCardClicks() {
  document.querySelectorAll("[data-entry-id]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      await flushSaveSilent();
      const id = btn.getAttribute("data-entry-id");
      const pool = state.listSubView === "trash" ? state.trashedRecords : state.records;
      const rec = pool.find((r) => r.id === id);
      if (rec) {
        loadRecordIntoEditor(rec);
        state.transientGuide = null;
        await loadRecordSideData();
        render();
      }
    });
  });
}

function bindWorkspaceEvents() {
  document.querySelectorAll("[data-tab]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      await flushSaveSilent();
      state.activeTab = btn.getAttribute("data-tab");
      state.listSubView = "active";
      state.selectedId = null;
      state.searchQuery = "";
      state.transientGuide = null;
      if (isJournalTab(state.activeTab)) {
        await loadActiveChamber();
      } else if (state.activeTab === "local-ai") {
        state.aiStatus = await invoke("probe_local_ai");
      }
      render();
    });
  });

  document.querySelectorAll("[data-mode-val]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      state.uiMode = btn.getAttribute("data-mode-val");
      if (state.uiMode === "proof") await refreshDiskProof();
      render();
    });
  });

  document.getElementById("btnLockTop")?.addEventListener("click", lockNow);
  document.getElementById("btnLockSidebar")?.addEventListener("click", lockNow);
  document.getElementById("btnExportMd")?.addEventListener("click", () => exportVault("markdown"));
  document.getElementById("btnExportJson")?.addEventListener("click", () => exportVault("json"));

  // Sub-tabs (Active / Trash)
  document.querySelectorAll("[data-subview]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      await flushSaveSilent();
      state.listSubView = btn.getAttribute("data-subview");
      state.selectedId = null;
      await loadActiveChamber();
      render();
    });
  });

  document.getElementById("btnNewEntry")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.listSubView = "active";
    startNewDraft();
    render();
    document.getElementById("entryTitle")?.focus();
  });

  // Targeted list update on search — zero root.innerHTML wipe!
  document.getElementById("searchInput")?.addEventListener("input", (e) => {
    state.searchQuery = e.target.value;
    updateListScrollOnly();
  });

  bindEntryCardClicks();

  document.querySelectorAll("[data-template]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const tpl = btn.getAttribute("data-template");
      try {
        const rec = await invoke("create_estate_template", { templateId: tpl });
        state.selectedId = rec.id;
        await loadActiveChamber();
        showToast(`Created "${rec.title}" in Family & Life.`, "success");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  document.getElementById("entryTitle")?.addEventListener("input", (e) => {
    state.draftTitle = e.target.value;
    scheduleAutoSave();
  });
  document.getElementById("entryBody")?.addEventListener("input", (e) => {
    state.draftBody = e.target.value;
    scheduleAutoSave();
  });
  document.getElementById("chkPbee")?.addEventListener("change", (e) => {
    state.draftUsePbee = e.target.checked;
    scheduleAutoSave();
  });

  document.getElementById("btnSaveEntry")?.addEventListener("click", saveActiveEntry);
  document.getElementById("btnTrashEntry")?.addEventListener("click", trashActiveEntry);
  document.getElementById("btnRestoreEntry")?.addEventListener("click", restoreActiveEntry);
  document.getElementById("btnShredEntry")?.addEventListener("click", () => {
    if (!state.selectedId) return;
    openModal({ type: "shred", id: state.selectedId, title: state.draftTitle || "Untitled entry" });
  });
  document.getElementById("btnReflect")?.addEventListener("click", reflectActiveEntry);
  document.getElementById("btnDismissGuide")?.addEventListener("click", () => {
    state.transientGuide = null;
    render();
  });

  document.querySelectorAll("[data-del-refl]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const idx = Number(btn.getAttribute("data-del-refl"));
      await flushSaveSilent();
      try {
        await invoke("delete_reflection", {
          chamber: state.activeTab,
          recordId: state.selectedId,
          index: idx,
        });
        await loadActiveChamber();
        showToast("Reflection removed.", "info");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  // Attachments
  document.getElementById("btnAttachFile")?.addEventListener("click", async () => {
    await flushSaveSilent();
    if (!state.selectedId) return;
    try {
      const meta = await invoke("attach_file_dialog", {
        chamber: state.activeTab,
        recordId: state.selectedId,
      });
      if (meta) {
        await loadRecordSideData();
        showToast(`Encrypted & attached "${meta.filename}".`, "success");
        render();
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.querySelectorAll("[data-download-att]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.getAttribute("data-download-att");
      const name = btn.getAttribute("data-att-name");
      try {
        const dest = await invoke("save_attachment_dialog", {
          chamber: state.activeTab,
          attachmentId: id,
          defaultFilename: name,
        });
        if (dest) showToast(`Saved decrypted copy to ${dest}`, "success");
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });
  document.querySelectorAll("[data-delete-att]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.getAttribute("data-delete-att");
      try {
        await invoke("delete_attachment", { chamber: state.activeTab, attachmentId: id });
        await loadRecordSideData();
        showToast("Attachment removed.", "info");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  // USB Safety Key / PBEE
  document.getElementById("btnPairToken")?.addEventListener("click", async () => {
    try {
      const updated = await invoke("choose_and_pair_token_dir");
      if (updated) {
        state.status = updated;
        showToast("USB Safety Key folder paired.", "success");
        render();
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnDetachToken")?.addEventListener("click", async () => {
    const count = state.status ? state.status.pbee_record_count : 0;
    if (count > 0) {
      openModal({ type: "unpair", count });
      return;
    }
    try {
      state.status = await invoke("detach_token_dir", { convertToStandardFirst: false });
      showToast("USB folder unpaired.", "info");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  // Heirloom
  document.getElementById("btnGenerateShards")?.addEventListener("click", async () => {
    try {
      const shards = await invoke("export_heirloom_shards_dialog");
      if (shards) {
        state.exportedShards = shards;
        showToast("Exported 5 recovery shards. Move each to a separate location.", "success");
        render();
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnVerifyRecovery")?.addEventListener("click", runHeirRecovery);

  // Local AI
  document.getElementById("btnProbeAi")?.addEventListener("click", async () => {
    try {
      state.aiStatus = await invoke("probe_local_ai");
      render();
      showToast(
        state.aiStatus.available
          ? `Connected to ${state.aiStatus.kind} (${state.aiStatus.active_model}).`
          : "No local chat model found on 127.0.0.1.",
        state.aiStatus.available ? "success" : "info"
      );
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("aiModelSelect")?.addEventListener("change", async (e) => {
    const val = e.target.value || null;
    try {
      state.status = await invoke("set_preferred_ai_model", { model: val });
      state.aiStatus = await invoke("probe_local_ai");
      showToast(val ? `Selected local model: ${val}` : "Model selection set to Auto.", "success");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  // Security & Importers
  document.getElementById("idleLockSelect")?.addEventListener("change", async (e) => {
    const mins = Number(e.target.value);
    try {
      state.status = await invoke("set_idle_lock_minutes", { minutes: mins });
      showToast(mins > 0 ? `Auto-lock set to ${mins} minutes.` : "Idle auto-lock disabled.", "success");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnOpenVault")?.addEventListener("click", () => switchVault(false));
  document.getElementById("btnNewVault")?.addEventListener("click", () => switchVault(true));

  document.getElementById("btnImportVahren")?.addEventListener("click", async () => {
    try {
      const res = await invoke("import_vahren_json_dialog");
      if (res) {
        showToast(
          `Imported ${res.imported} entries from Vahren JSON (${res.skipped_duplicates} duplicates skipped).`,
          "success"
        );
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnImportMd")?.addEventListener("click", async () => {
    try {
      const res = await invoke("import_markdown_folder_dialog", { chamber: "inner-hearth" });
      if (res) {
        showToast(`Imported ${res.imported} Markdown notes into Inner Hearth.`, "success");
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnImportChatGpt")?.addEventListener("click", async () => {
    try {
      const res = await invoke("import_chatgpt_dialog");
      if (res) {
        showToast(`Imported ${res.imported} ChatGPT conversations into Inner Hearth.`, "success");
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("changePwForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const cur = document.getElementById("chgCurPw").value;
    const next = document.getElementById("chgNewPw").value;
    state.busy = true;
    render();
    try {
      await invoke("change_passphrase", { currentPassphrase: cur, newPassphrase: next });
      state.busy = false;
      showToast("Sanctuary passphrase updated cleanly. All shards remain valid.", "success");
      render();
    } catch (err) {
      state.busy = false;
      showToast(String(err), "error");
      render();
    }
  });

  document.getElementById("decoyConfigForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const realPw = document.getElementById("cfgRealPw").value;
    const oldDecoy = document.getElementById("cfgOldDecoyPw").value;
    const decoyPw = document.getElementById("cfgDecoyPw").value;
    state.busy = true;
    render();
    try {
      const preserved = await invoke("configure_decoy", {
        currentRealPassphrase: realPw,
        currentDecoyPassphrase: oldDecoy.trim() ? oldDecoy : null,
        newDecoyPassphrase: decoyPw,
      });
      state.busy = false;
      showToast(
        preserved
          ? "Travel Decoy passphrase rotated — existing decoy notes preserved."
          : "Travel Decoy passphrase sealed into Slot 1.",
        "success"
      );
      render();
    } catch (err) {
      state.busy = false;
      showToast(String(err), "error");
      render();
    }
  });
}

async function saveActiveEntry() {
  if (!state.draftTitle.trim() && !state.draftBody.trim()) {
    showToast("Write a title or thought before saving.", "error");
    return;
  }
  if (autoSaveTimer) {
    clearTimeout(autoSaveTimer);
    autoSaveTimer = null;
  }
  state.busy = true;
  render();
  try {
    const saved = await invoke("save_entry", {
      chamber: state.activeTab,
      existingId: state.selectedId,
      title: state.draftTitle,
      body: state.draftBody,
      usePbee: state.draftUsePbee,
    });
    state.selectedId = saved.id;
    state.dirty = false;
    state.busy = false;
    await loadActiveChamber();
    state.status = await invoke("vault_status");
    showToast(
      saved.pbee_sealed
        ? "Saved & split across vault.db + USB Safety Key."
        : "Saved encrypted on disk.",
      "success"
    );
    render();
  } catch (err) {
    state.busy = false;
    showToast(String(err), "error");
    render();
  }
}

async function trashActiveEntry() {
  if (!state.selectedId) return;
  const id = state.selectedId;
  const chamber = state.activeTab;
  await flushSaveSilent();
  try {
    await invoke("trash_entry", { chamber, recordId: id });
    state.selectedId = null;
    await loadActiveChamber();
    render();
    showToast("Moved entry to Trash.", "info", {
      label: "Undo",
      onClick: async () => {
        try {
          await invoke("restore_entry", { chamber, recordId: id });
          state.listSubView = "active";
          state.selectedId = id;
          await loadActiveChamber();
          render();
          showToast("Entry restored.", "success");
        } catch (e) {
          showToast(String(e), "error");
        }
      },
    });
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function restoreActiveEntry() {
  if (!state.selectedId) return;
  const id = state.selectedId;
  try {
    await invoke("restore_entry", { chamber: state.activeTab, recordId: id });
    state.listSubView = "active";
    state.selectedId = id;
    await loadActiveChamber();
    showToast("Entry restored cleanly.", "success");
    render();
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function reflectActiveEntry() {
  // Auto-save any unsaved draft edits BEFORE running local AI so zero keystrokes are lost!
  if (state.dirty || !state.selectedId) {
    const ok = await flushSaveSilent();
    if (!ok || !state.selectedId) return;
  }
  state.busy = true;
  render();
  try {
    const res = await invoke("reflect_on_entry", {
      chamber: state.activeTab,
      recordId: state.selectedId,
    });
    state.busy = false;
    if (res.persisted && res.updated_record) {
      state.transientGuide = null;
      await loadActiveChamber();
      loadRecordIntoEditor(res.updated_record);
      showToast("Quiet local reflection saved encrypted.", "success");
    } else if (res.transient_guide) {
      state.transientGuide = res.transient_guide;
      showToast("No local LLM running on 127.0.0.1 — showing transient offline guide.", "info");
    }
    render();
  } catch (err) {
    state.busy = false;
    showToast(String(err), "error");
    render();
  }
}

async function runHeirRecovery() {
  try {
    const bundle = await invoke("verify_heir_recovery_dialog");
    if (bundle) {
      openModal({ type: "recovery", report: bundle.report, shardPaths: bundle.shard_paths });
    }
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function exportVault(format) {
  await flushSaveSilent();
  try {
    const summary = await invoke("export_sanctuary_dialog", { format });
    if (summary) {
      showToast(
        `Exported ${summary.records_exported} entries (${summary.bytes_written} B) to ${summary.path}`,
        "success"
      );
    }
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function switchVault(createNew) {
  await flushSaveSilent();
  try {
    const updated = await invoke("switch_vault_dialog", { createNew });
    if (updated) {
      state.status = updated;
      state.records = [];
      state.trashedRecords = [];
      state.detachedPbee = [];
      state.attachments = [];
      state.selectedId = null;
      state.dirty = false;
      state.authError = "";
      showToast(`Switched vault to ${updated.db_path}`, "info");
      render();
    }
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function lockNow(reason = "Locked — in-RAM keys zeroized.") {
  await flushSaveSilent();
  try {
    state.status = await invoke("lock_sanctuary");
    state.records = [];
    state.trashedRecords = [];
    state.detachedPbee = [];
    state.attachments = [];
    state.selectedId = null;
    state.draftTitle = "";
    state.draftBody = "";
    state.dirty = false;
    state.diskProof = null;
    state.transientGuide = null;
    state.modal = null;
    state.authError = "";
    render();
    showToast(reason, "info");
  } catch (err) {
    showToast(String(err), "error");
  }
}

// Track activity for Idle Auto-Lock
["pointerdown", "keydown", "mousemove"].forEach((ev) => {
  window.addEventListener(ev, () => {
    lastActivityMs = Date.now();
  }, { passive: true });
});

setInterval(async () => {
  if (!state.status || !state.status.unlocked) return;
  const mins = state.status.idle_lock_minutes;
  if (mins > 0 && Date.now() - lastActivityMs >= mins * 60_000) {
    await lockNow(`Auto-locked after ${mins} minutes of inactivity.`);
    return;
  }
  // Gentle 3-second USB Safety Key presence auto-polling when paired in Real mode
  if (state.status.mode === "real" && state.status.paired_token_dir) {
    try {
      const fresh = await invoke("vault_status");
      if (fresh.token_dir_connected !== state.status.token_dir_connected) {
        state.status = fresh;
        if (isJournalTab(state.activeTab)) {
          await loadActiveChamber();
        }
        render();
        showToast(
          fresh.token_dir_connected
            ? "USB Safety Key reconnected."
            : "USB Safety Key unplugged — sealed entries hidden.",
          fresh.token_dir_connected ? "success" : "info"
        );
      }
    } catch {}
  }
}, 3000);

// Auto-lock on macOS sleep/wake if elapsed idle threshold passed
document.addEventListener("visibilitychange", () => {
  if (document.visibilityState === "visible" && state.status && state.status.unlocked) {
    const mins = state.status.idle_lock_minutes;
    if (mins > 0 && Date.now() - lastActivityMs >= mins * 60_000) {
      lockNow("Auto-locked after system sleep / inactivity.");
    }
  }
});

// Keyboard shortcuts + Modal Focus Trap & Escape
document.addEventListener("keydown", (e) => {
  if (state.modal) {
    if (e.key === "Escape") {
      e.preventDefault();
      closeModal();
      return;
    }
    if (e.key === "Tab") {
      const focusables = Array.from(
        document.querySelectorAll("#modalBox button, #modalBox input, #modalBox select, #modalBox [tabindex]")
      ).filter((el) => !el.disabled);
      if (focusables.length > 0) {
        const first = focusables[0];
        const last = focusables[focusables.length - 1];
        if (e.shiftKey && document.activeElement === first) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }
    }
    return;
  }

  const mod = e.metaKey || e.ctrlKey;
  if (mod && e.shiftKey && e.key.toLowerCase() === "l") {
    if (state.status && state.status.unlocked) {
      e.preventDefault();
      lockNow();
    }
    return;
  }
  if (mod && e.key.toLowerCase() === "i") {
    if (state.status && state.status.unlocked && state.status.mode === "real") {
      e.preventDefault();
      state.uiMode = state.uiMode === "calm" ? "proof" : "calm";
      if (state.uiMode === "proof") {
        refreshDiskProof().then(render);
      } else {
        render();
      }
    }
    return;
  }
  if (mod && e.key.toLowerCase() === "s") {
    if (state.status && state.status.unlocked && isJournalTab(state.activeTab)) {
      e.preventDefault();
      saveActiveEntry();
    }
    return;
  }
  if (mod && e.key.toLowerCase() === "n") {
    if (state.status && state.status.unlocked && isJournalTab(state.activeTab)) {
      e.preventDefault();
      flushSaveSilent().then(() => {
        state.listSubView = "active";
        startNewDraft();
        render();
        document.getElementById("entryTitle")?.focus();
      });
    }
  }
});

refreshStatusAndView().catch((err) => {
  document.getElementById("app").innerHTML = `<div class="boot-state">Failed initializing sanctuary: ${esc(err)}</div>`;
});
