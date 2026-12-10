"use strict";

// Real Tauri v2 IPC bridge (zero external network calls; CSP sets connect-src 'none').
const invoke = (cmd, args = {}) => {
  if (!window.__TAURI__ || !window.__TAURI__.core || !window.__TAURI__.core.invoke) {
    return Promise.reject(new Error("Vahren desktop IPC runtime unavailable."));
  }
  return window.__TAURI__.core.invoke(cmd, args);
};

const state = {
  status: null,
  uiMode: "calm", // "calm" | "proof"
  activeTab: "inner-hearth", // real tabs or decoy tabs
  records: [],
  detachedPbee: [],
  selectedId: null,
  draftTitle: "",
  draftBody: "",
  draftUsePbee: false,
  searchQuery: "",
  diskProof: null,
  aiStatus: null,
  exportedShards: [],
  recoveryReport: null,
  busy: false,
  authError: "",
};

const REAL_TABS = [
  { id: "inner-hearth", label: "Inner Hearth", tag: "Private", tagClass: "gold" },
  { id: "family-estate", label: "Family & Life", tag: "Heirloom", tagClass: "emerald" },
  { id: "home-box", label: "Home Box (PBEE)", tag: "Tier-0", tagClass: "" },
  { id: "heirloom", label: "Heirloom Plan", tag: "3-of-5", tagClass: "" },
  { id: "local-ai", label: "Local AI", tag: "127.0.0.1", tagClass: "" },
  { id: "security", label: "Security & Decoy", tag: "Vault", tagClass: "" },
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
  return d.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function showToast(message, kind = "info") {
  const root = document.getElementById("toast-root");
  const el = document.createElement("div");
  el.className = `toast ${kind}`;
  el.textContent = message;
  root.appendChild(el);
  setTimeout(() => {
    el.remove();
  }, 3800);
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
  state.detachedPbee = res.detached_pbee_records || [];
  if (state.selectedId) {
    const found = state.records.find((r) => r.id === state.selectedId);
    if (found) {
      loadRecordIntoEditor(found);
      await refreshDiskProof();
      return;
    }
  }
  if (state.records.length > 0) {
    loadRecordIntoEditor(state.records[0]);
    await refreshDiskProof();
  } else {
    startNewDraft();
  }
}

function loadRecordIntoEditor(rec) {
  state.selectedId = rec.id;
  state.draftTitle = rec.title;
  state.draftBody = rec.body;
  state.draftUsePbee = Boolean(rec.pbee_sealed);
}

function startNewDraft() {
  state.selectedId = null;
  state.draftTitle = "";
  state.draftBody = "";
  state.draftUsePbee =
    state.activeTab === "inner-hearth" &&
    Boolean(state.status && state.status.token_dir_connected);
  state.diskProof = null;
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
              <p class="crest-sub">v0.1 Local-First Encrypted Sanctuary</p>
            </div>
          </div>

          <h2 class="auth-heading">Create your sanctuary.</h2>
          <p class="auth-copy">
            Everything stays encrypted on your own hardware using Argon2id and 256-bit XChaCha20-Poly1305. Zero accounts, zero cloud sync, zero trackers.
          </p>

          <form id="createForm">
            <div class="field">
              <label for="realPw">Sanctuary Passphrase</label>
              <input id="realPw" class="input" type="password" autocomplete="new-password" placeholder="At least 6 characters (a memorable phrase works best)" required />
            </div>
            <div class="field">
              <label for="realPwConfirm">Confirm Passphrase</label>
              <input id="realPwConfirm" class="input" type="password" autocomplete="new-password" placeholder="Repeat passphrase" required />
            </div>

            <details class="decoy-details">
              <summary>+ Optional: Add Travel Decoy Passphrase (Border Coercion Protection)</summary>
              <p style="margin:0 0 10px;font-size:12.5px;color:var(--text-muted);">
                Entering this separate passphrase opens an ordinary Notes / Packing / Recipes workspace with zero indication that a deeper sanctuary exists.
              </p>
              <div class="field" style="margin-bottom:0;">
                <label for="decoyPw">Travel Decoy Passphrase (Optional)</label>
                <input id="decoyPw" class="input" type="password" autocomplete="new-password" placeholder="Leave blank to fill Slot 1 with random noise" />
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
          Keys stay strictly in RAM while unlocked and are scrubbed immediately when you lock.
        </p>

        <form id="unlockForm">
          <div class="field">
            <label for="unlockPw">Passphrase</label>
            <input id="unlockPw" class="input" type="password" autocomplete="current-password" placeholder="Enter passphrase" autofocus required />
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
  let auraClass = "local";
  let auraLabel = "Offline & Private";
  if (s.paired_token_dir && s.token_dir_connected) {
    auraClass = "pbee";
    auraLabel = "Home Box Connected · Tier-0 PBEE";
  } else if (s.paired_token_dir && !s.token_dir_connected) {
    auraClass = "detached";
    auraLabel = "Home Box Disconnected · Tier-0 Sealed";
  }

  const navHtml = REAL_TABS.map((t) => {
    const active = state.activeTab === t.id ? "active" : "";
    const tagHtml = t.tag ? `<span class="nav-tag ${t.tagClass}">${esc(t.tag)}</span>` : "";
    return `<button type="button" class="nav-btn ${active}" data-tab="${t.id}">
      <span>${esc(t.label)}</span>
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
            <p>v0.1 Local Sanctuary</p>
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
          <div class="aura-pill ${auraClass}">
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
  // ZERO coercion tells: ordinary Personal Notes shell, zero Vahren/PBEE/Heirloom/Proof references.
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

function renderJournalSplit() {
  const isDecoy = state.status.mode === "decoy";
  const isHearth = state.activeTab === "inner-hearth";
  const isFamily = state.activeTab === "family-estate";

  const heading = isHearth
    ? "Inner Hearth"
    : isFamily
      ? "Family & Life"
      : DECOY_TABS.find((t) => t.id === state.activeTab)?.label || "Notes";

  const eyebrow = isHearth
    ? `<div class="eyebrow">INNER HEARTH · KEEP PRIVATE FOREVER (INCINERATE)</div>`
    : isFamily
      ? `<div class="eyebrow emerald">FAMILY &amp; LIFE · PASS TO FAMILY (BEQUEATH)</div>`
      : "";

  const q = state.searchQuery.trim().toLowerCase();
  const filtered = q
    ? state.records.filter(
        (r) =>
          r.title.toLowerCase().includes(q) ||
          r.body.toLowerCase().includes(q)
      )
    : state.records;

  const cardsHtml = filtered
    .map((r) => {
      const active = r.id === state.selectedId ? "active" : "";
      const pbeeBadge = r.pbee_sealed
        ? `<span class="nav-tag gold">Tier-0 PBEE</span>`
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

  const detachedHtml = state.detachedPbee
    .map(
      (stub) => `
      <div class="detached-card">
        <strong>Tier-0 Sealed · Token Disconnected</strong>
        <div style="font-size:12px;color:var(--text-secondary);margin-bottom:6px;">
          Reconnect your paired Home Box / USB folder to materialize this entry (${stub.ciphertext_bytes} B).
        </div>
        <code>S_node: ${esc(stub.node_share_preview_hex)}…</code>
      </div>
    `
    )
    .join("");

  const activeRecord = state.records.find((r) => r.id === state.selectedId) || null;
  const reflectionsHtml =
    activeRecord && activeRecord.reflections && activeRecord.reflections.length > 0
      ? `<div class="reflection-list">
          ${activeRecord.reflections
            .map(
              (rf) => `
            <div class="reflection-card">
              <div class="reflection-meta">${esc(rf.engine)} · ${esc(rf.model)} · ${esc(fmtDate(rf.created_at))}</div>
              <div class="reflection-body">${esc(rf.response)}</div>
            </div>
          `
            )
            .join("")}
        </div>`
      : "";

  const pbeeCheckboxHtml =
    !isDecoy && isHearth && state.status.token_dir_connected
      ? `<label class="pbee-toggle">
          <input type="checkbox" id="chkPbee" ${state.draftUsePbee ? "checked" : ""} />
          <span>Seal with Home Box (Tier-0 PBEE XOR Split)</span>
        </label>`
      : "";

  const reflectBtnHtml =
    !isDecoy && isHearth && state.selectedId
      ? `<button type="button" class="btn" id="btnReflect" ${state.busy ? "disabled" : ""}>
          ${state.busy ? "Reflecting Locally…" : "Reflect Quietly (127.0.0.1)"}
        </button>`
      : "";

  const deleteBtnHtml = state.selectedId
    ? `<button type="button" class="btn btn-danger btn-sm" id="btnDeleteEntry">Delete</button>`
    : "";

  let proofHtml = "";
  if (!isDecoy && state.diskProof) {
    const p = state.diskProof;
    proofHtml = `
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

  return `
    <div class="journal-split">
      <div class="entry-list-col">
        <div class="list-header">
          <div class="list-header-top">
            <h2>${esc(heading)}</h2>
            <button type="button" class="btn btn-sm btn-primary" id="btnNewEntry">+ New</button>
          </div>
          <input id="searchInput" class="input" type="search" placeholder="Search unlocked entries…" value="${esc(state.searchQuery)}" />
        </div>
        <div class="list-scroll">
          ${detachedHtml}
          ${cardsHtml || `<div class="empty-state">No entries yet. Write freely on the right.</div>`}
        </div>
      </div>

      <main class="editor-col">
        ${eyebrow}
        <input id="entryTitle" class="editor-title" type="text" placeholder="A quiet headline…" value="${esc(state.draftTitle)}" />
        <textarea id="entryBody" class="editor-body" placeholder="Write freely — encrypted on disk before leaving memory…">${esc(state.draftBody)}</textarea>

        <div class="editor-toolbar">
          <div class="toolbar-left">
            <button type="button" class="btn btn-primary" id="btnSaveEntry" ${state.busy ? "disabled" : ""}>
              ${state.selectedId ? "Save Changes (⌘S)" : "Save Privately (⌘S)"}
            </button>
            ${reflectBtnHtml}
            ${pbeeCheckboxHtml}
          </div>
          <div class="toolbar-right">
            ${deleteBtnHtml}
          </div>
        </div>

        ${reflectionsHtml}
        ${proofHtml}
      </main>
    </div>
  `;
}

function renderHomeBoxPanel() {
  const s = state.status;
  return `
    <main class="panel-scroll">
      <div class="eyebrow">TIER-0 PRESENCE-BOUND EPHEMERAL EXISTENCE (PBEE)</div>
      <h2 class="panel-title">Home Box &amp; Physical Token Pairing</h2>
      <p class="panel-sub">
        Pair any external USB drive, SD card, mounted NAS, or separate folder as your physical presence token. Inner Hearth entries sealed with PBEE are split via pure XOR (<code>M = S_node ⊕ S_token</code>) so <code>vault.db</code> alone carries provably zero mutual information whenever your drive is unplugged.
      </p>

      <div class="card">
        <h3>Paired Token Folder</h3>
        <div class="mono-box">
          Status: <strong>${s.paired_token_dir ? (s.token_dir_connected ? "CONNECTED — Tier-0 PBEE Active" : "DISCONNECTED — Sealed PBEE entries are unrecoverable") : "Not paired yet"}</strong><br/>
          Path: ${esc(s.paired_token_dir || "None selected")}
        </div>
        <div style="display:flex;flex-wrap:wrap;gap:10px;">
          <button type="button" class="btn btn-gold" id="btnPairToken">Choose USB Drive / Token Folder…</button>
          ${s.paired_token_dir ? `<button type="button" class="btn" id="btnRefreshToken">Recheck Connection</button>` : ""}
          ${s.paired_token_dir ? `<button type="button" class="btn btn-danger" id="btnDetachToken">Unpair Folder</button>` : ""}
        </div>
      </div>

      <div class="card">
        <h3>How to verify PBEE yourself</h3>
        <p>
          1. Pair an external USB drive or temporary test folder above.<br/>
          2. Create an entry in <strong>Inner Hearth</strong> with <em>Seal with Home Box (Tier-0 PBEE)</em> checked.<br/>
          3. Unplug the USB drive (or rename the folder) and refresh Inner Hearth — your entry immediately collapses into pure random <code>S_node</code> noise until the physical drive returns.
        </p>
      </div>
    </main>
  `;
}

function renderHeirloomPanel() {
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
      <div class="eyebrow emerald">3-OF-5 GF(256) SHAMIR ESTATE PROTOCOL</div>
      <h2 class="panel-title">Heirloom Plan &amp; Cryptographic Separation</h2>
      <p class="panel-sub">
        Your sanctuary uses two mathematically separate roots: <code>InnerHearthRoot</code> (never split — dies cleanly with you) and <code>EstateRoot</code> (split into 5 blind Shamir shards so any 3 recover <strong>Family &amp; Life</strong> cleanly).
      </p>

      <div class="card">
        <h3>1. Generate 5 Real Recovery Shards (.vahren-shard)</h3>
        <p>
          Splits <code>EstateRoot</code> over <code>GF(256)</code> using <code>vahren-core::heirloom</code>. Distribute these 5 files across separate trusted locations/guardians — any 1 or 2 shards reveal zero bits of information.
        </p>
        <button type="button" class="btn btn-gold" id="btnGenerateShards">Export 5 Recovery Shards to Folder…</button>
        ${shardsHtml}
      </div>

      <div class="card">
        <h3>2. Live Fire Drill: Verify What Your Heir Receives</h3>
        <p>
          Select any <strong>3</strong> <code>.vahren-shard</code> files from disk. Vahren reconstructs <code>EstateRoot</code> via Lagrange interpolation, unlocks every <strong>Family &amp; Life (BEQUEATH)</strong> entry straight from <code>vault.db</code>, and proves your <strong>Inner Hearth (INCINERATE)</strong> journal stays mathematically unreadable.
        </p>
        <button type="button" class="btn btn-primary" id="btnVerifyRecovery">Select 3 Shards &amp; Run Live Recovery…</button>
      </div>
    </main>
  `;
}

function renderLocalAiPanel() {
  const ai = state.aiStatus;
  return `
    <main class="panel-scroll">
      <div class="eyebrow">STRICTLY LOOPBACK-ONLY (127.0.0.1)</div>
      <h2 class="panel-title">Private Local AI Companion</h2>
      <p class="panel-sub">
        Vahren's WebView enforces CSP <code>connect-src 'none'</code> and its Rust AI client only binds IPv4 loopback <code>127.0.0.1</code> with zero DNS and zero TLS — cloud API calls are structurally impossible.
      </p>

      <div class="card">
        <h3>Local Daemon Status</h3>
        <div class="mono-box">
          Engine: <strong>${ai ? esc(ai.kind) : "Probing…"}</strong><br/>
          Endpoint: ${ai ? esc(ai.endpoint) : "127.0.0.1"}<br/>
          Active Model: ${ai && ai.active_model ? esc(ai.active_model) : "None detected"}<br/>
          Detected Models: ${ai && ai.models.length ? esc(ai.models.join(", ")) : "—"}
        </div>
        <p>${ai ? esc(ai.guidance) : "Checking 127.0.0.1:11434 (Ollama) and 127.0.0.1:8080 / 1234 (llama.cpp / LM Studio)…"}</p>
        <button type="button" class="btn btn-primary" id="btnProbeAi">Re-Scan 127.0.0.1 Now</button>
      </div>
    </main>
  `;
}

function renderSecurityPanel() {
  const s = state.status;
  return `
    <main class="panel-scroll">
      <div class="eyebrow">ZERO-TELL COERCION &amp; SOVEREIGN STORAGE</div>
      <h2 class="panel-title">Security, Vault Location &amp; Travel Decoy</h2>
      <p class="panel-sub">
        Both header slots in <code>vault.db</code> occupy identical fixed lengths so no forensic scan can tell whether Slot 1 holds a Travel Decoy workspace or uniform random noise.
      </p>

      <div class="card">
        <h3>Active Encrypted Vault</h3>
        <div class="mono-box">
          Database: ${esc(s.db_path)}<br/>
          KDF &amp; AEAD: ${esc(s.kdf_summary)}<br/>
          SQLite Security: PRAGMA secure_delete = ON · 512-byte bucket padding · Keyed BLAKE3 bucket tags
        </div>
        <div style="display:flex;flex-wrap:wrap;gap:10px;">
          <button type="button" class="btn" id="btnOpenVault">Switch Vault File…</button>
          <button type="button" class="btn" id="btnNewVault">Create New Vault File…</button>
        </div>
      </div>

      <div class="card">
        <h3>Configure or Rotate Travel Decoy Passphrase (Slot 1)</h3>
        <p>
          Sets a separate passphrase that unlocks an innocent Personal Notes / Packing / Recipes notebook with zero Vahren branding or crypto cues.
        </p>
        <form id="decoyConfigForm">
          <div class="field">
            <label for="cfgRealPw">Current Sanctuary Passphrase</label>
            <input id="cfgRealPw" class="input" type="password" required />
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

function renderModal() {
  const root = document.getElementById("modal-root");
  if (!state.recoveryReport) {
    root.innerHTML = "";
    return;
  }
  const rep = state.recoveryReport;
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

  root.innerHTML = `
    <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="recTitle">
      <div class="modal-box">
        <div class="modal-head">
          <h2 id="recTitle">3-of-5 Heirloom Recovery Verified</h2>
          <button type="button" class="btn btn-sm" id="btnCloseModal">Close (Esc)</button>
        </div>
        <div class="mono-box">
          ${esc(rep.incineration_proof_summary)}<br/>
          Shards verified: ${esc(rep.shards_used.join(" · "))}
        </div>
        <div class="eyebrow emerald" style="margin-bottom:10px;">
          UNLOCKED CLEANLY FOR HEIR (${rep.recovered_bequeath_records.length})
        </div>
        ${unlockedCards || `<p style="color:var(--text-muted);">No Family &amp; Life entries exist in this vault yet.</p>`}
        <div class="eyebrow" style="margin-top:16px;color:#fda4af;">
          COMPLETELY ABSENT / CRYPTOGRAPHICALLY UNREADABLE (${rep.unreadable_private_records_count})
        </div>
        <p style="font-size:13px;color:var(--text-secondary);margin-top:4px;">
          Every Inner Hearth (<code>INCINERATE</code>) record failed Poly1305 authentication against the reconstructed <code>EstateRoot</code>.
        </p>
      </div>
    </div>
  `;

  document.getElementById("btnCloseModal")?.addEventListener("click", () => {
    state.recoveryReport = null;
    renderModal();
  });
  document.getElementById("modalBackdrop")?.addEventListener("click", (e) => {
    if (e.target.id === "modalBackdrop") {
      state.recoveryReport = null;
      renderModal();
    }
  });
}

function bindAuthEvents() {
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

function bindWorkspaceEvents() {
  document.querySelectorAll("[data-tab]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      state.activeTab = btn.getAttribute("data-tab");
      state.selectedId = null;
      state.searchQuery = "";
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
      if (state.uiMode === "proof") {
        await refreshDiskProof();
      }
      render();
    });
  });

  document.getElementById("btnLockTop")?.addEventListener("click", lockNow);
  document.getElementById("btnLockSidebar")?.addEventListener("click", lockNow);

  document.getElementById("btnExportMd")?.addEventListener("click", () => exportVault("markdown"));
  document.getElementById("btnExportJson")?.addEventListener("click", () => exportVault("json"));

  // Journal split bindings
  document.getElementById("btnNewEntry")?.addEventListener("click", () => {
    startNewDraft();
    render();
    document.getElementById("entryTitle")?.focus();
  });

  document.getElementById("searchInput")?.addEventListener("input", (e) => {
    state.searchQuery = e.target.value;
    const pos = e.target.selectionStart;
    render();
    const inp = document.getElementById("searchInput");
    if (inp) {
      inp.focus();
      inp.setSelectionRange(pos, pos);
    }
  });

  document.querySelectorAll("[data-entry-id]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.getAttribute("data-entry-id");
      const rec = state.records.find((r) => r.id === id);
      if (rec) {
        loadRecordIntoEditor(rec);
        await refreshDiskProof();
        render();
      }
    });
  });

  document.getElementById("entryTitle")?.addEventListener("input", (e) => {
    state.draftTitle = e.target.value;
  });
  document.getElementById("entryBody")?.addEventListener("input", (e) => {
    state.draftBody = e.target.value;
  });
  document.getElementById("chkPbee")?.addEventListener("change", (e) => {
    state.draftUsePbee = e.target.checked;
  });

  document.getElementById("btnSaveEntry")?.addEventListener("click", saveActiveEntry);
  document.getElementById("btnDeleteEntry")?.addEventListener("click", deleteActiveEntry);
  document.getElementById("btnReflect")?.addEventListener("click", reflectActiveEntry);

  // Home Box PBEE bindings
  document.getElementById("btnPairToken")?.addEventListener("click", async () => {
    try {
      const updated = await invoke("choose_and_pair_token_dir");
      if (updated) {
        state.status = updated;
        showToast("Physical token folder paired for Tier-0 PBEE.", "success");
        render();
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnRefreshToken")?.addEventListener("click", async () => {
    await refreshStatusAndView();
    showToast(
      state.status.token_dir_connected
        ? "Token folder connected."
        : "Token folder is still disconnected.",
      state.status.token_dir_connected ? "success" : "error"
    );
  });
  document.getElementById("btnDetachToken")?.addEventListener("click", async () => {
    try {
      state.status = await invoke("detach_token_dir");
      showToast("Token folder unpaired.", "info");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  // Heirloom bindings
  document.getElementById("btnGenerateShards")?.addEventListener("click", async () => {
    try {
      const shards = await invoke("export_heirloom_shards_dialog");
      if (shards) {
        state.exportedShards = shards;
        showToast("Generated 5 GF(256) Shamir recovery shards.", "success");
        render();
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnVerifyRecovery")?.addEventListener("click", runHeirRecovery);

  // Local AI probe
  document.getElementById("btnProbeAi")?.addEventListener("click", async () => {
    try {
      state.aiStatus = await invoke("probe_local_ai");
      render();
      showToast(
        state.aiStatus.available
          ? `Connected to ${state.aiStatus.kind} (${state.aiStatus.active_model}).`
          : "No local LLM daemon found on 127.0.0.1.",
        state.aiStatus.available ? "success" : "info"
      );
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  // Security panel bindings
  document.getElementById("btnOpenVault")?.addEventListener("click", () => switchVault(false));
  document.getElementById("btnNewVault")?.addEventListener("click", () => switchVault(true));
  document.getElementById("decoyConfigForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const realPw = document.getElementById("cfgRealPw").value;
    const decoyPw = document.getElementById("cfgDecoyPw").value;
    state.busy = true;
    render();
    try {
      await invoke("configure_decoy", {
        currentRealPassphrase: realPw,
        decoyPassphrase: decoyPw,
      });
      state.busy = false;
      showToast("Travel Decoy passphrase sealed into Slot 1.", "success");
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
    state.busy = false;
    await loadActiveChamber();
    showToast(
      saved.pbee_sealed
        ? "Saved & split across vault.db + USB token (Tier-0 PBEE)."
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

async function deleteActiveEntry() {
  if (!state.selectedId) return;
  try {
    await invoke("delete_entry", {
      chamber: state.activeTab,
      recordId: state.selectedId,
    });
    state.selectedId = null;
    await loadActiveChamber();
    showToast("Entry permanently deleted & scrubbed.", "info");
    render();
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function reflectActiveEntry() {
  if (!state.selectedId) return;
  state.busy = true;
  render();
  try {
    const updated = await invoke("reflect_on_entry", {
      chamber: state.activeTab,
      recordId: state.selectedId,
    });
    state.busy = false;
    await loadActiveChamber();
    loadRecordIntoEditor(updated);
    showToast("Quiet local reflection added.", "success");
    render();
  } catch (err) {
    state.busy = false;
    showToast(String(err), "error");
    render();
  }
}

async function runHeirRecovery() {
  try {
    const report = await invoke("verify_heir_recovery_dialog");
    if (report) {
      state.recoveryReport = report;
      renderModal();
    }
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function exportVault(format) {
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
  try {
    const updated = await invoke("switch_vault_dialog", { createNew });
    if (updated) {
      state.status = updated;
      state.records = [];
      state.detachedPbee = [];
      state.selectedId = null;
      state.authError = "";
      showToast(`Switched vault to ${updated.db_path}`, "info");
      render();
    }
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function lockNow() {
  try {
    state.status = await invoke("lock_sanctuary");
    state.records = [];
    state.detachedPbee = [];
    state.selectedId = null;
    state.draftTitle = "";
    state.draftBody = "";
    state.diskProof = null;
    state.authError = "";
    render();
    showToast("Locked — in-RAM keys zeroized.", "info");
  } catch (err) {
    showToast(String(err), "error");
  }
}

// Global keyboard shortcuts: ⌘I (Calm/Proof), ⌘⇧L (Lockdown), ⌘S (Save), Escape (Close modal)
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && state.recoveryReport) {
    state.recoveryReport = null;
    renderModal();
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
  }
});

refreshStatusAndView().catch((err) => {
  document.getElementById("app").innerHTML = `<div class="boot-state">Failed initializing sanctuary: ${esc(err)}</div>`;
});
