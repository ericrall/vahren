"use strict";

// Real Tauri v2 IPC bridge (CSP enforces connect-src 'none'; zero outbound network).
const invoke = (cmd, args = {}) => {
  if (!window.__TAURI__ || !window.__TAURI__.core || !window.__TAURI__.core.invoke) {
    return Promise.reject(new Error("Vahren desktop runtime unavailable."));
  }
  return window.__TAURI__.core.invoke(cmd, args);
};

const listenEvent = (name, handler) => {
  if (window.__TAURI__ && window.__TAURI__.event && window.__TAURI__.event.listen) {
    return window.__TAURI__.event.listen(name, handler);
  }
  return Promise.resolve(() => {});
};

function detectInitialTheme() {
  try {
    const saved = window.localStorage.getItem("vahren_theme");
    if (saved === "paper" || saved === "dark") return saved;
  } catch {}
  if (window.matchMedia && window.matchMedia("(prefers-color-scheme: light)").matches) {
    return "paper";
  }
  return "paper"; // Warm Linen Paper default for everyday clarity
}

const state = {
  status: null,
  touchId: { supported: false, enrolled: false, user_presence: false, entitled: false, enabled: false, detail: "" },
  theme: detectInitialTheme(), // "paper" | "dark"
  uiMode: "calm", // "calm" | "proof" (Proof Mode toggled in Settings -> Advanced Protection or ⌘I)
  editorMode: "write", // "write" | "preview"
  activeTab: "chat", // "chat" | "inner-hearth" | "family-estate" | "settings" | decoy tabs
  chatThreads: [],
  chatTrashedThreads: [],
  activeChatThread: null,
  chatSearchQuery: "",
  chatPromptDraft: "",
  chatTier: "on_device_silicon", // "apple_foundation" | "on_device_silicon" | "home_box_lan"
  chatTierManual: false,
  dismissedUpgradeStrip: false,
  chatStreaming: false,
  chatStreamingText: "",
  attachableNotes: [],
  scannedLocalGgufs: null,
  scanningLocalGgufs: false,
  homeBoxAiStatus: null,
  homeBoxProbing: false,
  familySubTab: "notes", // "notes" | "envelopes"
  listSubView: "active", // "active" | "trash"
  onboardingStep: null, // null | 2 | 3
  onboardingUsePassword: false, // false -> default to 1-click Touch ID when available
  onboardingPassphrase: null, // held transiently ONLY between Step 1 -> Step 2 for 1-click Touch ID
  onboardingKit: null,
  dismissedBackupBanner: false,
  updater: null,
  inlineRecoveryKit: null,
  records: [],
  trashedRecords: [],
  detachedPbee: [],
  attachments: [],
  selectedId: null,
  draftTitle: "",
  draftBody: "",
  draftTags: "",
  draftDateStr: "",
  draftUsePbee: false,
  dirty: false,
  saveStatusText: "",
  searchQuery: "",
  diskProof: null,
  transientGuide: null,
  aiStatus: null,
  localModels: null,
  downloadingModelId: null,
  downloadProgress: null,
  aiLens: "quiet_mirror",
  streamingText: "",
  isStreamingAi: false,
  memoryOverview: null,
  relatedMemories: [],
  memoryDrawerOpen: false,
  syncConfig: null,
  syncHealth: null,
  syncRelayDraft: "",
  syncBusy: false,
  icloudProbe: null,
  icloudSyncBusy: false,
  icloudLastReport: null,
  discoveredCompanions: [],
  scanningCompanions: false,
  scannedCompanionsOnce: false,
  transferOffer: null,
  transferClaimed: false,
  openingRecordId: null,
  airgapStream: null,
  airgapFrameIdx: 0,
  airgapPaused: false,
  airgapFps: 4,
  airgapBusy: false,
  protectionTab: null, // null -> auto ("paired" if high_isolation_mode else "everyday") | "everyday" | "paired" | "offline"
  moveVaultMode: "wifi", // "wifi" | "camera"
  guardianNames: [
    "Home Fireproof Safe",
    "Partner / Spouse",
    "Sibling or Close Friend",
    "Trusted Parent or Advisor",
    "Offsite Backup / Bank Box",
  ],
  exportedShards: [],
  envelopeSlots: [null, null, null], // 3-slot collector for Family Envelope recovery
  pulse: null,
  recordingVoice: false,
  activeAudioUrl: null,
  activeAudioId: null,
  modal: null,
  cmdQuery: "",
  cmdHits: [],
  lastFocusEl: null,
  busy: false,
  authError: "",
};

let autoSaveTimer = null;
let icloudSyncTimer = null;
let icloudPollTicks = 0;
let lastActivityMs = Date.now();
let mediaRecorder = null;
let recordedChunks = [];
let activeMicStream = null;
let lockInFlight = false;

// Primary navigation: Private Chat first, My Vault directly beside it, Settings below.
const REAL_TABS = [
  { id: "chat", calm: "Private Chat", proof: "Private AI Chat", calmTag: "Local AI", proofTag: "OFFLINE", tagClass: "emerald" },
  { id: "inner-hearth", calm: "My Vault", proof: "Inner Hearth", calmTag: "Private", proofTag: "LOCAL", tagClass: "gold" },
  { id: "settings", calm: "Settings", proof: "Settings & Proof", calmTag: "", proofTag: "Vault", tagClass: "" },
];

const CHAT_STARTERS = [
  {
    title: "Think Through a Hard Decision",
    sub: "Weigh trade-offs candidly with zero cloud logs or training.",
    prompt: "Help me think through a difficult personal or career decision objectively. Ask me 3 sharp clarifying questions first before suggesting options.",
  },
  {
    title: "Prep for a Doctor or Attorney",
    sub: "Organize symptoms, dates, and key questions before your visit.",
    prompt: "Help me organize a clear, chronological list of facts and focused questions to bring to my upcoming appointment.",
  },
  {
    title: "Review a Private Note or PDF",
    sub: "Click Attach Note / PDF above to analyze your own files strictly in RAM.",
    prompt: "Summarize the key points, obligations, and potential risks in my attached vault documents, citing which note each point comes from.",
  },
  {
    title: "Draft & Brainstorm Unfiltered",
    sub: "Work through raw drafts that never leave your hardware.",
    prompt: "I want to brainstorm freely on a confidential project. Help me structure my rough notes into a crisp one-page brief.",
  },
];

function isChatRecord(r) {
  return Boolean(
    r &&
      (String(r.id || "").startsWith("chat-") ||
        (Array.isArray(r.tags) && r.tags.includes("__vahren_chat__")))
  );
}

const DECOY_TABS = [
  { id: "decoy-notes", label: "Notes" },
  { id: "decoy-packing", label: "Packing" },
  { id: "decoy-recipes", label: "Recipes" },
];

const JOURNAL_STARTERS = [
  {
    id: "decision",
    title: "Candid Writing & Major Decisions",
    sub: "Career pivots, creative drafts, or personal crossroads kept wholly on your Mac.",
    entryTitle: "Thinking Through a Decision",
    body: "The choice in front of me:\n\nWhat I really want (unedited):\n\nWhat I'm weighing honestly:\n\nOne clear next step:\n",
    tags: "#decision #clarity",
  },
  {
    id: "health",
    title: "Health, Therapy & Voice Notes",
    sub: "Session notes, symptoms, doctor questions, or lab PDFs kept in clear order.",
    entryTitle: "Health & Therapy Notes",
    body: "Key takeaways or patterns I noticed:\n\nQuestions for my next appointment:\n\nRecords or voice memos to keep here:\n",
    tags: "#health #therapy",
  },
  {
    id: "counsel",
    title: "Sealed Letters for Counsel or Clinicians",
    sub: "Negotiation timelines or legal prep, exportable as a sealed .vahren-counsel letter.",
    entryTitle: "Confidential Timeline & Notes",
    body: "Key dates and facts:\n\nQuestions to discuss with my attorney / advisor:\n\nDocuments to attach here:\n",
    tags: "#work #confidential",
  },
  {
    id: "docs",
    title: "Vital Documents & Voice Archive",
    sub: "Keep contracts, passport scans, tax PDFs, and locally transcribed voice memos.",
    entryTitle: "Vital Documents & Scans",
    body: "Documents kept in this entry (click '+ Attach PDF or Photo' below):\n\n- \n",
    tags: "#docs #archive",
  },
];

function esc(str) {
  return String(str ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function chamberDisplayName(ch) {
  if (ch === "inner-hearth") return state.uiMode === "proof" ? "Inner Hearth" : "My Vault";
  if (ch === "family-estate") return state.uiMode === "proof" ? "Shared Recovery" : "Shared Folder";
  const decoy = DECOY_TABS.find((t) => t.id === ch);
  return decoy ? decoy.label : ch;
}

function timeGreeting() {
  const hr = new Date().getHours();
  if (hr < 12) return "Good morning.";
  if (hr < 17) return "Good afternoon.";
  return "Welcome back.";
}

function fmtDate(epochSecs) {
  if (!epochSecs) return "Just now";
  const d = new Date(epochSecs * 1000);
  return d.toLocaleString(undefined, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });
}

function fmtShortDay() {
  return new Date().toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

function epochToDateInput(epochSecs) {
  const d = epochSecs ? new Date(epochSecs * 1000) : new Date();
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, "0");
  const day = String(d.getDate()).padStart(2, "0");
  return `${y}-${m}-${day}`;
}

function dateInputToEpoch(dateStr) {
  if (!dateStr) return null;
  const parts = dateStr.split("-").map(Number);
  if (parts.length !== 3 || parts.some(Number.isNaN)) return null;
  const dt = new Date(parts[0], parts[1] - 1, parts[2], 12, 0, 0);
  return Math.floor(dt.getTime() / 1000);
}

function fmtBytes(n) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} MB`;
  return `${(n / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function fmtEta(secs) {
  if (secs == null || !Number.isFinite(secs) || secs <= 0) return "";
  if (secs < 60) return `~${Math.round(secs)}s left`;
  const m = Math.floor(secs / 60);
  const s = Math.round(secs % 60);
  return `~${m}m ${s}s left`;
}

function fmtDownloadProgress(p) {
  if (!p) return "Connecting…";
  if (p.phase === "resolving") return "Connecting to CDN…";
  if (p.phase === "verifying") return `Verifying SHA-256 · ${p.pct || 0}%`;
  if (p.phase === "starting") return "Starting Apple Silicon Metal GPU…";
  const speedStr = p.bytes_per_sec > 0 ? ` · ${(p.bytes_per_sec / (1024 * 1024)).toFixed(1)} MB/s` : "";
  const etaStr = fmtEta(p.eta_secs);
  return `${p.pct || 0}% · ${fmtBytes(p.downloaded_bytes || 0)} / ${fmtBytes(p.total_bytes || 0)}${speedStr}${etaStr ? ` · ${etaStr}` : ""}`;
}

function syncDefaultChatTier() {
  if (state.chatTierManual) return;
  const localRunning = Boolean(state.aiStatus && state.aiStatus.available);
  const afAvailable = Boolean(state.localModels && state.localModels.apple_foundation_available);
  if (!localRunning && afAvailable) {
    state.chatTier = "apple_foundation";
  } else if (localRunning && state.chatTier === "apple_foundation") {
    state.chatTier = "on_device_silicon";
  }
}

function parseTagsInput(str) {
  return String(str || "")
    .split(/[,\s]+/)
    .map((t) => t.trim().replace(/^#+/, "").toLowerCase())
    .filter(Boolean);
}

function setTheme(theme) {
  state.theme = theme === "dark" ? "dark" : "paper";
  try {
    window.localStorage.setItem("vahren_theme", state.theme);
  } catch {}
  syncBodyAura();
  render();
}

// Clean XSS-safe lightweight Markdown renderer for Write | Preview mode
function renderSafeMarkdown(md) {
  const lines = String(md || "").split("\n");
  let html = "";
  let inList = false;

  const fmtInline = (text) => {
    let s = esc(text);
    s = s.replace(/`([^`]+)`/g, "<code>$1</code>");
    s = s.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
    s = s.replace(/\*([^*]+)\*/g, "<em>$1</em>");
    return s;
  };

  for (const rawLine of lines) {
    const line = rawLine.trimEnd();
    if (/^\s*[-*]\s+/.test(line)) {
      if (!inList) {
        html += "<ul>";
        inList = true;
      }
      let item = line.replace(/^\s*[-*]\s+/, "");
      if (item.startsWith("[x] ") || item.startsWith("[X] ")) {
        item = "☑ " + item.slice(4);
      } else if (item.startsWith("[ ] ")) {
        item = "☐ " + item.slice(4);
      }
      html += `<li>${fmtInline(item)}</li>`;
      continue;
    }
    if (inList) {
      html += "</ul>";
      inList = false;
    }
    if (!line.trim()) continue;
    if (/^---+$/.test(line.trim())) {
      html += "<hr/>";
    } else if (line.startsWith("### ")) {
      html += `<h3>${fmtInline(line.slice(4))}</h3>`;
    } else if (line.startsWith("## ")) {
      html += `<h2>${fmtInline(line.slice(3))}</h2>`;
    } else if (line.startsWith("# ")) {
      html += `<h1>${fmtInline(line.slice(2))}</h1>`;
    } else if (line.startsWith("> ")) {
      html += `<blockquote>${fmtInline(line.slice(2))}</blockquote>`;
    } else {
      html += `<p>${fmtInline(line)}</p>`;
    }
  }
  if (inList) html += "</ul>";
  return html || `<p style="color:var(--text-muted);">Nothing written yet.</p>`;
}

function measureStrength(pw) {
  let score = 0;
  if (pw.length >= 6) score += 20;
  if (pw.length >= 12) score += 25;
  if (pw.length >= 18) score += 20;
  if (/[A-Z]/.test(pw) && /[a-z]/.test(pw)) score += 15;
  if (/\d/.test(pw) || /[^A-Za-z0-9]/.test(pw)) score += 20;
  if (score < 40) return { pct: Math.max(15, score), label: "A bit short: try 3 or 4 everyday words together", color: "var(--rose)" };
  if (score < 75) return { pct: score, label: "Good: adding one more word makes it even stronger", color: "var(--gold)" };
  return { pct: 100, label: "Strong, memorable password", color: "var(--emerald)" };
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

function revokeAudioBlob() {
  if (state.activeAudioUrl) {
    URL.revokeObjectURL(state.activeAudioUrl);
    state.activeAudioUrl = null;
    state.activeAudioId = null;
  }
}

function syncBodyAura() {
  document.body.setAttribute("data-theme", state.theme);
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

function isEditingNotesView() {
  if (state.activeTab === "family-estate" && state.familySubTab === "envelopes") return false;
  return isJournalTab(state.activeTab);
}

function updateSaveIndicator(text, cls = "") {
  state.saveStatusText = text;
  const el = document.getElementById("saveStatus");
  if (el) {
    el.textContent = text;
    el.className = `save-status ${cls}`;
  }
}

function updateWordCountOnly() {
  const el = document.getElementById("wordCount");
  if (!el) return;
  const words = state.draftBody.trim() ? state.draftBody.trim().split(/\s+/).length : 0;
  const mins = Math.max(1, Math.round(words / 200));
  el.textContent = words ? `${words} words · ~${mins} min` : "0 words";
}

function scheduleAutoSave() {
  state.dirty = true;
  updateSaveIndicator("Saving…", "dirty");
  updateWordCountOnly();
  if (autoSaveTimer) clearTimeout(autoSaveTimer);
  autoSaveTimer = setTimeout(() => {
    if (state.dirty && state.status && state.status.unlocked && isEditingNotesView()) {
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
  if (icloudSyncTimer) {
    clearTimeout(icloudSyncTimer);
    icloudSyncTimer = null;
  }
  state.icloudSyncBusy = false;
  state.icloudLastReport = null;
  if (!state.dirty || !state.status || !state.status.unlocked || !isEditingNotesView()) {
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
  updateSaveIndicator("Saving privately…", "dirty");
  try {
    const saved = await invoke("save_entry", {
      chamber: state.activeTab,
      existingId: state.selectedId,
      title: state.draftTitle,
      body: state.draftBody,
      usePbee: state.draftUsePbee,
      tags: parseTagsInput(state.draftTags),
      createdAtOverride: dateInputToEpoch(state.draftDateStr),
    });
    state.selectedId = saved.id;
    state.dirty = false;
    const res = await invoke("list_chamber", { chamber: state.activeTab });
    state.records = (res.records || []).filter((r) => !isChatRecord(r));
    state.trashedRecords = (res.trashed_records || []).filter((r) => !isChatRecord(r));
    state.detachedPbee = res.detached_pbee_records || [];
    updateListScrollOnly();
    updateSaveIndicator("Saved privately", "saved");
    scheduleIcloudSync();
    if (state.uiMode === "proof") {
      await refreshDiskProof();
      renderProofBoxOnly();
    }
    return true;
  } catch (err) {
    updateSaveIndicator("Could not save", "dirty");
    showToast(String(err), "error");
    return false;
  }
}

async function refreshIcloudProbe() {
  try {
    state.icloudProbe = await invoke("icloud_drive_probe");
  } catch {
    state.icloudProbe = null;
  }
}

function scheduleIcloudSync() {
  if (
    !state.status ||
    !state.status.unlocked ||
    state.status.mode !== "real" ||
    !state.status.icloud_folder_path
  ) {
    return;
  }
  if (icloudSyncTimer) clearTimeout(icloudSyncTimer);
  icloudSyncTimer = setTimeout(() => {
    icloudSyncTimer = null;
    runBackgroundIcloudSync({ writeSnapshot: true, silent: true, reloadIfPulled: true });
  }, 3500);
}

async function runBackgroundIcloudSync({ writeSnapshot = false, silent = true, reloadIfPulled = true } = {}) {
  if (
    state.icloudSyncBusy ||
    !state.status ||
    !state.status.unlocked ||
    state.status.mode !== "real" ||
    !state.status.icloud_folder_path
  ) {
    return null;
  }
  state.icloudSyncBusy = true;
  if (!silent) render();
  try {
    const report = await invoke("sync_icloud_now", { writeSnapshot });
    state.icloudSyncBusy = false;
    if (!report) {
      if (!silent) render();
      return null;
    }
    state.icloudLastReport = report;
    state.status = await invoke("vault_status").catch(() => state.status);
    const pulled =
      (report.pulled_inner_frames || 0) +
      (report.pulled_family_frames || 0) +
      (report.pulled_attachments || 0);
    const pushed =
      (report.pushed_inner_frames || 0) +
      (report.pushed_family_frames || 0) +
      (report.pushed_attachments || 0);
    if (pulled > 0 && reloadIfPulled && state.activeTab === "chat" && !state.chatStreaming) {
      await loadChatThreads({ keepActive: true, autoSelectFirst: false });
      showToast(
        `Synced ${pulled} encrypted update${pulled === 1 ? "" : "s"} from iCloud Drive.`,
        "success"
      );
      render();
    } else if (pulled > 0 && reloadIfPulled && isJournalTab(state.activeTab) && !state.dirty) {
      await loadActiveChamber();
      showToast(
        `Synced ${pulled} encrypted update${pulled === 1 ? "" : "s"} from iCloud Drive${report.conflict_copies_created ? ` (${report.conflict_copies_created} conflict copy kept)` : ""}.`,
        "success"
      );
      render();
    } else if (!silent) {
      const snapStr = report.snapshot_bytes ? ` · Snapshot ${fmtBytes(report.snapshot_bytes)}` : "";
      showToast(
        `Encrypted sync complete (+${pushed} sent, +${pulled} received${snapStr}).`,
        "success"
      );
      render();
    } else if (state.activeTab === "settings") {
      render();
    }
    return report;
  } catch (err) {
    state.icloudSyncBusy = false;
    if (!silent) {
      showToast(String(err), "error");
      render();
    }
    return null;
  }
}

async function refreshStatusAndView() {
  state.status = await invoke("vault_status");
  try {
    state.touchId = await invoke("touchid_status");
  } catch {
    state.touchId = { supported: false, enrolled: false, user_presence: false, entitled: false, enabled: false, detail: "" };
  }

  if (!state.status.unlocked) {
    await refreshIcloudProbe();
  }

  if (state.status.unlocked) {
    if (state.status.mode === "decoy") {
      state.onboardingStep = null;
      state.onboardingPassphrase = null;
      if (!DECOY_TABS.some((t) => t.id === state.activeTab)) {
        state.activeTab = "decoy-notes";
      }
    } else if (!REAL_TABS.some((t) => t.id === state.activeTab)) {
      state.activeTab = "chat";
    }
    if (state.activeTab === "chat" && state.status.mode === "real") {
      await loadChatThreads({ keepActive: true, autoSelectFirst: true });
    } else if (isJournalTab(state.activeTab)) {
      await loadActiveChamber();
    }
    if (state.status.mode === "real") {
      if (!state.aiStatus) {
        invoke("probe_local_ai")
          .then((res) => {
            state.aiStatus = res;
            syncDefaultChatTier();
            if (state.activeTab === "chat" || state.activeTab === "settings") render();
          })
          .catch(() => {});
      }
      if (!state.localModels) {
        invoke("local_models_status")
          .then((res) => {
            state.localModels = res;
            syncDefaultChatTier();
            if (state.activeTab === "chat" || state.activeTab === "settings") render();
          })
          .catch(() => {});
      }
      if (!state.syncConfig) {
        invoke("get_sync_config")
          .then((cfg) => {
            state.syncConfig = cfg;
            if (cfg && cfg.relay_url && !state.syncRelayDraft) {
              state.syncRelayDraft = cfg.relay_url;
            }
          })
          .catch(() => {});
      }
    }
    if (state.status.mode === "real" && state.status.icloud_folder_path) {
      runBackgroundIcloudSync({ writeSnapshot: false, silent: true, reloadIfPulled: true }).catch(() => {});
    }
  }
  syncBodyAura();
  render();
}

async function loadChatThreads({ keepActive = true, autoSelectFirst = false } = {}) {
  if (!state.status || !state.status.unlocked || state.status.mode !== "real") return;
  try {
    const [active, trashed] = await invoke("list_chat_threads");
    state.chatThreads = active || [];
    state.chatTrashedThreads = trashed || [];
    const highIsolation = Boolean(state.status.high_isolation_mode);
    if (keepActive && state.activeChatThread) {
      const stillExists = state.chatThreads.some((t) => t.id === state.activeChatThread.id);
      if (stillExists) {
        state.activeChatThread = await invoke("open_chat_thread", {
          threadId: state.activeChatThread.id,
        });
      } else {
        state.activeChatThread = null;
      }
    } else if (!state.activeChatThread && autoSelectFirst && !highIsolation && state.chatThreads.length > 0) {
      state.activeChatThread = await invoke("open_chat_thread", {
        threadId: state.chatThreads[0].id,
      });
    }
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function loadActiveChamber() {
  revokeAudioBlob();
  const res = await invoke("list_chamber", { chamber: state.activeTab });
  state.records = (res.records || []).filter((r) => !isChatRecord(r));
  state.trashedRecords = (res.trashed_records || []).filter((r) => !isChatRecord(r));
  state.detachedPbee = res.detached_pbee_records || [];
  state.transientGuide = null;

  const pool = state.listSubView === "trash" ? state.trashedRecords : state.records;
  const highIsolation = Boolean(
    state.status && state.status.mode === "real" && state.status.high_isolation_mode
  );
  if (highIsolation) {
    // In Assume-Spyware Mode, never bulk-open or auto-decrypt a note on chamber load.
    // Keep the currently open note if it is already loaded in the editor; otherwise show blank canvas.
    if (!state.selectedId) {
      startNewDraft();
    }
    return;
  }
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

async function openRecordOnDemand(recordId, isPbeeStub = false) {
  await flushSaveSilent();
  const highIsolation = Boolean(
    state.status && state.status.mode === "real" && state.status.high_isolation_mode
  );
  if (highIsolation || isPbeeStub) {
    // Immediately clear previous note body from UI memory before fetching the requested note.
    state.draftBody = "";
    state.draftTitle = "";
    state.selectedId = null;
    state.openingRecordId = recordId;
    state.transientGuide = null;
    render();
    try {
      const full = await invoke("open_record", {
        chamber: state.activeTab,
        recordId,
      });
      state.openingRecordId = null;
      loadRecordIntoEditor(full);
      await loadRecordSideData();
      render();
    } catch (err) {
      state.openingRecordId = null;
      startNewDraft();
      showToast(String(err), "error");
      render();
    }
    return;
  }

  const pool = state.listSubView === "trash" ? state.trashedRecords : state.records;
  const rec = pool.find((r) => r.id === recordId);
  if (rec) {
    loadRecordIntoEditor(rec);
    state.transientGuide = null;
    await loadRecordSideData();
    render();
  }
}

function loadRecordIntoEditor(rec) {
  revokeAudioBlob();
  state.selectedId = rec.id;
  state.draftTitle = rec.title;
  state.draftBody = rec.body;
  state.draftTags = (rec.tags || []).map((t) => `#${t}`).join(" ");
  state.draftDateStr = epochToDateInput(rec.created_at);
  state.draftUsePbee = Boolean(rec.pbee_sealed);
  state.dirty = false;
  state.saveStatusText = "Saved privately";
}

function startNewDraft() {
  revokeAudioBlob();
  state.selectedId = null;
  state.draftTitle = "";
  state.draftBody = "";
  state.draftTags = "";
  state.draftDateStr = epochToDateInput(null);
  state.draftUsePbee =
    state.activeTab === "inner-hearth" &&
    Boolean(state.status && state.status.token_dir_connected);
  state.dirty = false;
  state.saveStatusText = "";
  state.attachments = [];
  state.diskProof = null;
  state.transientGuide = null;
  state.editorMode = "write";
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
    root.innerHTML = `<div class="boot-state">Opening Vahren…</div>`;
    return;
  }
  if (!state.status.unlocked) {
    root.innerHTML = renderAuthScreen();
    bindAuthEvents();
    renderModal();
    return;
  }
  if (state.status.mode === "real" && state.onboardingStep) {
    root.innerHTML = renderOnboardingWizardStep();
    bindOnboardingWizardEvents();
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

function renderThemeSwitchHtml() {
  return `
    <div class="mode-switch" role="group" aria-label="Appearance">
      <button type="button" class="mode-btn" data-theme-val="paper" aria-pressed="${state.theme === "paper"}">Paper</button>
      <button type="button" class="mode-btn" data-theme-val="dark" aria-pressed="${state.theme === "dark"}">Dark</button>
    </div>
  `;
}

function renderAuthScreen() {
  const s = state.status;
  const errHtml = state.authError
    ? `<div class="auth-error" role="alert">${esc(state.authError)}</div>`
    : "";

  if (!s.initialized) {
    const tid = state.touchId || {};
    const canUseTouchId = Boolean(tid.entitled && (tid.enrolled || tid.user_presence));
    const showTouchIdFirst = canUseTouchId && !state.onboardingUsePassword;
    const isStrictBio = Boolean(tid.enrolled);

    const setupBodyHtml = showTouchIdFirst
      ? `
          <div style="margin:20px 0 14px;">
            <button type="button" class="btn btn-gold btn-full" id="btnCreateWithTouchId" style="min-height:52px;font-size:15.5px;" ${state.busy ? "disabled" : ""}>
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" aria-hidden="true">
                <path d="M12 10a2 2 0 0 0-2 2c0 1.02-.1 2.51-.26 4"/>
                <path d="M14 13.12c0 2.38 0 6.38-1 8.88"/>
                <path d="M17.29 21.02c.12-.6.43-2.3.5-3.02"/>
                <path d="M2 12a10 10 0 0 1 18-6"/>
                <path d="M2 16h.01"/>
                <path d="M21.8 16c.2-2 .131-5.354 0-6"/>
                <path d="M5 19.5C5.5 18 6 15 6 12a6 6 0 0 1 .34-2"/>
                <path d="M8.65 22c.21-.66.45-1.32.57-2"/>
                <path d="M9 6.8a6 6 0 0 1 9 5.2v2"/>
              </svg>
              ${
                state.busy
                  ? "Confirming with macOS…"
                  : isStrictBio
                    ? "Create My Vault with Touch ID"
                    : "Continue with Touch ID & Mac Unlock"
              }
            </button>
          </div>
          ${
            isStrictBio
              ? `<p style="margin:0 0 16px;font-size:12.5px;color:var(--text-muted);line-height:1.55;">
                   Generates a fresh 256-bit key locked strictly to this Mac's Touch ID (<code>.biometryCurrentSet</code>). Print your 1-page Backup Key on the next step or add a password anytime.
                 </p>`
              : `<p style="margin:0 0 12px;font-size:12.5px;color:var(--text-muted);line-height:1.55;">
                   Touch ID isn't enrolled in macOS System Settings yet, so macOS will use Apple Watch or your Mac login now and switch to Touch ID automatically once you add a fingerprint.
                 </p>
                 <div style="text-align:center;margin-bottom:14px;">
                   <button type="button" class="btn btn-sm" id="btnOpenTouchIdSettings">Set Up Touch ID in System Settings…</button>
                 </div>`
          }
          ${errHtml}
          <div style="text-align:center;margin-top:6px;">
            <button type="button" class="text-link-btn" id="btnSwitchToPwCreate">Or create with a separate password instead</button>
          </div>
        `
      : `
          ${
            canUseTouchId
              ? `<div style="margin-bottom:12px;">
                   <button type="button" class="text-link-btn" id="btnSwitchToTouchIdCreate">&larr; Back to 1-click Touch ID setup</button>
                 </div>`
              : ""
          }
          <form id="createForm">
            <div class="field">
              <label for="realPw">Create a password</label>
              <div class="pw-wrap">
                <input id="realPw" class="input" type="password" autocomplete="off" placeholder='Try 3 or 4 words, like "blue garden coffee Tuesday"' required />
                <button type="button" class="pw-toggle" data-toggle-pw="realPw">Show</button>
              </div>
              <div class="strength-meter" id="strengthMeter" aria-live="polite">
                <div class="strength-track"><div class="strength-fill" id="strengthFill" style="width:0%;"></div></div>
                <span id="strengthLabel">Choose something easy for you to remember</span>
              </div>
            </div>
            <div class="field">
              <label for="realPwConfirm">Type it once more</label>
              <div class="pw-wrap">
                <input id="realPwConfirm" class="input" type="password" autocomplete="off" placeholder="Repeat your password" required />
                <button type="button" class="pw-toggle" data-toggle-pw="realPwConfirm">Show</button>
              </div>
            </div>
            ${
              canUseTouchId
                ? `<label style="display:flex;align-items:center;gap:8px;margin:0 0 14px;font-size:13px;color:var(--text-secondary);cursor:pointer;">
                     <input type="checkbox" id="chkEnableTouchIdCreate" checked />
                     <span>Also turn on 1-second Touch ID Quick-Unlock</span>
                   </label>`
                : ""
            }

            <p style="margin:0 0 16px;font-size:12.5px;color:var(--text-muted);line-height:1.5;">
              Because only you hold the key, we'll create a 1-page printable Backup Key on the next step in case you ever forget your password.
            </p>

            ${errHtml}

            <button type="submit" class="btn btn-gold btn-full" ${state.busy ? "disabled" : ""}>
              ${state.busy ? "Securing your vault…" : "Continue"}
            </button>
          </form>
        `;

    return `
      <div class="auth-shell">
        <div style="position:fixed;top:16px;right:20px;">${renderThemeSwitchHtml()}</div>
        <div class="auth-card">
          <div class="wizard-steps" aria-label="Setup step 1 of 3">
            <div class="wizard-step-pill active"></div>
            <div class="wizard-step-pill"></div>
            <div class="wizard-step-pill"></div>
          </div>

          <div class="crest-row">
            <div class="crest-badge" aria-hidden="true">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9">
                <path d="M12 3l7 3v6c0 5-3.2 8.2-7 9-3.8-.8-7-4-7-9V6l7-3z"/>
              </svg>
            </div>
            <div>
              <h1 class="crest-title">Vahren</h1>
              <p class="crest-sub">Your Digital Home</p>
            </div>
          </div>

          <h2 class="auth-heading">Welcome to Vahren.</h2>
          <p class="auth-copy">
            Keep your writing, records, voice notes, and on-device AI wholly on this Mac, keyed to your hand alone and open in a second.
          </p>

          ${setupBodyHtml}

          ${
            state.icloudProbe && (state.icloudProbe.snapshot_found || state.icloudProbe.backup_key_found)
              ? (() => {
                  const p = state.icloudProbe;
                  const isKc = p.backup_key_found && p.backup_key_mode === "icloud_keychain_e2ee";
                  const isSplit = p.backup_key_found && p.backup_key_mode === "split_2_of_2_zero_apple";
                  const fpStr = p.backup_key_fingerprint ? ` · KEY FP ${esc(p.backup_key_fingerprint)}` : "";
                  const sourceSummary = p.snapshot_found
                    ? `Encrypted snapshot (${fmtBytes(p.snapshot_bytes || 0)}${p.frame_count ? ` · ${p.frame_count} sync frames` : ""})`
                    : `Encrypted iPhone / iCloud vault (${p.frame_count ? `${p.frame_count} sync frames` : "ready to sync"})`;
                  if (isKc && p.keychain_key_available) {
                    return `<div style="margin:18px 0 6px;padding:15px 16px;border-radius:12px;border:1px solid rgba(16,185,129,0.48);background:rgba(16,185,129,0.08);">
                         <div style="font-weight:700;font-size:13.5px;margin-bottom:4px;color:var(--text-primary);">Found Your Vault &amp; iCloud Backup Key${fpStr}</div>
                         <p style="margin:0 0 11px;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
                           ${sourceSummary} and your Apple iCloud Keychain E2EE unlock key are ready on this Mac.
                         </p>
                         <div style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;">
                           <button type="button" class="btn btn-gold btn-sm" id="btnRestoreKeychainAuth" ${state.busy ? "disabled" : ""}>
                             ${state.busy ? "Restoring & unlocking…" : "Restore & Unlock with iCloud Keychain"}
                           </button>
                           ${p.snapshot_found ? `<button type="button" class="btn btn-sm" id="btnRestoreFromIcloudAuth" ${state.busy ? "disabled" : ""}>Unlock with Password Instead</button>` : ""}
                         </div>
                       </div>`;
                  }
                  if (isSplit) {
                    return `<div style="margin:18px 0 6px;padding:15px 16px;border-radius:12px;border:1px solid rgba(217,171,84,0.48);background:rgba(217,171,84,0.08);">
                         <div style="font-weight:700;font-size:13.5px;margin-bottom:4px;color:var(--text-primary);">Found Your Vault &amp; 2-of-2 Split Backup Key${fpStr}</div>
                         <p style="margin:0 0 10px;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
                           ${sourceSummary} and Cloud Half detected in iCloud Drive / Vahren. Paste your saved Personal Half (<code>VHRN-K2-...</code>) to restore and unlock on this Mac.
                         </p>
                         <form id="splitRestoreFormAuth" style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-bottom:8px;">
                           <input id="splitCodeInputAuth" class="input" type="text" autocomplete="off" placeholder="VHRN-K2-XXXXXX-XXXXXX-..." style="flex:1;min-width:220px;font-family:var(--font-mono);font-size:12px;" required />
                           <button type="submit" class="btn btn-gold btn-sm" ${state.busy ? "disabled" : ""}>${state.busy ? "Unlocking…" : "Restore & Unlock"}</button>
                         </form>
                         ${p.snapshot_found ? `<button type="button" class="text-link-btn" id="btnRestoreFromIcloudAuth">Or restore and unlock with Password / 24-Word Backup Key</button>` : ""}
                       </div>`;
                  }
                  if (isKc && !p.keychain_key_available) {
                    return `<div style="margin:18px 0 6px;padding:15px 16px;border-radius:12px;border:1px solid rgba(217,171,84,0.45);background:rgba(217,171,84,0.08);">
                         <div style="font-weight:700;font-size:13.5px;margin-bottom:4px;color:var(--text-primary);">Vault &amp; Locked Backup Key Found in iCloud Drive${fpStr}</div>
                         <p style="margin:0 0 10px;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
                           Your iCloud Keychain unlock key has not synced to this Mac yet. Turn on <strong>System Settings &rarr; Apple Account &rarr; iCloud &rarr; Passwords &amp; Keychain</strong>${p.snapshot_found ? ", or restore and unlock with your Backup Password or 24-word Backup Key" : ""}.
                         </p>
                         <div style="display:flex;flex-wrap:wrap;gap:8px;">
                           <button type="button" class="btn btn-sm" id="btnOpenIcloudSettingsAuth">Open iCloud Settings…</button>
                           ${p.snapshot_found ? `<button type="button" class="btn btn-primary btn-sm" id="btnRestoreFromIcloudAuth" ${state.busy ? "disabled" : ""}>Restore &amp; Use Password / 24-Word Key</button>` : ""}
                         </div>
                       </div>`;
                  }
                  return `<div style="margin:18px 0 6px;padding:14px 16px;border-radius:12px;border:1px solid rgba(16,185,129,0.4);background:rgba(16,185,129,0.07);">
                       <div style="font-weight:700;font-size:13.5px;margin-bottom:4px;color:var(--text-primary);">Existing Encrypted Vault Found in iCloud Drive</div>
                       <p style="margin:0 0 10px;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
                         ${
                           p.snapshot_evicted
                             ? "Your encrypted Vahren snapshot is stored in iCloud Drive and ready to download onto this Mac."
                             : `Encrypted snapshot (${fmtBytes(p.snapshot_bytes || 0)}${p.frame_count ? ` · ${p.frame_count} sync frames` : ""}) detected in iCloud Drive / Vahren.`
                         }
                         Restore it locally and unlock with your Backup Password or 24-word Backup Key.
                       </p>
                       <button type="button" class="btn btn-primary btn-sm" id="btnRestoreFromIcloudAuth" ${state.busy ? "disabled" : ""}>
                         ${state.busy ? "Restoring…" : "Restore from iCloud Drive"}
                       </button>
                     </div>`;
                })()
              : ""
          }

          <div class="auth-quiet-links">
            <button type="button" class="text-link-btn" id="btnPrivacyGuideAuth">New here? What "truly secure" means in 60 seconds</button>
            <button type="button" class="text-link-btn" id="btnRestoreFromFolderAuth">Restore from an encrypted sync folder (iCloud / Dropbox / USB)…</button>
            <button type="button" class="text-link-btn" id="btnOpenVault">Already have a Vahren backup file? Open it</button>
          </div>
          <div class="auth-footnote">
            Zero-Trust · Post-Quantum Rust (Apache-2.0) · Local-First on Your Mac
          </div>
        </div>
      </div>
    `;
  }

  const touchIdBtnHtml = state.touchId && state.touchId.enabled
    ? `<button type="button" class="btn btn-gold btn-full" id="btnTouchIdUnlock" style="margin-bottom:14px;">${state.touchId.enrolled ? "Unlock with Touch ID" : "Unlock with Touch ID / Mac"}</button>`
    : "";

  const icloudUnlockHtml =
    state.icloudProbe && state.icloudProbe.backup_key_found
      ? state.icloudProbe.backup_key_mode === "icloud_keychain_e2ee" && state.icloudProbe.keychain_key_available
        ? `<button type="button" class="btn ${touchIdBtnHtml ? "" : "btn-gold "}btn-full" id="btnUnlockIcloudKeychainLocked" style="margin-bottom:14px;" ${state.busy ? "disabled" : ""}>Unlock with iCloud Backup Key</button>`
        : state.icloudProbe.backup_key_mode === "split_2_of_2_zero_apple"
          ? `<details style="margin:0 0 14px;padding:10px 12px;border-radius:10px;border:1px solid var(--border);background:var(--bg-base);">
               <summary style="cursor:pointer;font-size:12.5px;font-weight:600;color:var(--text-primary);">Unlock with 2-of-2 Split Backup Key (VHRN-K2) ▾</summary>
               <form id="splitUnlockFormLocked" style="display:flex;flex-wrap:wrap;gap:8px;margin-top:10px;">
                 <input id="splitCodeInputLocked" class="input" type="text" autocomplete="off" placeholder="VHRN-K2-XXXXXX-..." style="flex:1;min-width:200px;font-family:var(--font-mono);font-size:12px;" required />
                 <button type="submit" class="btn btn-gold btn-sm" ${state.busy ? "disabled" : ""}>Unlock</button>
               </form>
             </details>`
          : ""
      : "";

  return `
    <div class="auth-shell">
      <div style="position:fixed;top:16px;right:20px;">${renderThemeSwitchHtml()}</div>
      <div class="auth-card">
        <div class="crest-row">
          <div class="crest-badge" aria-hidden="true">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9">
              <path d="M12 3l7 3v6c0 5-3.2 8.2-7 9-3.8-.8-7-4-7-9V6l7-3z"/>
            </svg>
          </div>
          <div>
            <h1 class="crest-title">Vahren</h1>
            <p class="crest-sub">Private &amp; Offline</p>
          </div>
        </div>

        <h2 class="auth-heading">${esc(timeGreeting())}</h2>
        <p class="auth-copy">
          Your private journal is locked.
        </p>

        ${touchIdBtnHtml}
        ${icloudUnlockHtml}

        <form id="unlockForm">
          <div class="field">
            <label for="unlockPw">Password</label>
            <div class="pw-wrap">
              <input id="unlockPw" class="input" type="password" autocomplete="current-password" placeholder="Enter your password" autofocus required />
              <button type="button" class="pw-toggle" data-toggle-pw="unlockPw">Show</button>
            </div>
          </div>
          ${errHtml}
          <button type="submit" class="btn btn-primary btn-full" ${state.busy ? "disabled" : ""}>
            ${state.busy ? "Unlocking…" : "Unlock"}
          </button>
        </form>

        <div class="auth-quiet-links">
          <button type="button" class="text-link-btn" id="btnMnemonicRecover">Forgot password? Use Backup Key</button>
          <button type="button" class="text-link-btn" id="btnPrivacyGuideAuth">How your privacy works (60-second guide)</button>
          <details style="margin-top:6px;text-align:center;">
            <summary style="cursor:pointer;font-size:12px;color:var(--text-muted);list-style:none;">More options ▾</summary>
            <div style="display:flex;gap:8px;justify-content:center;margin-top:10px;flex-wrap:wrap;">
              <button type="button" class="btn btn-sm" id="btnOpenVault">Open Another Vault…</button>
              <button type="button" class="btn btn-sm" id="btnNewVault">Create New Vault…</button>
              <button type="button" class="btn btn-sm" id="btnHeirRecoveryLocked">3-of-5 Envelope Recovery…</button>
              <button type="button" class="btn btn-danger btn-sm" id="btnDestroyVaultLocked">Destroy This Vault…</button>
            </div>
          </details>
        </div>
      </div>
    </div>
  `;
}

function renderBackupWordsGridHtml(words) {
  return `
    <div class="backup-words-grid">
      ${words
        .map(
          (w, i) => `
        <div class="backup-word-cell">
          <span>${i + 1}</span>
          <strong>${esc(w)}</strong>
        </div>
      `
        )
        .join("")}
    </div>
  `;
}

function renderOnboardingWizardStep() {
  if (state.onboardingStep === 2) {
    const tid = state.touchId || {};
    const kit = state.onboardingKit;
    const touchIdCard =
      tid.entitled && (tid.enrolled || tid.user_presence)
        ? `<div class="card" style="margin-bottom:14px;">
             <h3 style="margin:0 0 6px;">${tid.enrolled ? "Unlock in 1 second with Touch ID" : "Unlock in 1 second with Touch ID &amp; Mac Unlock"}</h3>
             <p style="margin:0 0 12px;font-size:13.5px;color:var(--text-secondary);">
               ${esc(tid.detail || "Stores a random 32-byte key in macOS Data Protection Keychain (your raw password is never stored).")}
             </p>
             ${
               tid.enabled
                 ? `<span class="nav-tag emerald">✓ ${tid.enrolled ? "Touch ID Active" : "Touch ID &amp; Mac Unlock Active"}</span>`
                 : `<button type="button" class="btn btn-primary" id="btnWizEnableTouchId">Turn On Touch ID</button>`
             }
           </div>`
        : "";

    const backupKeyBlock = kit
      ? `<div class="print-backup-sheet">
           <h3 style="margin:0 0 4px;">Vahren: Your Personal Backup Key</h3>
           <p style="margin:0 0 10px;font-size:12.5px;color:var(--text-secondary);">
             Keep this printed page in a safe place. These 24 words unlock your journal if you ever forget your password.
           </p>
           ${renderBackupWordsGridHtml(kit.words)}
           <div class="no-print" style="display:flex;flex-wrap:wrap;gap:10px;margin-top:12px;">
             <button type="button" class="btn btn-gold" id="btnWizPrintKit">Print Backup Key</button>
             <button type="button" class="btn" id="btnWizSaveKitFile">Save Printable Copy…</button>
           </div>
         </div>`
      : `<div style="display:flex;flex-wrap:wrap;gap:10px;">
           <button type="button" class="btn btn-gold" id="btnWizGenKit">Create My 1-Page Backup Key</button>
         </div>`;

    return `
      <div class="auth-shell">
        <div class="auth-card" style="max-width:600px;">
          <div class="wizard-steps" aria-label="Setup step 2 of 3">
            <div class="wizard-step-pill done"></div>
            <div class="wizard-step-pill active"></div>
            <div class="wizard-step-pill"></div>
          </div>

          <h2 class="auth-heading">Never get locked out.</h2>
          <p class="auth-copy">
            ${
              tid.enabled
                ? "Touch ID is active. Print this 1-page Backup Key so you can always recover your vault even if this Mac is lost or wiped."
                : "Two quick steps so your vault stays effortless every day and safe even if you forget your password."
            }
          </p>

          ${touchIdCard}

          <div class="card" style="margin-bottom:16px;border-color:rgba(180,120,24,0.35);">
            <h3 style="margin:0 0 6px;">Save Your 1-Page Backup Key</h3>
            <p style="margin:0 0 12px;font-size:13.5px;color:var(--text-secondary);">
              Since Vahren never stores your password on any server, printing this 1-page key lets you reset a forgotten password anytime.
            </p>
            ${backupKeyBlock}
          </div>

          <div style="display:flex;justify-content:space-between;align-items:center;gap:12px;">
            <button type="button" class="text-link-btn" id="btnWizSkipTo3">I'll do this later</button>
            <button type="button" class="btn btn-primary" id="btnWizNext3">Continue →</button>
          </div>
        </div>
      </div>
    `;
  }

  // Step 3: Warm First-Entry Invitation
  return `
    <div class="auth-shell">
      <div class="auth-card" style="max-width:620px;">
        <div class="wizard-steps" aria-label="Setup step 3 of 3">
          <div class="wizard-step-pill done"></div>
          <div class="wizard-step-pill done"></div>
          <div class="wizard-step-pill active"></div>
        </div>

        <h2 class="auth-heading">Step inside.</h2>
        <p class="auth-copy">
          Pick a starting point, or open straight to a blank page. Everything you keep here stays wholly on your Mac.
        </p>

        <div class="starter-grid">
          ${JOURNAL_STARTERS.map(
            (st) => `
            <button type="button" class="starter-card" data-wiz-starter="${st.id}">
              <strong>${esc(st.title)}</strong>
              <span>${esc(st.sub)}</span>
            </button>
          `
          ).join("")}
        </div>

        <div style="display:flex;flex-wrap:wrap;gap:10px;">
          <button type="button" class="btn btn-gold" id="btnWizStartChat" style="flex:1;">
            Open Private Chat
          </button>
          <button type="button" class="btn" id="btnWizBlankPage" style="flex:1;">
            Start a Blank Note
          </button>
        </div>
      </div>
    </div>
  `;
}

function bindOnboardingWizardEvents() {
  document.getElementById("btnWizEnableTouchId")?.addEventListener("click", async () => {
    if (!state.onboardingPassphrase) return;
    try {
      state.touchId = await invoke("touchid_enable", { passphrase: state.onboardingPassphrase });
      state.onboardingPassphrase = null; // Scrub transient password immediately after enrollment
      showToast("Touch ID turned on.", "success");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("btnWizGenKit")?.addEventListener("click", async () => {
    try {
      state.onboardingKit = await invoke("generate_recovery_kit_inline");
      state.status = await invoke("vault_status");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("btnWizPrintKit")?.addEventListener("click", () => {
    window.print();
  });

  document.getElementById("btnWizSaveKitFile")?.addEventListener("click", async () => {
    try {
      const kit = await invoke("generate_recovery_kit_dialog");
      if (kit) {
        state.onboardingKit = kit;
        state.status = await invoke("vault_status");
        showToast("Backup Key saved. Print it and store it in a safe place.", "success");
        render();
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  const advanceToStep3 = () => {
    state.onboardingPassphrase = null; // Scrub transient password immediately!
    state.onboardingKit = null;
    state.onboardingStep = 3;
    render();
  };
  document.getElementById("btnWizSkipTo3")?.addEventListener("click", advanceToStep3);
  document.getElementById("btnWizNext3")?.addEventListener("click", advanceToStep3);

  document.querySelectorAll("[data-wiz-starter]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.getAttribute("data-wiz-starter");
      const starter = JOURNAL_STARTERS.find((s) => s.id === id);
      state.onboardingStep = null;
      state.activeTab = "inner-hearth";
      await loadActiveChamber();
      if (starter) {
        startNewDraft();
        state.draftTitle = starter.entryTitle;
        state.draftBody = starter.body;
        state.draftTags = starter.tags;
        state.dirty = true;
      }
      render();
      document.getElementById("entryBody")?.focus();
    });
  });

  document.getElementById("btnWizStartFamily")?.addEventListener("click", async () => {
    state.onboardingStep = null;
    state.activeTab = "family-estate";
    state.familySubTab = "notes";
    await loadActiveChamber();
    render();
  });

  document.getElementById("btnWizStartChat")?.addEventListener("click", async () => {
    state.onboardingStep = null;
    state.activeTab = "chat";
    await loadChatThreads({ keepActive: false, autoSelectFirst: false });
    render();
    document.getElementById("chatPromptInput")?.focus();
  });

  document.getElementById("btnWizBlankPage")?.addEventListener("click", async () => {
    state.onboardingStep = null;
    state.activeTab = "inner-hearth";
    await loadActiveChamber();
    startNewDraft();
    render();
    document.getElementById("entryTitle")?.focus();
  });
}

function renderRealWorkspace() {
  const s = state.status;
  const isProof = state.uiMode === "proof";
  let auraClass = "local";
  const isRemotePresence = s.presence_kind === "remote";
  let auraLabel = isProof ? "Offline · XChaCha20-Poly1305" : "Private & Offline";
  if (s.paired_token_dir && s.token_dir_connected) {
    auraClass = "pbee";
    auraLabel = isProof
      ? "Home Box Connected · Tier-0 PBEE"
      : isRemotePresence
        ? "Home Box Connected"
        : "USB Key Connected";
  } else if (s.paired_token_dir && !s.token_dir_connected) {
    auraClass = "detached";
    auraLabel = isProof
      ? "Presence Offline · Tier-0 Sealed"
      : isRemotePresence
        ? "Home Box Offline"
        : "USB Key Unplugged";
  }
  if (s.icloud_folder_path) {
    const syncTag = state.icloudSyncBusy
      ? "Syncing…"
      : s.icloud_folder_path === "icloud://Vahren"
        ? "iCloud E2EE"
        : "Folder E2EE";
    auraLabel = `${auraLabel} · ${syncTag}`;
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

  const proofIndicator = isProof
    ? `<button type="button" class="btn btn-sm" id="btnExitProof" style="border-color:var(--gold);color:var(--badge-gold-text);">Proof Mode On · Exit</button>`
    : "";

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
            <p>Private Sanctuary</p>
          </div>
        </div>

        <button type="button" class="btn btn-sm" id="btnOpenCmdPalette" style="justify-content:space-between;margin-bottom:8px;">
          <span>Search chats &amp; notes…</span>
          <span class="nav-tag">⌘K</span>
        </button>

        <div class="nav-group-label">Spaces</div>
        ${navHtml}

        <div class="sidebar-footer">
          <button type="button" class="btn btn-sm" id="btnLockSidebar">Lock Vault</button>
        </div>
      </aside>

      <div class="main-col">
        <header class="aura-bar">
          <div class="aura-pill ${auraClass}" id="auraPill">
            <span class="aura-dot"></span>
            <span>${esc(auraLabel)}</span>
          </div>
          <div class="bar-right">
            ${
              state.downloadingModelId
                ? `<span class="nav-tag gold" id="auraDownloadPill" style="font-family:var(--font-mono);font-size:11.5px;">Downloading: ${esc(fmtDownloadProgress(state.downloadProgress))}</span>`
                : ""
            }
            ${proofIndicator}
            ${renderThemeSwitchHtml()}
          </div>
        </header>

        ${
          s.mode === "real" &&
          !s.has_passphrase &&
          !s.has_recovery_kit &&
          state.records.length > 0 &&
          !state.dismissedBackupBanner &&
          state.activeTab !== "settings"
            ? `<div style="display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:10px;padding:10px 18px;border-bottom:1px solid var(--border);background:rgba(217,171,84,0.09);font-size:13px;">
                 <span><strong>Save a safety net:</strong> print your 24-word Backup Key or add a Backup Password in case this Mac is lost or wiped.</span>
                 <div style="display:flex;gap:8px;align-items:center;">
                   <button type="button" class="btn btn-gold btn-sm" id="btnBannerBackupKey">Print Backup Key</button>
                   <button type="button" class="btn btn-sm" id="btnBannerAddPw">Add Password</button>
                   <button type="button" class="text-link-btn" id="btnBannerDismiss">Later</button>
                 </div>
               </div>`
            : ""
        }

        ${renderRealMainPanel()}
      </div>
    </div>
  `;
}

function renderDecoyWorkspace() {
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
            ${renderThemeSwitchHtml()}
          </div>
        </header>
        ${renderJournalSplit()}
      </div>
    </div>
  `;
}

function renderRealMainPanel() {
  if (state.activeTab === "chat") return renderChatWorkspace();
  if (state.activeTab === "inner-hearth") return renderJournalSplit();
  if (state.activeTab === "family-estate") {
    return `
      <div class="family-subbar">
        <div class="family-subtabs" role="tablist">
          <button type="button" class="family-subtab ${state.familySubTab === "notes" ? "active" : ""}" data-family-sub="notes">Notes &amp; Documents</button>
          <button type="button" class="family-subtab ${state.familySubTab === "envelopes" ? "active" : ""}" data-family-sub="envelopes">Family Envelopes (Handoff)</button>
        </div>
        <span style="font-size:12.5px;color:var(--text-muted);">Only this folder is shared with loved ones</span>
      </div>
      ${state.familySubTab === "envelopes" ? renderFamilyEnvelopesPanel() : renderJournalSplit()}
    `;
  }
  return renderSettingsPanel();
}

function buildEntryListInnerHtml() {
  const pool = state.listSubView === "trash" ? state.trashedRecords : state.records;
  const q = state.searchQuery.trim().toLowerCase();
  const filtered = q
    ? pool.filter(
        (r) =>
          r.title.toLowerCase().includes(q) ||
          r.body.toLowerCase().includes(q) ||
          (r.tags || []).some((t) => t.includes(q.replace(/^#+/, "")))
      )
    : pool;

  const isProof = state.uiMode === "proof";
  const isRemotePresence = Boolean(state.status && state.status.presence_kind === "remote");
  const highIsolation = Boolean(
    state.status && state.status.mode === "real" && state.status.high_isolation_mode
  );
  const cardsHtml = filtered
    .map((r) => {
      const active = r.id === state.selectedId ? "active" : "";
      const pbeeBadge = r.pbee_sealed
        ? `<span class="nav-tag gold">${isProof ? "Tier-0 PBEE" : isRemotePresence ? "Two-Half Split" : "USB Key"}</span>`
        : "";
      const tagsHtml = (r.tags || [])
        .slice(0, 2)
        .map((t) => `<span class="tag-chip">#${esc(t)}</span>`)
        .join(" ");
      const previewText =
        highIsolation && !r.body ? "Click to open (1 note at a time)" : r.body || "Empty note";
      return `
        <button type="button" class="entry-card ${active}" data-entry-id="${esc(r.id)}">
          <div class="entry-card-title">${esc(r.title)}</div>
          <div class="entry-card-preview">${esc(previewText)}</div>
          <div class="entry-card-meta">
            <span>${esc(fmtDate(r.created_at))}</span>
            ${pbeeBadge}
            ${tagsHtml}
          </div>
        </button>
      `;
    })
    .join("");

  const canOpenPbeeOnDemand = Boolean(
    highIsolation && state.status && state.status.token_dir_connected
  );
  const detachedHtml =
    state.listSubView === "active"
      ? state.detachedPbee
          .map((stub) =>
            canOpenPbeeOnDemand
              ? `
          <button type="button" class="detached-card" data-open-pbee-id="${esc(stub.id)}" style="width:100%;text-align:left;cursor:pointer;">
            <strong>${isRemotePresence ? "Protected Note · Click to Approve on iPhone" : "Protected Note · Click to Open"}</strong>
            <div style="font-size:12px;color:var(--text-secondary);margin-bottom:4px;">
              ${state.openingRecordId === stub.id ? "Tap Approve on your iPhone…" : "Stays locked until you click this note."}
            </div>
            <code class="proof-only">S_node: ${esc(stub.node_share_preview_hex)}…</code>
          </button>
        `
              : `
          <div class="detached-card">
            <strong>${isProof ? "Tier-0 Sealed · Second Half Offline" : isRemotePresence ? "Requires Home Box / Companion" : "Locked on USB Key"}</strong>
            <div style="font-size:12px;color:var(--text-secondary);margin-bottom:6px;">
              ${isRemotePresence ? "Reconnect your Home Box or private tunnel to view this entry." : "Plug in your paired USB drive to view this entry."}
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
          : "Your first note is waiting on the right."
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
  const isRemotePresence = Boolean(state.status && state.status.presence_kind === "remote");
  const highIsolation = Boolean(!isDecoy && state.status && state.status.high_isolation_mode);
  const isHearth = state.activeTab === "inner-hearth";
  const isFamily = state.activeTab === "family-estate";
  const inTrash = state.listSubView === "trash";

  const heading = isHearth
    ? isProof ? "Inner Hearth" : "My Vault"
    : isFamily
      ? isProof ? "Shared Recovery" : "Shared Folder"
      : DECOY_TABS.find((t) => t.id === state.activeTab)?.label || "Notes";

  const eyebrow = isHearth
    ? `<div class="eyebrow">${isProof ? "INNER HEARTH · INCINERATE ROOT (NEVER SPLIT)" : "FOR YOUR EYES ONLY"}</div>`
    : isFamily
      ? `<div class="eyebrow emerald">${isProof ? "FAMILY & LIFE · BEQUEATH ROOT (3-OF-5 SHAMIR)" : "SHARED WITH FAMILY WHEN NEEDED"}</div>`
      : "";

  const pool = inTrash ? state.trashedRecords : state.records;
  const activeRecord = pool.find((r) => r.id === state.selectedId) || null;
  const words = state.draftBody.trim() ? state.draftBody.trim().split(/\s+/).length : 0;
  const mins = Math.max(1, Math.round(words / 200));

  const journalStartersHtml =
    !isDecoy && isHearth && !inTrash && state.records.length === 0 && !state.selectedId && !state.draftBody.trim()
      ? `
        <div style="margin-bottom:14px;">
          <div style="font-size:13px;color:var(--text-secondary);margin-bottom:8px;">
            Start typing below, or pick a template:
          </div>
          <div class="starter-grid">
            ${JOURNAL_STARTERS.map(
              (st) => `
              <button type="button" class="starter-card" data-journal-starter="${st.id}">
                <strong>${esc(st.title)}</strong>
                <span>${esc(st.sub)}</span>
              </button>
            `
            ).join("")}
          </div>
        </div>
      `
      : "";

  const familyStarterHtml =
    !isDecoy && isFamily && !inTrash && state.records.length === 0 && !state.selectedId
      ? `
        <div style="margin-bottom:14px;">
          <div style="font-size:13px;color:var(--text-secondary);margin-bottom:8px;">
            Start your Family Folder with one helpful card (you can add more anytime):
          </div>
          <div class="template-grid">
            <button type="button" class="template-btn" data-template="financial-map">
              <strong>Household Finances</strong>
              <span>Banks, mortgage, bills &amp; advisor</span>
            </button>
            <button type="button" class="template-btn" data-template="will-legal">
              <strong>Will, Deeds &amp; Directives</strong>
              <span>Attach signed PDF scans cleanly</span>
            </button>
            <button type="button" class="template-btn" data-template="emergency-contacts">
              <strong>Insurance &amp; Key Contacts</strong>
              <span>Policies &amp; who to call first</span>
            </button>
            <button type="button" class="template-btn" data-template="farewell-letter">
              <strong>Letter to My Family</strong>
              <span>Personal words for the people you love</span>
            </button>
          </div>
        </div>
      `
      : "";

  const pbeeCheckboxHtml =
    !isDecoy && !inTrash && isHearth && state.status.token_dir_connected
      ? `<label class="pbee-toggle">
          <input type="checkbox" id="chkPbee" ${state.draftUsePbee ? "checked" : ""} />
          <span>${isProof ? "Seal with Tier-0 PBEE XOR Split" : isRemotePresence ? "Two-Half Split (Home Box)" : "Require USB Key"}</span>
        </label>`
      : "";

  const aiControlsHtml =
    !isDecoy && !inTrash && isHearth && (state.selectedId || state.draftBody.trim())
      ? state.isStreamingAi
        ? `<button type="button" class="btn btn-danger" id="btnCancelAi">Stop</button>`
        : `<select id="lensSelect" class="lens-select" aria-label="Reflection style">
             <option value="quiet_mirror" ${state.aiLens === "quiet_mirror" ? "selected" : ""}>Clear Mirror</option>
             <option value="clarify_decision" ${state.aiLens === "clarify_decision" ? "selected" : ""}>Untangle a Decision</option>
             <option value="socratic" ${state.aiLens === "socratic" ? "selected" : ""}>Ask a Deeper Question</option>
           </select>
           <button type="button" class="btn" id="btnReflect" ${state.busy ? "disabled" : ""}>
             Reflect
           </button>`
      : "";

  // Voice Memo is ALWAYS available while writing (auto-titles blank notes instead of erroring!)
  const voiceBtnHtml = !inTrash
    ? state.recordingVoice
      ? `<button type="button" class="btn btn-danger" id="btnStopVoice">
           <span class="voice-bar" aria-hidden="true"><span></span><span></span><span></span><span></span><span></span></span>
           Stop &amp; Save Voice Note
         </button>`
      : `<button type="button" class="btn" id="btnStartVoice">Voice Note</button>`
    : "";

  const trashOrActionHtml = inTrash
    ? state.selectedId
      ? `<div class="toolbar-left">
           <button type="button" class="btn btn-primary" id="btnRestoreEntry">Restore Note</button>
           <button type="button" class="btn btn-danger" id="btnShredEntry">Delete Forever…</button>
         </div>`
      : ""
    : `<div class="toolbar-left">
         <button type="button" class="btn btn-primary" id="btnSaveEntry" ${state.busy ? "disabled" : ""}>
           ${state.selectedId ? "Save" : "Save Privately"}
         </button>
         ${aiControlsHtml}
         ${voiceBtnHtml}
         ${pbeeCheckboxHtml}
       </div>
       <div class="toolbar-right" style="display:flex;gap:8px;align-items:center;">
         ${state.selectedId && !isDecoy && isHearth ? `<button type="button" class="btn btn-sm" id="btnNoteOpticalQr">Send (QR)</button>` : ""}
         ${state.selectedId && !isDecoy ? `<button type="button" class="btn btn-sm" id="btnShareCounsel">Share with Counsel…</button>` : ""}
         ${state.selectedId ? `<button type="button" class="btn btn-danger btn-sm" id="btnTrashEntry">Move to Trash</button>` : ""}
       </div>`;

  const attachmentsHtml =
    !inTrash && state.selectedId
      ? `<div class="attachments-box">
          <div class="attachments-head">
            <h3>Attached Files &amp; Voice Notes (${state.attachments.length})</h3>
            <button type="button" class="btn btn-sm" id="btnAttachFile">+ Attach PDF or Photo…</button>
          </div>
          ${
            state.attachments.length > 0
              ? `<div class="att-list">
                  ${state.attachments
                    .map((a) => {
                      const isAudio = a.mime_type && a.mime_type.startsWith("audio/");
                      const playingThis = state.activeAudioId === a.id && state.activeAudioUrl;
                      return `
                    <div class="att-row">
                      <div class="att-meta">
                        <div class="att-name">${esc(a.filename)}</div>
                        <div class="att-sub">${esc(fmtBytes(a.size_bytes))}</div>
                        ${
                          playingThis
                            ? `<audio controls autoplay src="${esc(state.activeAudioUrl)}" style="margin-top:8px;height:34px;max-width:320px;"></audio>`
                            : ""
                        }
                      </div>
                      <div class="att-actions">
                        ${
                          isAudio
                            ? `<button type="button" class="btn btn-sm" data-play-att="${esc(a.id)}">${playingThis ? "Playing" : "Listen"}</button>`
                            : ""
                        }
                        <button type="button" class="btn btn-sm" data-download-att="${esc(a.id)}" data-att-name="${esc(a.filename)}">Save Copy…</button>
                        <button type="button" class="btn btn-danger btn-sm" data-delete-att="${esc(a.id)}">Remove</button>
                      </div>
                    </div>
                  `;
                    })
                    .join("")}
                </div>`
              : `<div style="font-size:12.5px;color:var(--text-muted);">${
                  isFamily
                    ? "Attach wills, deeds, insurance PDFs, or household photos. They stay locked until opened with 3 recovery envelopes."
                    : "Files and voice notes attached here stay privately locked on this computer."
                }</div>`
          }
        </div>`
      : "";

  const streamingCardHtml = state.isStreamingAi
    ? `<div class="reflection-list">
        <div class="reflection-card">
          <div class="reflection-top">
            <div class="reflection-meta">Reflecting privately on your device…</div>
          </div>
          <div class="reflection-body" id="streamingBody">${esc(state.streamingText || "Analyzing locally…")}</div>
        </div>
      </div>`
    : "";

  const transientHtml = state.transientGuide
    ? `<div class="reflection-list">
        <div class="reflection-card">
          <div class="reflection-top">
            <div class="reflection-meta">A Moment to Reflect</div>
            <div style="display:flex;gap:8px;">
              <button type="button" class="btn btn-sm btn-primary" id="btnFollowUpGuide" style="min-height:34px;">Write a Follow-Up</button>
              <button type="button" class="btn btn-sm" id="btnDismissGuide" style="min-height:34px;">Dismiss</button>
            </div>
          </div>
          <div class="reflection-body">${esc(state.transientGuide.response)}</div>
          <div style="margin-top:10px;font-size:12px;color:var(--text-muted);">
            100% private &amp; offline · Built-in Guided Prompts
          </div>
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
                <div class="reflection-meta">${esc(rf.prompt_summary)} · ${esc(fmtDate(rf.created_at))}</div>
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

  const weeklyBtnHtml =
    !isDecoy && isHearth && state.records.length > 0
      ? `<button type="button" class="btn btn-sm" id="btnWeeklyThread" style="width:100%;">Weekly Reflection</button>`
      : "";

  const bodySurfaceHtml =
    state.editorMode === "preview"
      ? `<div class="md-preview">${renderSafeMarkdown(state.draftBody)}</div>`
      : `<textarea id="entryBody" class="editor-body" placeholder="Write freely… Everything saves privately on your computer." ${inTrash ? "readonly" : ""}>${esc(state.draftBody)}</textarea>`;

  return `
    <div class="journal-split">
      <div class="entry-list-col">
        <div class="list-header">
          <div class="list-header-top">
            <h2>${esc(heading)}</h2>
            <div style="display:flex;gap:6px;align-items:center;">
              ${!isDecoy && isHearth ? `<button type="button" class="btn btn-sm" id="btnScanOpticalSidebar" title="Scan QR from another device">Scan</button>` : ""}
              <button type="button" class="btn btn-sm btn-primary" id="btnNewEntry">+ New</button>
            </div>
          </div>
          ${weeklyBtnHtml}
          <div class="sub-tabs" role="tablist">
            <button type="button" class="sub-tab ${!inTrash ? "active" : ""}" data-subview="active">Notes (${state.records.length})</button>
            <button type="button" class="sub-tab ${inTrash ? "active" : ""}" data-subview="trash">Trash (${state.trashedRecords.length})</button>
          </div>
          <input id="searchInput" class="input" type="search" placeholder="Search notes or #tags…" value="${esc(state.searchQuery)}" />
        </div>
        <div class="list-scroll" id="entryListScroll">
          ${buildEntryListInnerHtml()}
        </div>
      </div>

      <main class="editor-col">
        <div class="editor-header-row">
          ${eyebrow || "<span></span>"}
          <div style="display:flex;align-items:center;gap:10px;">
            <span class="save-status ${state.dirty ? "dirty" : state.saveStatusText ? "saved" : ""}" id="saveStatus">${esc(state.saveStatusText)}</span>
            <div class="mode-switch" role="group" aria-label="Editor view">
              <button type="button" class="mode-btn" data-edmode="write" aria-pressed="${state.editorMode === "write"}" style="min-height:34px;padding:0 10px;">Write</button>
              <button type="button" class="mode-btn" data-edmode="preview" aria-pressed="${state.editorMode === "preview"}" style="min-height:34px;padding:0 10px;">Preview</button>
            </div>
          </div>
        </div>

        ${
          state.openingRecordId
            ? `<div class="mono-box" style="margin-bottom:12px;border-color:rgba(212,175,55,0.5);">
                 <strong>Waiting for your tap…</strong> Tap <strong>Approve 1 Note</strong> on your iPhone to open this note.
               </div>`
            : highIsolation && !state.selectedId && !state.draftBody.trim() && (state.records.length > 0 || state.detachedPbee.length > 0)
              ? `<div class="mono-box" style="margin-bottom:12px;">
                   <strong>Paired Phone protection is on:</strong> Click any note on the left to open it one at a time.
                 </div>`
              : ""
        }
        ${journalStartersHtml}
        ${familyStarterHtml}

        <input id="entryTitle" class="editor-title" type="text" placeholder="Give this note a title…" value="${esc(state.draftTitle)}" ${inTrash ? "readonly" : ""} />

        <div class="meta-row">
          <input id="entryDate" class="meta-input" type="date" value="${esc(state.draftDateStr)}" aria-label="Entry date" ${inTrash ? "disabled" : ""} />
          <input id="entryTags" class="meta-input" type="text" style="flex:1;min-width:160px;" placeholder="Add tags (optional, e.g. #family #ideas)" value="${esc(state.draftTags)}" ${inTrash ? "readonly" : ""} />
          <span class="word-count" id="wordCount">${words ? `${words} words · ~${mins} min` : "0 words"}</span>
        </div>

        ${bodySurfaceHtml}

        <div class="editor-toolbar">
          ${trashOrActionHtml}
        </div>

        ${attachmentsHtml}
        ${streamingCardHtml}
        ${transientHtml}
        ${reflectionsHtml}
        ${
          !isDecoy && isHearth && !inTrash
            ? `<details class="adv-details" id="memoryDetails" style="margin-top:16px;" ${state.memoryDrawerOpen ? "open" : ""}>
                 <summary>Private Life Memory &amp; Related Past Notes (In-RAM Only · Zero Cloud)</summary>
                 <div style="padding-top:10px;">
                   <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;margin-bottom:10px;">
                     <span style="font-size:12.5px;color:var(--text-muted);">
                       ${
                         state.memoryOverview
                           ? `${state.memoryOverview.total_entries} notes · ${state.memoryOverview.total_words} words · ${state.memoryOverview.distinct_active_days} active day(s)`
                           : "Compute related themes across your journal strictly in volatile RAM."
                       }
                     </span>
                     <button type="button" class="btn btn-sm" id="btnRefreshMemory">Find Related Moments</button>
                   </div>
                   ${
                     state.memoryOverview && state.memoryOverview.top_themes && state.memoryOverview.top_themes.length > 0
                       ? `<div style="display:flex;flex-wrap:wrap;gap:6px;margin-bottom:10px;">
                            ${state.memoryOverview.top_themes
                              .map((t) => `<span class="nav-tag">${esc(t.theme)} (${t.entry_count})</span>`)
                              .join("")}
                          </div>`
                       : ""
                   }
                   ${
                     state.relatedMemories && state.relatedMemories.length > 0
                       ? `<div style="display:flex;flex-direction:column;gap:8px;">
                            ${state.relatedMemories
                              .map(
                                (m) => `
                              <div class="card" style="padding:10px 12px;margin:0;cursor:pointer;" data-open-memory="${esc(m.record_id)}">
                                <div style="display:flex;justify-content:space-between;gap:8px;">
                                  <strong>${esc(m.title)}</strong>
                                  <span style="font-size:11.5px;color:var(--text-muted);">${esc(m.created_utc.slice(0, 10))}</span>
                                </div>
                                <div style="font-size:12.5px;color:var(--text-secondary);margin-top:4px;">${esc(m.snippet)}</div>
                                <div style="font-size:11.5px;color:var(--text-muted);margin-top:4px;">Shared themes: ${esc(m.shared_terms.join(", "))}</div>
                              </div>`
                              )
                              .join("")}
                          </div>`
                       : `<p style="margin:0;font-size:12.5px;color:var(--text-muted);">Click <strong>Find Related Moments</strong> to surface connected past reflections without writing any plaintext index to disk.</p>`
                   }
                 </div>
               </details>`
            : ""
        }
        <div id="proofBoxHost">${renderProofBoxInnerHtml()}</div>
      </main>
    </div>
  `;
}

function renderFamilyEnvelopesPanel() {
  const guardianInputs = state.guardianNames
    .map(
      (name, idx) => `
      <div class="field" style="margin-bottom:0;">
        <label for="guardian${idx}">Envelope #${idx + 1} Person or Safe Place</label>
        <input id="guardian${idx}" class="input" data-guardian-idx="${idx}" type="text" value="${esc(name)}" />
      </div>
    `
    )
    .join("");

  const shardsHtml =
    state.exportedShards.length > 0
      ? `<div class="shard-list">
          ${state.exportedShards
            .map(
              (sh) => `
            <div class="shard-row" style="flex-direction:column;align-items:flex-start;gap:6px;">
              <strong>${esc(sh.label)}</strong>
              <div style="font-size:12px;color:var(--text-secondary);">Printable Paper Code: <code>${esc(sh.paper_code)}</code></div>
              <div style="font-size:11.5px;color:var(--text-muted);">Printable Sheet: <code>${esc(sh.instructions_path)}</code></div>
            </div>
          `
            )
            .join("")}
        </div>
        <div class="alpha-banner" style="margin-top:14px;margin-bottom:0;">
          <strong>Quick Safety Checklist:</strong> Print or deliver each envelope to its person/safe place, delete the temporary folder from your computer, and keep a copy of your encrypted backup (from <em>Settings &rarr; Back Up Everything</em>) somewhere safe too.
        </div>`
      : "";

  return `
    <main class="panel-scroll">
      <div class="eyebrow emerald">3-OF-5 SHARED RECOVERY ENVELOPES</div>
      <h2 class="panel-title">How 3-of-5 Envelope Recovery Works</h2>
      <p class="panel-sub">
        Split access to your <strong>Shared Folder</strong> across 5 trusted people or safe places (Shamir 3-of-5 secret sharing). <strong>1 or 2 envelopes reveal 0 bits.</strong> Any 3 combined open the Shared Folder without your password, while your private <strong>My Vault</strong> stays cryptographically separate forever.
      </p>

      <div class="card" style="background:var(--bg-elevated);">
        <h3 style="margin-bottom:10px;">3 Simple Steps</h3>
        <ol style="margin:0;padding-left:20px;color:var(--text-secondary);font-size:13.5px;line-height:1.65;">
          <li><strong>Add shared records first:</strong> Put only what loved ones or executors should receive (wills, deeds, account map, instructions) inside the <strong>Notes &amp; Documents</strong> tab above.</li>
          <li><strong>Create &amp; hand out 5 envelopes below:</strong> Print each 1-page envelope sheet (includes a typed <code>VHRN-…</code> Paper Code plus optional digital <code>.vahren-shard</code> file) and give 1 to each person or safe.</li>
          <li><strong>Recover anytime with any 3 of 5:</strong> On any Mac with Vahren, open <strong>3-of-5 Envelope Recovery</strong> (on the Lock screen under <em>More options</em>, or click <em>Test Recovery</em> below), enter any 3 Paper Codes or drop 3 files, and export the Shared Folder.</li>
        </ol>
      </div>

      <div class="card">
        <h3>Step 1 · Choose who holds your 5 envelopes</h3>
        <p>
          Each envelope includes a <strong>1-page printable sheet with a Paper Envelope Code</strong> (works in a fireproof safe with zero USB drives) plus an optional digital key file.
        </p>
        <div class="guardian-grid">${guardianInputs}</div>
        <button type="button" class="btn btn-gold" id="btnGenerateShards">Create 5 Printable Envelopes…</button>
        ${shardsHtml}
      </div>

      <div class="card">
        <h3>Step 2 · Rehearse Recovery (30-Second Check)</h3>
        <p>
          Test any 3 of the 5 envelopes right now (pick files or paste Paper Codes) to see exactly what unlocks and confirm your primary vault stays locked.
        </p>
        <button type="button" class="btn btn-primary" id="btnVerifyRecovery">Test 3-of-5 Recovery Now…</button>
      </div>
    </main>
  `;
}

function renderChatWorkspace() {
  const highIsolation = Boolean(
    state.status && state.status.mode === "real" && state.status.high_isolation_mode
  );
  const ai = state.aiStatus;
  const lm = state.localModels;
  const active = state.activeChatThread;
  const q = state.chatSearchQuery.trim().toLowerCase();
  const visibleThreads = q
    ? state.chatThreads.filter(
        (t) =>
          (t.title || "").toLowerCase().includes(q) ||
          (t.preview || "").toLowerCase().includes(q)
      )
    : state.chatThreads;

  const recModelId = (lm && lm.recommended_model_id) || "qwen3-4b-q4";
  const recModel =
    (lm && lm.models && lm.models.find((m) => m.id === recModelId)) ||
    (lm && lm.models && lm.models.find((m) => m.kind === "chat_llm")) ||
    null;
  const starterModel =
    (lm && lm.models && lm.models.find((m) => m.id === "qwen3-1.7b-q4")) || null;
  const installedChatModels = (lm && lm.models ? lm.models : []).filter(
    (m) => m.kind === "chat_llm" && m.installed
  );
  const pausedChatModel =
    (lm && lm.models ? lm.models : []).find(
      (m) => m.kind === "chat_llm" && !m.installed && (m.partial_bytes || 0) > 0
    ) || null;
  const afAvailable = Boolean(lm && lm.apple_foundation_available);
  const isDownloading = Boolean(state.downloadingModelId);
  const dlProg = isDownloading && state.downloadProgress ? state.downloadProgress : null;
  const localReady = Boolean(ai && ai.available);
  const homeBoxUrl = (state.syncConfig && state.syncConfig.relay_url) || state.syncRelayDraft || "";
  const homeBoxReady = Boolean(state.homeBoxAiStatus && state.homeBoxAiStatus.available);

  let readinessHtml = "";
  if (isDownloading) {
    const dlSpec = lm && lm.models ? lm.models.find((m) => m.id === state.downloadingModelId) : null;
    readinessHtml = `
      <div class="chat-readiness-strip">
        <div style="flex:1;min-width:240px;">
          <strong>Downloading ${esc(dlSpec ? dlSpec.display_name : "verified local model")} (8-way parallel Range)…</strong>
          <div style="font-size:12px;color:var(--text-secondary);margin-top:2px;">
            Keep chatting or writing notes while it finishes. Completed chunks are saved on disk if you pause.
          </div>
          <div style="display:flex;align-items:center;gap:10px;margin-top:8px;">
            <div class="strength-track" style="flex:1;"><div class="strength-fill" id="dlProgressFill" style="width:${dlProg ? dlProg.pct : 2}%;background:var(--gold);"></div></div>
            <span id="dlProgressLabel" style="font-family:var(--font-mono);font-size:12px;">${esc(fmtDownloadProgress(dlProg))}</span>
          </div>
        </div>
        <button type="button" class="btn btn-sm" id="btnCancelModelDlChat">Pause</button>
      </div>
    `;
  } else if (state.chatTier === "apple_foundation" && afAvailable) {
    if (installedChatModels.length === 0 && !state.dismissedUpgradeStrip) {
      const recName = recModel ? recModel.display_name : "Qwen 3 4B Fast (2.5 GB)";
      const resumePct = pausedChatModel
        ? Math.min(99, Math.round((pausedChatModel.partial_bytes * 100) / Math.max(1, pausedChatModel.approx_bytes)))
        : 0;
      readinessHtml = `
        <div class="chat-readiness-strip" style="background:var(--emerald-soft);">
          <div style="flex:1;min-width:240px;">
            <strong>Instant Apple On-Device AI Ready (0 bytes downloaded, 100% offline)</strong>
            <div style="font-size:12px;color:var(--text-secondary);margin-top:2px;">
              Start typing right now. Want longer 16K to 32K context for large PDFs or custom GGUFs? Download <strong>${esc(recName)}</strong> in the background.
            </div>
          </div>
          <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center;">
            ${
              pausedChatModel
                ? `<button type="button" class="btn btn-gold btn-sm" id="btnChatDownloadStart" data-model-id="${esc(pausedChatModel.id)}">Resume ${esc(pausedChatModel.display_name)} (${resumePct}%)</button>`
                : `<button type="button" class="btn btn-gold btn-sm" id="btnChatDownloadStart" data-model-id="${esc(recModelId)}">Upgrade in Background</button>`
            }
            <button type="button" class="btn btn-sm" id="btnChatLoadCustomGguf">Load .gguf…</button>
            <button type="button" class="text-link-btn" id="btnDismissUpgradeStrip" style="min-height:auto;padding:2px 6px;font-size:12px;">Hide</button>
          </div>
        </div>
      `;
    }
  } else if (state.chatTier === "on_device_silicon" && !localReady) {
    if (installedChatModels.length > 0) {
      const startTarget = installedChatModels[0];
      readinessHtml = `
        <div class="chat-readiness-strip">
          <div>
            <strong>Local model ready on disk: ${esc(startTarget.display_name)}</strong>
            <div style="font-size:12px;color:var(--text-secondary);">
              Start Vahren's built-in Apple Silicon Metal engine (127.0.0.1 loopback, zero internet).
            </div>
          </div>
          <div style="display:flex;gap:8px;flex-wrap:wrap;">
            <button type="button" class="btn btn-gold btn-sm" id="btnChatStartInstalled" data-model-id="${esc(startTarget.id)}" ${state.busy ? "disabled" : ""}>
              ${state.busy ? "Starting…" : "Start Local AI"}
            </button>
            <button type="button" class="btn btn-sm" id="btnChatLoadCustomGguf" ${state.busy ? "disabled" : ""}>Load Custom .gguf…</button>
          </div>
        </div>
      `;
    } else if (pausedChatModel) {
      const resumePct = Math.min(
        99,
        Math.round((pausedChatModel.partial_bytes * 100) / Math.max(1, pausedChatModel.approx_bytes))
      );
      readinessHtml = `
        <div class="chat-readiness-strip">
          <div style="flex:1;min-width:240px;">
            <strong>Paused Download Saved (${resumePct}% · ${esc(fmtBytes(pausedChatModel.partial_bytes))})</strong>
            <div style="font-size:12px;color:var(--text-secondary);margin-top:2px;">
              ${esc(pausedChatModel.display_name)} will pick up cleanly from saved chunks with 8-way parallel Range.
            </div>
          </div>
          <div style="display:flex;gap:8px;flex-wrap:wrap;">
            <button type="button" class="btn btn-gold btn-sm" id="btnChatDownloadStart" data-model-id="${esc(pausedChatModel.id)}">Resume Download</button>
            <button type="button" class="btn btn-danger btn-sm" id="btnChatDiscardPartial" data-model-id="${esc(pausedChatModel.id)}">Discard</button>
          </div>
        </div>
      `;
    } else {
      const ramLabel = lm && lm.system_ram_gb ? `${lm.system_ram_gb} GB Mac` : "your Mac";
      const recName = recModel ? recModel.display_name : "Qwen 3 4B Fast (2.5 GB)";
      readinessHtml = `
        <div class="chat-readiness-strip">
          <div style="flex:1;min-width:240px;">
            <strong>Fast Local AI Setup (${esc(ramLabel)} · 8-Way Parallel Resumable Download)</strong>
            <div style="font-size:12px;color:var(--text-secondary);margin-top:2px;">
              Recommended: <strong>${esc(recName)}</strong> (SHA-256 verified, Apache-2.0, runs 100% offline forever).
            </div>
          </div>
          <div style="display:flex;gap:8px;flex-wrap:wrap;">
            <button type="button" class="btn btn-gold btn-sm" id="btnChatDownloadStart" data-model-id="${esc(recModelId)}">
              Download &amp; Start (${esc(recModel ? fmtBytes(recModel.approx_bytes) : "2.5 GB")})
            </button>
            ${
              starterModel && starterModel.id !== recModelId
                ? `<button type="button" class="btn btn-sm" id="btnChatDownloadFastStarter" data-model-id="${esc(starterModel.id)}">Fastest Starter (1.3 GB)</button>`
                : ""
            }
            <button type="button" class="btn btn-sm" id="btnChatLoadCustomGguf">Load Custom .gguf…</button>
            <button type="button" class="btn btn-sm" id="btnChatProbeLocal">Detect Ollama / LM Studio</button>
          </div>
        </div>
      `;
    }
  } else if (state.chatTier === "home_box_lan" && !homeBoxReady) {
    readinessHtml = `
      <div class="chat-readiness-strip">
        <div style="flex:1;min-width:240px;">
          <strong>Home Box LAN GPU Offload</strong>
          <div style="font-size:12px;color:var(--text-secondary);margin-top:2px;">
            ${
              homeBoxUrl
                ? `Configured Home Box: <code>${esc(homeBoxUrl)}</code>. Click Probe to check available larger local models over your LAN or Tailscale.`
                : "Configure your Home Box LAN address in Settings -> Home Box to offload larger models to your own desktop or Mac Studio."
            }
          </div>
        </div>
        <div style="display:flex;gap:8px;">
          ${
            homeBoxUrl
              ? `<button type="button" class="btn btn-gold btn-sm" id="btnProbeHomeBoxAi" ${state.homeBoxProbing ? "disabled" : ""}>${state.homeBoxProbing ? "Checking…" : "Probe Home Box GPU"}</button>`
              : `<button type="button" class="btn btn-sm" id="btnChatGoSettings">Open Settings</button>`
          }
        </div>
      </div>
    `;
  }

  const threadListHtml = visibleThreads
    .map((t) => {
      const isActive = active && active.id === t.id ? "active" : "";
      const tagList = Array.isArray(t.tags) ? t.tags : [];
      const sourceLabel = tagList.includes("chatgpt")
        ? "ChatGPT"
        : tagList.includes("claude")
          ? "Claude"
          : "";
      const sourceBadge = sourceLabel
        ? `<span class="nav-tag">${esc(sourceLabel)}</span>`
        : "";
      const preview = highIsolation
        ? "Click to open (1 thread at a time)"
        : t.preview || "Empty chat";
      return `
        <div class="entry-card ${isActive}" data-chat-id="${esc(t.id)}" role="button" tabindex="0">
          <div class="chat-thread-card-head">
            <div class="entry-card-title">${esc(t.title || "Private Chat")}</div>
            <button type="button" class="chat-thread-del" data-chat-del="${esc(t.id)}" title="Move chat to Trash" aria-label="Delete chat">✕</button>
          </div>
          <div class="entry-card-preview">${esc(preview)}</div>
          <div class="entry-card-meta">
            <span>${esc(fmtDate(t.updated_at))}</span>
            <span class="nav-tag">${t.message_count || 0} msg</span>
            ${sourceBadge}
          </div>
        </div>
      `;
    })
    .join("");

  const activePayload = active && active.payload ? active.payload : null;
  const useMem = activePayload ? Boolean(activePayload.use_vault_memory) : false;
  const pinnedIds =
    activePayload && Array.isArray(activePayload.pinned_record_ids)
      ? activePayload.pinned_record_ids
      : [];
  const activeEngineBadge =
    state.chatTier === "apple_foundation"
      ? afAvailable
        ? `<span class="nav-tag emerald">Offline · Apple On-Device AI</span>`
        : `<span class="nav-tag">Requires macOS 26+</span>`
      : state.chatTier === "home_box_lan"
        ? homeBoxReady
          ? `<span class="nav-tag emerald">Home Box · ${esc(state.homeBoxAiStatus.active_model || "LAN GPU")}</span>`
          : `<span class="nav-tag gold">Home Box Offline</span>`
        : localReady
          ? `<span class="nav-tag emerald">Offline · ${esc((lm && lm.running_custom_model_name) || ai.active_model || "Local Silicon")}</span>`
          : `<span class="nav-tag">Setup Needed</span>`;

  const messages = activePayload && Array.isArray(activePayload.messages) ? activePayload.messages : [];
  let messagesHtml = "";
  if (messages.length === 0 && !state.chatStreaming) {
    messagesHtml = `
      <div class="chat-empty-card">
        <div class="eyebrow emerald" style="margin-bottom:6px;">ENCRYPTED PRIVATE AI · ZERO CLOUD LOGS</div>
        <h2>Ask anything privately.</h2>
        <p>
          Every prompt runs on your own hardware and saves inside your post-quantum encrypted vault alongside My Vault. No cloud account. No training. No third-party server holds a copy.
        </p>
        <div class="starter-grid">
          ${CHAT_STARTERS.map(
            (st, idx) => `
            <button type="button" class="starter-card" data-chat-starter="${idx}">
              <strong>${esc(st.title)}</strong>
              <span>${esc(st.sub)}</span>
            </button>
          `
          ).join("")}
        </div>
        <div style="display:flex;flex-wrap:wrap;gap:10px;align-items:center;padding-top:12px;border-top:1px solid var(--border);">
          <span style="font-size:12.5px;color:var(--text-muted);">Bring your history home offline:</span>
          <button type="button" class="btn btn-sm" id="btnChatImportChatGpt">Import ChatGPT History…</button>
          <button type="button" class="btn btn-sm" id="btnChatImportClaude">Import Claude History…</button>
        </div>
      </div>
    `;
  } else {
    messagesHtml = messages
      .map((m) => {
        const isUser = m.role === "user";
        const contentHtml = isUser ? esc(m.content) : renderSafeMarkdown(m.content);
        const tierLabel =
          m.tier === "home_box_lan"
            ? "Home Box LAN GPU"
            : m.tier === "apple_foundation"
              ? "Apple Foundation Models"
              : m.tier === "imported"
                ? "Imported Offline"
                : "On-Device Silicon";
        const cites = Array.isArray(m.citations) ? m.citations : [];
        const citationsHtml =
          cites.length > 0
            ? `<div class="chat-citations-row">
                ${cites
                  .map(
                    (c) => `
                  <button type="button" class="chat-citation-pill" data-jump-note="${esc(c.record_id)}" title="${esc(c.snippet || "")}">
                    <span>Vault Source: ${esc(c.title)}</span>
                  </button>
                `
                  )
                  .join("")}
              </div>`
            : "";
        const metaHtml = isUser
          ? `<div class="chat-msg-meta"><span>${esc(fmtDate(m.created_at))}</span></div>`
          : `<div class="chat-msg-meta">
               <span>${esc(m.model || "Local AI")} · ${esc(tierLabel)}</span>
               <span>· ${esc(fmtDate(m.created_at))}</span>
               <button type="button" class="text-link-btn" style="min-height:auto;padding:0 4px;font-size:11.5px;" data-copy-msg="${esc(m.id)}">Copy</button>
               <button type="button" class="text-link-btn" style="min-height:auto;padding:0 4px;font-size:11.5px;" data-promote-msg="${esc(m.id)}">Save to Vault</button>
             </div>`;
        return `
          <div class="chat-msg-row ${isUser ? "user" : "assistant"}">
            <div class="chat-bubble">
              ${contentHtml}
              ${citationsHtml}
            </div>
            ${metaHtml}
          </div>
        `;
      })
      .join("");

    if (state.chatStreaming) {
      messagesHtml += `
        <div class="chat-msg-row assistant">
          <div class="chat-bubble" id="chatStreamingBody">
            ${state.chatStreamingText ? renderSafeMarkdown(state.chatStreamingText) : `<span style="color:var(--text-muted);">Thinking privately on your hardware…</span>`}
          </div>
          <div class="chat-msg-meta">
            <span>Streaming locally…</span>
          </div>
        </div>
      `;
    }
  }

  const pinnedBarHtml =
    pinnedIds.length > 0
      ? `<div class="chat-pinned-bar">
           <span style="color:var(--text-muted);font-weight:600;">Pinned in RAM:</span>
           ${pinnedIds
             .map((pid) => {
               const meta = state.attachableNotes.find((n) => n.id === pid);
               const label = meta ? meta.title : pid.slice(0, 10);
               return `<button type="button" class="chat-citation-pill" data-unpin-note="${esc(pid)}" title="Click to unpin">${esc(label)} ✕</button>`;
             })
             .join("")}
         </div>`
      : "";

  return `
    <div class="chat-workspace">
      <section class="entry-list-col">
        <div class="list-header">
          <div class="list-header-top">
            <h2>Private Chat</h2>
            <button type="button" class="btn btn-primary btn-sm" id="btnNewChatThread">+ New</button>
          </div>
          <input id="chatSearchInput" class="input" type="search" value="${esc(state.chatSearchQuery)}" placeholder="Search chats…" />
        </div>
        <div class="entry-list-scroll" id="chatThreadListScroll">
          ${
            threadListHtml ||
            `<div class="empty-state">No chats yet. Start your first private conversation on the right.</div>`
          }
        </div>
      </section>

      <main class="chat-stage">
        <div class="chat-toolbar">
          <div class="chat-toolbar-left">
            <input id="chatThreadTitle" class="chat-title-input" type="text" value="${esc(active ? active.title : "New Private Chat")}" placeholder="Chat title…" ${!active ? "disabled" : ""} />
            ${activeEngineBadge}
          </div>
          <div class="chat-toolbar-controls">
            <select id="chatTierSelect" class="chat-tier-select" aria-label="Inference tier">
              ${
                afAvailable
                  ? `<option value="apple_foundation" ${state.chatTier === "apple_foundation" ? "selected" : ""}>Apple On-Device AI (0-Byte Offline)</option>`
                  : ""
              }
              <option value="on_device_silicon" ${state.chatTier === "on_device_silicon" ? "selected" : ""}>Local Metal GGUF / Ollama (Offline)</option>
              <option value="home_box_lan" ${state.chatTier === "home_box_lan" ? "selected" : ""}>Home Box LAN GPU</option>
            </select>
            <button type="button" class="chat-toggle-pill ${useMem ? "active" : ""}" id="btnToggleVaultMemory" title="${highIsolation ? "Bulk Vault Memory scan is paused in Assume-Spyware Mode (use Attach Note / PDF instead)" : "Search relevant notes from My Vault strictly in RAM for this chat"}">
              <span>${useMem ? "✓ Vault Memory On" : "Vault Memory"}</span>
              ${highIsolation ? `<span style="opacity:0.75;">(Paused)</span>` : ""}
            </button>
            <button type="button" class="btn btn-sm" id="btnChatAttachNotes">
              Attach Note / PDF${pinnedIds.length ? ` (${pinnedIds.length})` : ""}
            </button>
            ${
              state.chatTier === "on_device_silicon" && localReady
                ? `<button type="button" class="btn btn-sm" id="btnChatLoadCustomGguf" ${state.busy ? "disabled" : ""}>Load .gguf…</button>`
                : ""
            }
            ${
              active && messages.length > 0
                ? `<button type="button" class="btn btn-sm" id="btnChatSealCounsel">Seal for Counsel…</button>`
                : ""
            }
          </div>
        </div>

        ${readinessHtml}

        <div class="chat-messages" id="chatMessagesScroll">
          ${messagesHtml}
        </div>

        ${pinnedBarHtml}

        <div class="chat-composer-wrap">
          <form id="chatComposerForm" class="chat-composer">
            <textarea id="chatPromptInput" rows="2" placeholder="Message Vahren Private AI… (Enter to send, Shift+Enter for new line)" ${state.chatStreaming ? "disabled" : ""}>${esc(state.chatPromptDraft)}</textarea>
            ${
              state.chatStreaming
                ? `<button type="button" class="btn btn-danger" id="btnChatStop">Stop</button>`
                : `<button type="submit" class="btn btn-primary" id="btnChatSend">Send</button>`
            }
          </form>
        </div>
      </main>
    </div>
  `;
}

async function startModelDownloadInBackground(modelId, { autoStartOnFinish = true } = {}) {
  if (!modelId || state.downloadingModelId) return;
  state.downloadingModelId = modelId;
  state.downloadProgress = {
    model_id: modelId,
    phase: "resolving",
    downloaded_bytes: 0,
    total_bytes: 1,
    pct: 0,
    bytes_per_sec: 0,
    eta_secs: null,
  };
  render();
  try {
    state.localModels = await invoke("download_on_device_model", { modelId });
    state.downloadingModelId = null;
    state.downloadProgress = null;
    const spec = state.localModels?.models?.find((m) => m.id === modelId);
    if (autoStartOnFinish && spec && spec.kind === "chat_llm") {
      render();
      state.localModels = await invoke("start_managed_local_ai", { modelId });
      state.aiStatus = await invoke("probe_local_ai");
      state.chatTier = "on_device_silicon";
      state.chatTierManual = true;
      showToast(`${spec.display_name} verified and running offline on Apple Silicon Metal.`, "success");
    } else {
      showToast("Model downloaded & SHA-256 verified! Ready to use 100% offline.", "success");
    }
  } catch (err) {
    state.downloadingModelId = null;
    state.downloadProgress = null;
    state.localModels = await invoke("local_models_status").catch(() => state.localModels);
    const msg = String(err);
    showToast(msg, msg.toLowerCase().includes("paused") ? "info" : "error");
  } finally {
    state.downloadingModelId = null;
    state.downloadProgress = null;
    render();
  }
}

async function triggerLoadCustomGguf() {
  state.busy = true;
  render();
  try {
    const updated = await invoke("load_custom_gguf_dialog");
    if (updated) {
      state.localModels = updated;
      state.aiStatus = await invoke("probe_local_ai");
      state.chatTier = "on_device_silicon";
      showToast(
        `Loaded custom GGUF model (${updated.running_custom_model_name || "local model"}) offline on Metal.`,
        "success"
      );
    }
  } catch (err) {
    showToast(String(err), "error");
  } finally {
    state.busy = false;
    render();
  }
}

function bindChatWorkspaceEvents() {
  const scrollEl = document.getElementById("chatMessagesScroll");
  if (scrollEl && state.activeChatThread && state.activeChatThread.payload?.messages?.length > 0) {
    scrollEl.scrollTop = scrollEl.scrollHeight;
  }

  document.getElementById("btnNewChatThread")?.addEventListener("click", async () => {
    try {
      const created = await invoke("create_chat_thread", {
        title: "New Private Chat",
        modelHint: null,
        useVaultMemory: false,
      });
      state.activeChatThread = created;
      state.chatPromptDraft = "";
      await loadChatThreads({ keepActive: true, autoSelectFirst: false });
      render();
      document.getElementById("chatPromptInput")?.focus();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("chatSearchInput")?.addEventListener("input", (e) => {
    state.chatSearchQuery = e.target.value;
    render();
    const el = document.getElementById("chatSearchInput");
    if (el) {
      el.focus();
      el.setSelectionRange(el.value.length, el.value.length);
    }
  });

  document.querySelectorAll("[data-chat-id]").forEach((card) => {
    card.addEventListener("click", async (e) => {
      if (e.target.closest("[data-chat-del]")) return;
      const tid = card.getAttribute("data-chat-id");
      if (!tid || state.chatStreaming) return;
      try {
        state.activeChatThread = await invoke("open_chat_thread", { threadId: tid });
        if (state.attachableNotes.length === 0) {
          state.attachableNotes = await invoke("list_attachable_vault_notes").catch(() => []);
        }
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  document.querySelectorAll("[data-chat-del]").forEach((btn) => {
    btn.addEventListener("click", async (e) => {
      e.stopPropagation();
      const tid = btn.getAttribute("data-chat-del");
      if (!tid || state.chatStreaming) return;
      try {
        await invoke("delete_chat_thread", { threadId: tid, permanent: false });
        if (state.activeChatThread && state.activeChatThread.id === tid) {
          state.activeChatThread = null;
        }
        await loadChatThreads({ keepActive: true, autoSelectFirst: false });
        scheduleIcloudSync();
        showToast("Chat moved to Trash.", "info");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  document.getElementById("chatThreadTitle")?.addEventListener("change", async (e) => {
    if (!state.activeChatThread) return;
    const nextTitle = e.target.value.trim();
    if (!nextTitle) return;
    try {
      state.activeChatThread = await invoke("update_chat_thread_settings", {
        threadId: state.activeChatThread.id,
        title: nextTitle,
        useVaultMemory: null,
        pinnedRecordIds: null,
        modelHint: null,
      });
      await loadChatThreads({ keepActive: true, autoSelectFirst: false });
      scheduleIcloudSync();
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("chatTierSelect")?.addEventListener("change", async (e) => {
    state.chatTier = e.target.value;
    state.chatTierManual = true;
    if (state.chatTier === "home_box_lan") {
      const url = (state.syncConfig && state.syncConfig.relay_url) || state.syncRelayDraft || "";
      if (url && !state.homeBoxAiStatus) {
        state.homeBoxProbing = true;
        render();
        try {
          state.homeBoxAiStatus = await invoke("probe_home_box_ai_cmd", { relayUrl: url });
        } catch {
          state.homeBoxAiStatus = null;
        } finally {
          state.homeBoxProbing = false;
        }
      }
    }
    render();
  });

  document.getElementById("btnProbeHomeBoxAi")?.addEventListener("click", async () => {
    const url = (state.syncConfig && state.syncConfig.relay_url) || state.syncRelayDraft || "";
    if (!url) return;
    state.homeBoxProbing = true;
    render();
    try {
      state.homeBoxAiStatus = await invoke("probe_home_box_ai_cmd", { relayUrl: url });
      showToast(
        state.homeBoxAiStatus.available
          ? `Home Box GPU ready (${state.homeBoxAiStatus.active_model || "local model"}).`
          : "Home Box reachable, but no local LLM is running on it yet.",
        state.homeBoxAiStatus.available ? "success" : "info"
      );
    } catch (err) {
      state.homeBoxAiStatus = null;
      showToast(String(err), "error");
    } finally {
      state.homeBoxProbing = false;
      render();
    }
  });

  document.getElementById("btnChatGoSettings")?.addEventListener("click", async () => {
    state.activeTab = "settings";
    try {
      state.syncConfig = await invoke("get_sync_config");
    } catch {}
    render();
  });

  document.getElementById("btnChatProbeLocal")?.addEventListener("click", async () => {
    try {
      state.aiStatus = await invoke("probe_local_ai");
      state.localModels = await invoke("local_models_status");
      showToast(
        state.aiStatus.available
          ? `Connected to ${state.aiStatus.active_model || "local AI"}.`
          : "No local LLM detected yet. Click Download & Start Recommended Model for 1-click setup.",
        state.aiStatus.available ? "success" : "info"
      );
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("btnChatStartInstalled")?.addEventListener("click", async (e) => {
    const modelId = e.currentTarget.getAttribute("data-model-id");
    if (!modelId) return;
    state.busy = true;
    render();
    try {
      state.localModels = await invoke("start_managed_local_ai", { modelId });
      state.aiStatus = await invoke("probe_local_ai");
      showToast("On-device Metal AI engine started (100% offline).", "success");
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      state.busy = false;
      render();
    }
  });

  document.getElementById("btnChatLoadCustomGguf")?.addEventListener("click", triggerLoadCustomGguf);

  document.getElementById("btnChatDownloadStart")?.addEventListener("click", (e) => {
    const modelId = e.currentTarget.getAttribute("data-model-id");
    startModelDownloadInBackground(modelId, { autoStartOnFinish: true });
  });
  document.getElementById("btnChatDownloadFastStarter")?.addEventListener("click", (e) => {
    const modelId = e.currentTarget.getAttribute("data-model-id");
    startModelDownloadInBackground(modelId, { autoStartOnFinish: true });
  });
  document.getElementById("btnChatDiscardPartial")?.addEventListener("click", async (e) => {
    const modelId = e.currentTarget.getAttribute("data-model-id");
    if (!modelId) return;
    try {
      state.localModels = await invoke("discard_partial_model_download", { modelId });
      showToast("Discarded paused download chunks.", "info");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnDismissUpgradeStrip")?.addEventListener("click", () => {
    state.dismissedUpgradeStrip = true;
    render();
  });

  document.getElementById("btnCancelModelDlChat")?.addEventListener("click", () => {
    invoke("cancel_model_download").catch(() => {});
  });

  document.getElementById("btnToggleVaultMemory")?.addEventListener("click", async () => {
    try {
      if (!state.activeChatThread) {
        state.activeChatThread = await invoke("create_chat_thread", {
          title: "New Private Chat",
          modelHint: null,
          useVaultMemory: true,
        });
      } else {
        state.activeChatThread = await invoke("update_chat_thread_settings", {
          threadId: state.activeChatThread.id,
          title: null,
          useVaultMemory: !(state.activeChatThread.payload && state.activeChatThread.payload.use_vault_memory),
          pinnedRecordIds: null,
          modelHint: null,
        });
      }
      await loadChatThreads({ keepActive: true, autoSelectFirst: false });
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("btnChatAttachNotes")?.addEventListener("click", async () => {
    try {
      if (!state.activeChatThread) {
        state.activeChatThread = await invoke("create_chat_thread", {
          title: "New Private Chat",
          modelHint: null,
          useVaultMemory: false,
        });
      }
      state.attachableNotes = await invoke("list_attachable_vault_notes");
      openModal({
        type: "chat_pin_notes",
        selectedIds: [...(state.activeChatThread.payload?.pinned_record_ids || [])],
      });
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.querySelectorAll("[data-unpin-note]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      if (!state.activeChatThread) return;
      const pid = btn.getAttribute("data-unpin-note");
      const nextPins = (state.activeChatThread.payload?.pinned_record_ids || []).filter((id) => id !== pid);
      try {
        state.activeChatThread = await invoke("update_chat_thread_settings", {
          threadId: state.activeChatThread.id,
          title: null,
          useVaultMemory: null,
          pinnedRecordIds: nextPins,
          modelHint: null,
        });
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  document.getElementById("btnChatSealCounsel")?.addEventListener("click", () => {
    if (!state.activeChatThread) return;
    openModal({
      type: "counsel",
      id: state.activeChatThread.id,
      chamber: "inner-hearth",
      title: state.activeChatThread.title || "Private Chat",
    });
  });

  document.querySelectorAll("[data-chat-starter]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const idx = Number(btn.getAttribute("data-chat-starter"));
      const starter = CHAT_STARTERS[idx];
      if (!starter) return;
      state.chatPromptDraft = starter.prompt;
      render();
      const input = document.getElementById("chatPromptInput");
      if (input) {
        input.focus();
        input.setSelectionRange(input.value.length, input.value.length);
      }
    });
  });

  document.getElementById("btnChatImportChatGpt")?.addEventListener("click", async () => {
    try {
      const res = await invoke("import_chatgpt_dialog");
      if (res) {
        await loadChatThreads({ keepActive: false, autoSelectFirst: true });
        scheduleIcloudSync();
        showToast(`Imported ${res.imported} ChatGPT conversations into Private Chat (${res.skipped_duplicates} already existed).`, "success");
        render();
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("btnChatImportClaude")?.addEventListener("click", async () => {
    try {
      const res = await invoke("import_claude_dialog");
      if (res) {
        await loadChatThreads({ keepActive: false, autoSelectFirst: true });
        scheduleIcloudSync();
        showToast(`Imported ${res.imported} Claude conversations into Private Chat (${res.skipped_duplicates} already existed).`, "success");
        render();
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.querySelectorAll("[data-jump-note]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const noteId = btn.getAttribute("data-jump-note");
      if (!noteId) return;
      state.activeTab = "inner-hearth";
      state.listSubView = "active";
      await loadActiveChamber();
      await openRecordOnDemand(noteId, false);
      render();
    });
  });

  document.querySelectorAll("[data-copy-msg]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const mid = btn.getAttribute("data-copy-msg");
      const msg = state.activeChatThread?.payload?.messages?.find((m) => m.id === mid);
      if (!msg) return;
      try {
        await navigator.clipboard.writeText(msg.content);
        showToast("Copied reply to clipboard.", "success");
      } catch {
        showToast("Could not access clipboard.", "error");
      }
    });
  });

  document.querySelectorAll("[data-promote-msg]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const mid = btn.getAttribute("data-promote-msg");
      if (!state.activeChatThread || !mid) return;
      try {
        const rec = await invoke("promote_chat_message_to_note", {
          threadId: state.activeChatThread.id,
          messageId: mid,
        });
        scheduleIcloudSync();
        showToast(`Saved "${rec.title}" to My Vault.`, "success");
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  document.getElementById("btnChatStop")?.addEventListener("click", () => {
    invoke("cancel_local_ai").catch(() => {});
  });

  const promptInput = document.getElementById("chatPromptInput");
  promptInput?.addEventListener("input", (e) => {
    state.chatPromptDraft = e.target.value;
  });
  promptInput?.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      document.getElementById("chatComposerForm")?.requestSubmit();
    }
  });

  document.getElementById("chatComposerForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    if (state.chatStreaming) return;
    const text = (state.chatPromptDraft || "").trim();
    if (!text) return;

    try {
      if (!state.activeChatThread) {
        state.activeChatThread = await invoke("create_chat_thread", {
          title: "New Private Chat",
          modelHint: null,
          useVaultMemory: false,
        });
      }
      const threadId = state.activeChatThread.id;
      const useVaultMemory = Boolean(state.activeChatThread.payload?.use_vault_memory);
      const pinnedRecordIds = state.activeChatThread.payload?.pinned_record_ids || [];
      const homeBoxUrl =
        state.chatTier === "home_box_lan"
          ? (state.syncConfig && state.syncConfig.relay_url) || state.syncRelayDraft || null
          : null;

      // Optimistically show the user's message while streaming starts
      const prevPayload = state.activeChatThread.payload || {
        format: "VHRNCHAT1",
        use_vault_memory: useVaultMemory,
        pinned_record_ids: pinnedRecordIds,
        messages: [],
      };
      state.activeChatThread = {
        ...state.activeChatThread,
        payload: {
          ...prevPayload,
          messages: [
            ...(prevPayload.messages || []),
            {
              id: `pending-${Date.now()}`,
              role: "user",
              content: text,
              created_at: Math.floor(Date.now() / 1000),
              citations: [],
            },
          ],
        },
      };
      state.chatPromptDraft = "";
      state.chatStreaming = true;
      state.chatStreamingText = "";
      render();

      const res = await invoke("send_chat_message_streaming", {
        threadId,
        prompt: text,
        useVaultMemory,
        pinnedRecordIds,
        inferenceTier: state.chatTier,
        homeBoxUrl,
        preferredModel: state.status?.preferred_ai_model || null,
      });
      state.chatStreaming = false;
      state.chatStreamingText = "";
      state.activeChatThread = res.thread;
      await loadChatThreads({ keepActive: true, autoSelectFirst: false });
      scheduleIcloudSync();
      render();
      document.getElementById("chatPromptInput")?.focus();
    } catch (err) {
      state.chatStreaming = false;
      state.chatStreamingText = "";
      if (state.activeChatThread) {
        state.activeChatThread = await invoke("open_chat_thread", {
          threadId: state.activeChatThread.id,
        }).catch(() => state.activeChatThread);
      }
      await loadChatThreads({ keepActive: true, autoSelectFirst: false });
      showToast(String(err), "error");
      render();
    }
  });
}

function renderSettingsPanel() {
  const s = state.status;
  const tid = state.touchId || {};
  const ai = state.aiStatus;
  const isProof = state.uiMode === "proof";

  const inlineKitHtml = state.inlineRecoveryKit
    ? `<div class="print-backup-sheet" style="margin-top:14px;padding:16px;border:1px solid var(--border-strong);border-radius:12px;background:var(--bg-base);">
         <h4 style="margin:0 0 6px;font-family:var(--font-serif);">Vahren: Personal Backup Key (24 Words)</h4>
         <p style="margin:0 0 10px;font-size:12.5px;color:var(--text-secondary);">Print this sheet, place it in a fireproof safe or lockbox, and keep it private.</p>
         ${renderBackupWordsGridHtml(state.inlineRecoveryKit.words)}
         <div class="no-print" style="display:flex;gap:10px;flex-wrap:wrap;margin-top:10px;">
           <button type="button" class="btn btn-gold btn-sm" id="btnPrintInlineKit">Print Backup Key</button>
           <button type="button" class="btn btn-sm" id="btnHideInlineKit">Hide Words</button>
         </div>
       </div>`
    : "";

  const modelPickerHtml =
    ai && ai.models && ai.models.length > 0
      ? `<div class="field" style="margin-top:12px;">
          <label for="aiModelSelect">Active On-Device Model</label>
          <select id="aiModelSelect" class="select">
            <option value="">Automatic (${esc(ai.models[0])})</option>
            ${ai.models
              .map(
                (m) => `<option value="${esc(m)}" ${s.preferred_ai_model === m ? "selected" : ""}>${esc(m)}</option>`
              )
              .join("")}
          </select>
        </div>`
      : "";

  const pulseHtml = state.pulse
    ? `<div class="pulse-grid">
         <div class="pulse-stat"><strong>${state.pulse.hearth_entries}</strong><span>Journal Notes</span></div>
         <div class="pulse-stat"><strong>${state.pulse.family_entries}</strong><span>Family Notes</span></div>
         <div class="pulse-stat"><strong>${state.pulse.total_attachments}</strong><span>Saved Files</span></div>
         <div class="pulse-stat"><strong>${state.pulse.distinct_active_days_30d}</strong><span>Active Days (30d)</span></div>
       </div>
       <button type="button" class="btn btn-sm" id="btnCopyPulse">Copy Anonymous Summary (Zero Content)</button>`
    : `<button type="button" class="btn btn-sm" id="btnLoadPulse">Show Local Stats (Never Leaves Device)</button>`;

  return `
    <main class="panel-scroll">
      <div class="eyebrow">SETTINGS</div>
      <h2 class="panel-title">Lock, Backups &amp; Preferences</h2>
      <p class="panel-sub">
        Everything in Vahren lives privately on this computer, never uploaded and never tracked.
      </p>
      <div style="margin:-10px 0 18px;">
        <button type="button" class="btn btn-sm" id="btnPrivacyGuideSettings">How Your Privacy Works (Plain English)</button>
      </div>

      <div class="card">
        <h3>Protection</h3>
        <div class="mode-switch" role="group" aria-label="Protection level" style="margin-bottom:12px;display:inline-flex;">
          <button type="button" class="mode-btn" data-prot-level="everyday" aria-pressed="${(state.protectionTab || (s.high_isolation_mode ? "paired" : "everyday")) === "everyday"}">Everyday</button>
          <button type="button" class="mode-btn" data-prot-level="paired" aria-pressed="${(state.protectionTab || (s.high_isolation_mode ? "paired" : "everyday")) === "paired"}">Paired Phone</button>
          <button type="button" class="mode-btn" data-prot-level="offline" aria-pressed="${(state.protectionTab || (s.high_isolation_mode ? "paired" : "everyday")) === "offline"}">Offline Phone</button>
        </div>
        ${(() => {
          const level = state.protectionTab || (s.high_isolation_mode ? "paired" : "everyday");
          if (level === "paired") {
            return `
              <p style="margin:0 0 10px;">
                Opens <strong>1 note at a time</strong> when you click it, clears the screen when you switch windows, and asks your paired iPhone for <strong>1 physical tap</strong> per protected note.
              </p>
              <div class="mono-box" style="margin-bottom:10px;">
                iPhone status: <strong>${
                  s.paired_token_dir
                    ? s.token_dir_connected
                      ? `Connected (${esc(s.paired_token_dir)})`
                      : `Disconnected (${esc(s.paired_token_dir)})`
                    : "Not paired yet"
                }</strong>
              </div>
              <div style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-bottom:10px;">
                <button type="button" class="btn btn-gold btn-sm" id="btnScanCompanionsTop" ${state.scanningCompanions || state.busy ? "disabled" : ""}>
                  ${state.scanningCompanions ? "Looking for iPhone…" : "Find Nearby iPhone"}
                </button>
                ${s.paired_token_dir ? `<button type="button" class="btn btn-sm" id="btnDetachTokenTop">Unpair</button>` : ""}
              </div>
              ${
                state.discoveredCompanions.length
                  ? `<div style="display:flex;flex-direction:column;gap:8px;margin-bottom:10px;">
                      ${state.discoveredCompanions
                        .map(
                          (c) => `
                        <div class="mono-box" style="display:flex;align-items:center;justify-content:space-between;gap:10px;margin:0;">
                          <div><strong>${esc(c.name)}</strong> <span style="opacity:.75;">(${esc(c.service_kind)})</span></div>
                          <button type="button" class="btn btn-gold btn-sm" data-pair-companion-url="${esc(c.endpoint_url)}" ${state.busy ? "disabled" : ""}>Connect</button>
                        </div>`
                        )
                        .join("")}
                    </div>`
                  : state.scannedCompanionsOnce && !state.scanningCompanions
                    ? `<div style="font-size:12.5px;color:var(--text-muted);margin-bottom:8px;">No iPhone found on this Wi-Fi. Open Vahren on your iPhone -> Mac Key -> Activate, then try again.</div>`
                    : ""
              }
              <p style="margin:0;font-size:12px;color:var(--text-muted);">
                Honest note: on newer macOS, built-in screen recording can still capture whatever single note is currently open on screen.
              </p>
            `;
          }
          if (level === "offline") {
            return `
              <p style="margin:0 0 12px;">
                Keep your most sensitive notes on a spare iPhone in permanent <strong>Airplane Mode</strong>. Move notes back and forth strictly through your camera, with zero Wi-Fi, Bluetooth, or cables.
              </p>
              <div style="display:flex;flex-wrap:wrap;gap:10px;">
                <button type="button" class="btn btn-gold btn-sm" id="btnScanOpticalProtection">Scan from Offline Phone</button>
                <button type="button" class="btn btn-sm" id="btnGoCameraTransfer">Move Whole Vault via Camera</button>
              </div>
            `;
          }
          return `
            <p style="margin:0;">
              Encrypted privately on this Mac with 1-second Touch ID. Zero cloud, zero accounts, and zero extra setup.
            </p>
          `;
        })()}
      </div>

      <div class="card">
        <h3>Move to Another Device</h3>
        <div style="display:flex;flex-wrap:wrap;gap:10px;align-items:center;justify-content:space-between;margin-bottom:12px;">
          <div class="mode-switch" role="group" aria-label="Transfer method">
            <button type="button" class="mode-btn" data-move-mode="wifi" aria-pressed="${state.moveVaultMode !== "camera"}">Same Wi-Fi</button>
            <button type="button" class="mode-btn" data-move-mode="camera" aria-pressed="${state.moveVaultMode === "camera"}">Camera Only (No Wi-Fi)</button>
          </div>
          <button type="button" class="btn btn-sm" id="btnScanOpticalSettings">Scan from Other Device</button>
        </div>
        ${
          state.moveVaultMode === "camera"
            ? `<p style="margin:0 0 10px;font-size:13px;color:var(--text-secondary);">
                 Pick a one-time passphrase (8+ characters) to move your vault to an Airplane-Mode phone strictly through the camera.
               </p>
               ${
                 state.airgapStream
                   ? `<div style="display:flex;flex-wrap:wrap;gap:16px;align-items:center;">
                        <div id="airgapQrHost" style="width:250px;height:250px;padding:12px;background:#ffffff;border-radius:14px;flex-shrink:0;">
                          ${state.airgapStream.svg_frames[state.airgapFrameIdx % state.airgapStream.svg_frames.length]}
                        </div>
                        <div style="flex:1;min-width:220px;">
                          <div class="mono-box" style="margin-bottom:10px;font-size:12px;">
                            <span id="airgapFrameCounter">Part ${(state.airgapFrameIdx % Math.max(1, state.airgapStream.part_count)) + 1} of ${state.airgapStream.part_count} · Keep pointing until finished</span>
                            <span class="proof-only"><br/>Frame ${(state.airgapFrameIdx % state.airgapStream.svg_frames.length) + 1}/${state.airgapStream.svg_frames.length} · ${state.airgapStream.total_bytes} B · BLAKE3 ${esc(state.airgapStream.digest_hex)}</span>
                          </div>
                          <div style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;">
                            <button type="button" class="btn btn-sm" id="btnAirgapPause">${state.airgapPaused ? "Resume" : "Pause"}</button>
                            <button type="button" class="btn btn-sm" id="btnAirgapSpeed">${state.airgapFps === 2 ? "Faster" : "Slower"}</button>
                            <button type="button" class="btn btn-danger btn-sm" id="btnAirgapStop">Stop</button>
                          </div>
                        </div>
                      </div>`
                   : `<form id="airgapQrForm" style="display:flex;flex-wrap:wrap;gap:10px;align-items:center;">
                        <input id="airgapPassInput" class="input" type="password" minlength="8" placeholder="One-time passphrase (8+ characters)" style="flex:1;min-width:240px;" required />
                        <button type="submit" class="btn btn-gold btn-sm" ${state.airgapBusy ? "disabled" : ""}>${state.airgapBusy ? "Preparing QR…" : "Show Camera QR"}</button>
                      </form>`
               }`
            : `<p style="margin:0 0 10px;font-size:13px;color:var(--text-secondary);">
                 Tap <strong>Scan</strong> on your iPhone on the same Wi-Fi to move your vault in 3 seconds. Travel Decoy is never included.
               </p>
               ${
                 state.transferClaimed
                   ? `<div class="mono-box" style="margin-bottom:10px;border-color:rgba(16,185,129,0.45);"><strong>Done.</strong> Your iPhone now shares this Mac's private vault.</div>`
                   : ""
               }
               ${
                 state.transferOffer
                   ? `<div style="display:flex;flex-wrap:wrap;gap:16px;align-items:center;">
                        <div style="width:210px;height:210px;padding:10px;background:#ffffff;border-radius:14px;flex-shrink:0;">
                          ${state.transferOffer.qr_svg}
                        </div>
                        <div style="flex:1;min-width:220px;">
                          <div class="mono-box" style="margin-bottom:10px;word-break:break-all;font-size:11.5px;">
                            <strong>Single-use code (2 min)</strong> · ${state.transferOffer.entry_count} notes
                            <span class="proof-only"><br/>${esc(state.transferOffer.uri)}</span>
                          </div>
                          <div style="display:flex;flex-wrap:wrap;gap:8px;">
                            <button type="button" class="btn btn-sm" id="btnCopyTransferUri">Copy Pairing Code</button>
                            <button type="button" class="btn btn-danger btn-sm" id="btnStopTransfer">Stop</button>
                          </div>
                        </div>
                      </div>`
                   : `<button type="button" class="btn btn-gold btn-sm" id="btnStartTransfer" ${state.busy ? "disabled" : ""}>Show Wi-Fi QR for iPhone</button>`
               }`
        }
      </div>

      <div class="card">
        <h3>Lock &amp; Backup Key</h3>
        <div class="field">
          <label for="idleLockSelect">Lock automatically after inactivity</label>
          <select id="idleLockSelect" class="select">
            <option value="5" ${s.idle_lock_minutes === 5 ? "selected" : ""}>After 5 minutes</option>
            <option value="15" ${s.idle_lock_minutes === 15 ? "selected" : ""}>After 15 minutes (Recommended)</option>
            <option value="30" ${s.idle_lock_minutes === 30 ? "selected" : ""}>After 30 minutes</option>
            <option value="0" ${s.idle_lock_minutes === 0 ? "selected" : ""}>Only when I click Lock</option>
          </select>
        </div>

        <div style="margin:16px 0;padding-top:14px;border-top:1px solid var(--border);">
          <strong style="display:block;margin-bottom:6px;">Touch ID Quick-Unlock</strong>
          ${
            tid.entitled && (tid.enrolled || tid.user_presence)
              ? tid.enabled
                ? `<p style="margin:0 0 10px;font-size:13.5px;color:var(--text-secondary);">${esc(tid.detail || "Data Protection Keychain KEK active (raw password is never stored).")}</p>
                   ${
                     tid.supported && !tid.enrolled
                       ? `<p style="margin:0 0 10px;font-size:12.5px;color:var(--text-muted);">Note: macOS currently reports 0 Touch ID fingerprints to apps (this happens if Touch ID is not enrolled, the lid is closed, or macOS <code>biometrickitd</code> needs a restart via <code>sudo killall biometrickitd</code> or a reboot). Until macOS reports Touch ID available, unlock uses your Mac password.</p>`
                       : ""
                   }
                   <button type="button" class="btn btn-sm" id="btnDisableTouchId">Turn Off Touch ID</button>`
                : s.has_passphrase
                  ? `<p style="margin:0 0 10px;font-size:13px;color:var(--text-muted);">${esc(tid.detail || "Stores a random 32-byte KEK in macOS Data Protection Keychain; raw password is never stored.")}</p>
                     <form id="enableTouchIdForm" style="display:flex;flex-wrap:wrap;gap:10px;align-items:center;">
                       <input id="touchIdPw" class="input" type="password" placeholder="Enter your password once to turn on Touch ID" style="flex:1;min-width:240px;" required />
                       <button type="submit" class="btn btn-primary">Turn On Touch ID</button>
                     </form>`
                  : `<p style="margin:0 0 10px;font-size:13px;color:var(--text-muted);">${esc(tid.detail || "Turn on 1-second Touch ID / Mac Unlock on this Mac with a fresh local Data Protection Keychain key.")}</p>
                     <button type="button" class="btn btn-gold btn-sm" id="btnEnableTouchIdUnlocked">Turn On Touch ID on This Mac</button>`
              : `<p style="margin:0;font-size:13px;color:var(--text-muted);">${esc(tid.detail || "Set up Touch ID in macOS System Settings and launch the signed Vahren.app bundle to enable Touch ID.")}</p>`
          }
        </div>

        <div style="margin:16px 0;padding-top:14px;border-top:1px solid var(--border);">
          <strong style="display:block;margin-bottom:6px;">1-Page Personal Backup Key ${s.has_recovery_kit ? `<span class="nav-tag emerald" style="margin-left:6px;">Saved</span>` : ""}</strong>
          <p style="margin:0 0 12px;font-size:13.5px;color:var(--text-secondary);">
            Protects <em>you</em> if you ever forget your password. Print it and keep it in a safe place at home.
          </p>
          <div style="display:flex;flex-wrap:wrap;gap:10px;">
            <button type="button" class="btn btn-gold" id="btnShowInlineKit">Generate &amp; Print Backup Key</button>
            <button type="button" class="btn" id="btnGenRecoveryKit">Save Printable File…</button>
          </div>
          ${inlineKitHtml}
        </div>

        <div style="margin-top:16px;padding-top:14px;border-top:1px solid var(--border);">
          ${
            s.has_passphrase
              ? `<strong style="display:block;margin-bottom:10px;">Change Password</strong>
                 <form id="changePwForm">
                   <div class="field">
                     <label for="chgCurPw">Current password</label>
                     <input id="chgCurPw" class="input" type="password" required />
                   </div>
                   <div class="field">
                     <label for="chgNewPw">New password (6+ characters)</label>
                     <input id="chgNewPw" class="input" type="password" required />
                   </div>
                   <button type="submit" class="btn btn-primary" ${state.busy ? "disabled" : ""}>Update Password</button>
                 </form>`
              : `<strong style="display:block;margin-bottom:6px;">Add a Backup Password <span class="nav-tag gold" style="margin-left:6px;">Touch ID Only</span></strong>
                 <p style="margin:0 0 12px;font-size:13px;color:var(--text-secondary);">
                   Your vault currently opens exclusively with Touch ID. Add an optional Backup Password so you can unlock even if Touch ID is reset (Touch ID stays enabled).
                 </p>
                 <form id="setInitialPwForm">
                   <div class="field">
                     <label for="initBackupPw">Backup password (6+ characters)</label>
                     <input id="initBackupPw" class="input" type="password" autocomplete="off" placeholder='Try 3 or 4 words, like "amber cedar harbor lantern"' required />
                   </div>
                   <div class="field">
                     <label for="initBackupPwConfirm">Repeat backup password</label>
                     <input id="initBackupPwConfirm" class="input" type="password" autocomplete="off" required />
                   </div>
                   <button type="submit" class="btn btn-gold" ${state.busy ? "disabled" : ""}>Save Backup Password</button>
                 </form>`
          }
        </div>
      </div>

      <div class="card">
        <h3>
          iCloud Drive Backup &amp; Mac / iPhone Sync
          ${
            s.icloud_folder_path
              ? `<span class="nav-tag emerald" style="margin-left:6px;">Active · Zero-Trust E2EE</span>`
              : `<span class="nav-tag" style="margin-left:6px;">Optional · Off by Default</span>`
          }
        </h3>
        <p style="margin-bottom:12px;">
          Keep your live SQLite database strictly local on this Mac (zero cloud WAL corruption) while automatically syncing encrypted 4 KiB hash-chained frames, atomic snapshots, and a clickable offline <code>Vahren-Backup-Key.html</code> Trust Card across your Mac and iPhone via Apple's shared <code>iCloud Drive / Vahren</code> container. Travel Decoy is structurally excluded.
        </p>
        ${
          s.icloud_folder_path
            ? `<div class="mono-box" style="margin-bottom:12px;">
                 Folder: <strong>${esc(s.icloud_folder_path === "icloud://Vahren" ? "iCloud Drive / Vahren" : s.icloud_folder_path)}</strong>
                 ${s.icloud_folder_path === "icloud://Vahren" && state.icloudProbe && state.icloudProbe.default_folder_path ? `<span class="proof-only"><br/>Path: ${esc(state.icloudProbe.default_folder_path)}</span>` : ""}
                 ${s.icloud_last_sync_utc ? `<br/>Last Synced: ${esc(s.icloud_last_sync_utc.slice(0, 19).replace("T", " "))} UTC` : ""}
                 ${
                   state.icloudLastReport
                     ? `<br/>Device: <code>${esc(state.icloudLastReport.device_id)}</code>${state.icloudLastReport.snapshot_bytes ? ` · Snapshot: ${fmtBytes(state.icloudLastReport.snapshot_bytes)}` : ""}${state.icloudLastReport.pending_icloud_stubs > 0 ? ` · ${state.icloudLastReport.pending_icloud_stubs} downloading from iCloud` : ""}`
                     : ""
                 }
               </div>

               <div style="margin:12px 0 14px;padding:14px 16px;border-radius:12px;border:1px solid var(--border);background:var(--bg-base);">
                 <div style="display:flex;flex-wrap:wrap;justify-content:space-between;align-items:center;gap:8px;margin-bottom:6px;">
                   <strong style="font-size:13.5px;">Backup Key in iCloud Drive (<code>Vahren-Backup-Key.html</code>)</strong>
                   ${
                     s.cloud_backup_key_mode === "icloud_keychain_e2ee"
                       ? `<span class="nav-tag emerald">iCloud Keychain E2EE · 1-Click</span>`
                       : s.cloud_backup_key_mode === "split_2_of_2_zero_apple"
                         ? `<span class="nav-tag gold">2-of-2 Split · Zero Apple Keychain</span>`
                         : `<span class="nav-tag">Not Created Yet</span>`
                   }
                 </div>
                 ${
                   s.cloud_backup_key_mode === "icloud_keychain_e2ee"
                     ? `<p style="margin:0 0 10px;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
                          Vault Fingerprint <code>${esc(s.cloud_backup_key_fingerprint || "")}</code> · Key ID <code>${esc(s.cloud_backup_key_id || "")}</code>.<br/>
                          Your encrypted Backup Key and Trust Card sit visibly inside <code>iCloud Drive / Vahren/</code> with zero readable secrets. Your 256-bit unlock key syncs through Apple's end-to-end encrypted iCloud Keychain (protected by your Mac/iPhone passcode). Ensure <strong>System Settings &rarr; Apple Account &rarr; iCloud &rarr; Passwords &amp; Keychain</strong> is on.
                        </p>
                        <div style="display:flex;flex-wrap:wrap;gap:8px;">
                          <button type="button" class="btn btn-primary btn-sm" id="btnRevealIcloudCard">Preview Trust Card</button>
                          <button type="button" class="btn btn-sm" id="btnSetupIcloudSplit" ${state.icloudSyncBusy ? "disabled" : ""}>Upgrade to Zero-Apple-Trust 2-of-2 Split…</button>
                          <button type="button" class="btn btn-sm" id="btnOpenIcloudSettings">iCloud Keychain Settings…</button>
                          <button type="button" class="btn btn-danger btn-sm" id="btnRevokeIcloudKey" ${state.icloudSyncBusy ? "disabled" : ""}>Remove Cloud Key</button>
                        </div>`
                     : s.cloud_backup_key_mode === "split_2_of_2_zero_apple"
                       ? `<p style="margin:0 0 10px;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
                            Vault Fingerprint <code>${esc(s.cloud_backup_key_fingerprint || "")}</code> · Key ID <code>${esc(s.cloud_backup_key_id || "")}</code>.<br/>
                            Apple iCloud Keychain holds zero keys. Only the 256-bit Cloud Half sits inside <code>iCloud Drive / Vahren/</code>; combine it with your saved <code>VHRN-K2-...</code> Personal Half to restore on another Mac.
                          </p>
                          <div style="display:flex;flex-wrap:wrap;gap:8px;">
                            <button type="button" class="btn btn-primary btn-sm" id="btnRevealIcloudCard">Preview Trust Card</button>
                            <button type="button" class="btn btn-sm" id="btnSetupIcloudSplit" ${state.icloudSyncBusy ? "disabled" : ""}>Generate New 2-of-2 Split Code…</button>
                            <button type="button" class="btn btn-sm" id="btnSetupIcloudKeychain" ${state.icloudSyncBusy ? "disabled" : ""}>Switch to 1-Click iCloud Keychain E2EE</button>
                            <button type="button" class="btn btn-danger btn-sm" id="btnRevokeIcloudKey" ${state.icloudSyncBusy ? "disabled" : ""}>Remove Cloud Key</button>
                          </div>`
                       : `<p style="margin:0 0 10px;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
                            Add a confidence-inspiring, locked <code>Vahren-Backup-Key.html</code> card and encrypted Backup Key inside your sync folder so restoring on a new Mac is unmistakable.
                          </p>
                          <div style="display:flex;flex-wrap:wrap;gap:8px;">
                            <button type="button" class="btn btn-gold btn-sm" id="btnSetupIcloudKeychain" ${state.icloudSyncBusy ? "disabled" : ""}>Add 1-Click iCloud Keychain E2EE Key</button>
                            <button type="button" class="btn btn-sm" id="btnSetupIcloudSplit" ${state.icloudSyncBusy ? "disabled" : ""}>Add Zero-Apple-Trust 2-of-2 Split Key…</button>
                          </div>`
                 }
               </div>

               <div style="display:flex;flex-wrap:wrap;gap:10px;">
                 <button type="button" class="btn btn-gold btn-sm" id="btnSyncIcloudNow" ${state.icloudSyncBusy ? "disabled" : ""}>${state.icloudSyncBusy ? "Syncing…" : "Sync Now"}</button>
                 <button type="button" class="btn btn-sm" id="btnRevealIcloudFolder">Reveal in Finder</button>
                 <button type="button" class="btn btn-sm" id="btnEnableIcloudCustom" ${state.icloudSyncBusy ? "disabled" : ""}>Change Folder…</button>
                 <button type="button" class="btn btn-danger btn-sm" id="btnDisableIcloudSync" ${state.icloudSyncBusy ? "disabled" : ""}>Turn Off</button>
               </div>`
            : `${
                !s.has_passphrase && !s.has_recovery_kit && state.icloudProbe && !state.icloudProbe.keychain_entitled
                  ? `<div class="mono-box" style="margin-bottom:12px;border-color:rgba(217,171,84,0.5);">
                       <strong>Add a Backup Password, 24-word Backup Key, or 2-of-2 Split Key first.</strong><br/>
                       Local Touch ID keys stay locked to this Mac's hardware, so a second Mac needs a portable Backup Key to unlock your iCloud copy.
                       <div style="display:flex;flex-wrap:wrap;gap:8px;margin-top:8px;">
                         <button type="button" class="btn btn-gold btn-sm" id="btnIcloudJumpPw">Add Backup Password</button>
                         <button type="button" class="btn btn-sm" id="btnIcloudJumpKit">Generate 24-Word Backup Key</button>
                       </div>
                     </div>`
                  : `<p style="margin:0 0 12px;font-size:12.5px;color:var(--text-muted);line-height:1.5;">
                       <strong>1-Click Default (Apple iCloud Keychain E2EE):</strong> Encrypts your vault and writes a visible <code>Vahren-Backup-Key.html</code> card to <code>iCloud Drive / Vahren/</code>. Your random 256-bit unlock key syncs only via Apple's end-to-end encrypted iCloud Keychain (protected by your Mac/iPhone passcode). Want zero Apple Keychain dependency? Pick <strong>Zero-Apple-Trust 2-of-2 Split Key</strong> instead.
                     </p>`
              }
               <div style="display:flex;flex-wrap:wrap;gap:10px;">
                 ${
                   !state.icloudProbe || state.icloudProbe.icloud_drive_available
                     ? `<button type="button" class="btn btn-gold" id="btnEnableIcloudDefault" ${state.icloudSyncBusy ? "disabled" : ""}>
                          ${state.icloudSyncBusy ? "Encrypting & syncing…" : "Turn On iCloud Drive Backup & Key"}
                        </button>
                        <button type="button" class="btn btn-sm" id="btnSetupIcloudSplit" ${state.icloudSyncBusy ? "disabled" : ""}>
                          Use Zero-Apple-Trust 2-of-2 Split Key…
                        </button>`
                     : `<span style="font-size:12.5px;color:var(--text-muted);align-self:center;">iCloud Drive folder not detected on this Mac (enable it in System Settings or pick another folder).</span>`
                 }
                 <button type="button" class="btn btn-sm" id="btnEnableIcloudCustom" ${state.icloudSyncBusy || (!s.has_passphrase && !s.has_recovery_kit && !s.cloud_backup_key_mode) ? "disabled" : ""}>
                   Choose Another Folder (Dropbox / Drive / NAS)…
                 </button>
               </div>`
        }
      </div>

      <div class="card">
        <h3>Backups, Export &amp; Import</h3>
        <p>
          Keep a safe backup copy on an external drive or cloud folder (already locked with your password), export a readable copy anytime, or bring in older notes.
        </p>
        <div style="display:flex;flex-wrap:wrap;gap:10px;margin-bottom:12px;">
          <button type="button" class="btn btn-gold" id="btnBackupVault">Back Up Everything…</button>
          <button type="button" class="btn btn-primary" id="btnExportMd">Export Readable Copy (.md)…</button>
        </div>
        <div style="display:flex;flex-wrap:wrap;gap:10px;">
          <button type="button" class="btn btn-sm" id="btnImportMd">Import Markdown / Obsidian…</button>
          <button type="button" class="btn btn-sm" id="btnImportChatGpt">Import ChatGPT Export…</button>
          <button type="button" class="btn btn-sm" id="btnImportClaude">Import Claude Export…</button>
          <button type="button" class="btn btn-sm" id="btnImportVahren">Import Vahren Backup (.json)…</button>
        </div>
      </div>

      <div class="card">
        <h3>Private On-Device AI &amp; Offline Voice</h3>
        <p>
          ${
            ai && ai.available
              ? `Connected privately to <strong>${esc(ai.active_model || "your on-device model")}</strong> strictly on your Mac. Zero words ever leave your computer.`
              : `<strong>Built-in Guided Reflection Prompts are active</strong> with zero setup. Want deeper, personalized AI reflections or automatic offline voice-to-text? Download a verified open-weight model once below. After that, it runs 100% offline forever.`
          }
        </p>
        ${
          state.localModels && state.localModels.models
            ? `<div style="display:flex;flex-direction:column;gap:10px;margin:14px 0;">
                ${state.localModels.models
                  .map((m) => {
                    const isDownloading = state.downloadingModelId === m.id;
                    const isRunning = state.localModels.running_model_id === m.id;
                    const prog = isDownloading && state.downloadProgress ? state.downloadProgress : null;
                    const isChat = m.kind === "chat_llm";
                    let actionHtml = "";
                    if (isDownloading) {
                      actionHtml = `
                        <div style="display:flex;align-items:center;gap:10px;width:100%;margin-top:8px;">
                          <div class="strength-track" style="flex:1;"><div class="strength-fill" id="dlProgressFill" style="width:${prog ? prog.pct : 2}%;background:var(--gold);"></div></div>
                          <span id="dlProgressLabel" style="font-family:var(--font-mono);font-size:12px;">${esc(fmtDownloadProgress(prog))}</span>
                          <button type="button" class="btn btn-sm" id="btnCancelModelDl">Pause</button>
                        </div>`;
                    } else if (m.installed) {
                      actionHtml = `
                        <div style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-top:8px;">
                          ${
                            isChat
                              ? isRunning
                                ? `<span class="nav-tag emerald">● Running Offline</span>
                                   <button type="button" class="btn btn-sm" id="btnStopManagedAi">Stop</button>`
                                : `<button type="button" class="btn btn-gold btn-sm" data-start-model="${esc(m.id)}">Turn On Private AI</button>`
                              : `<span class="nav-tag emerald">✓ Ready for Voice Notes</span>`
                          }
                          <span style="font-size:11.5px;color:var(--text-muted);">${esc(fmtBytes(m.disk_bytes))}${m.sha256_short ? ` · SHA-256 ${esc(m.sha256_short)}…` : ""}</span>
                          <button type="button" class="btn btn-danger btn-sm" data-delete-model="${esc(m.id)}">Remove</button>
                        </div>`;
                    } else if ((m.partial_bytes || 0) > 0) {
                      const pctSaved = Math.min(99, Math.round((m.partial_bytes * 100) / Math.max(1, m.approx_bytes)));
                      actionHtml = `
                        <div style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-top:8px;">
                          <button type="button" class="btn btn-gold btn-sm" data-download-model="${esc(m.id)}" ${state.downloadingModelId ? "disabled" : ""}>
                            Resume Download (${pctSaved}% · ${esc(fmtBytes(m.partial_bytes))} saved)
                          </button>
                          <button type="button" class="btn btn-danger btn-sm" data-discard-partial="${esc(m.id)}">Discard Partial</button>
                        </div>`;
                    } else {
                      actionHtml = `
                        <div style="margin-top:8px;">
                          <button type="button" class="btn btn-primary btn-sm" data-download-model="${esc(m.id)}" ${state.downloadingModelId ? "disabled" : ""}>
                            Download Once (${esc(fmtBytes(m.approx_bytes))} · 8x Parallel)
                          </button>
                        </div>`;
                    }
                    return `
                      <div style="padding:12px 14px;border:1px solid var(--border);border-radius:12px;background:var(--bg-base);">
                        <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;">
                          <strong>${esc(m.display_name)}</strong>
                          ${m.recommended ? `<span class="nav-tag gold">Recommended</span>` : ""}
                        </div>
                        <div style="font-size:12.5px;color:var(--text-secondary);margin-top:3px;">${esc(m.tagline)}</div>
                        ${actionHtml}
                      </div>
                    `;
                  })
                  .join("")}
              </div>`
            : ""
        }
        <div style="margin:14px 0;padding:13px 14px;border:1px solid var(--border);border-radius:12px;background:var(--bg-base);">
          <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;flex-wrap:wrap;">
            <strong>Bring Your Own Model (Any Local .gguf File)</strong>
            ${
              state.localModels && state.localModels.running_custom_model_name
                ? `<span class="nav-tag emerald">● Running: ${esc(state.localModels.running_custom_model_name)}</span>`
                : `<span class="nav-tag">100% Offline Metal</span>`
            }
          </div>
          <div style="font-size:12.5px;color:var(--text-secondary);margin-top:4px;">
            Run any local GGUF model on your Mac (fine-tuned, coding, domain-specific, or community-modified) directly inside Vahren's bundled Metal engine with zero Ollama required.
          </div>
          <div style="display:flex;flex-wrap:wrap;gap:8px;margin-top:10px;">
            <button type="button" class="btn btn-gold btn-sm" id="btnSettingsLoadCustomGguf" ${state.busy ? "disabled" : ""}>
              ${state.busy ? "Loading…" : "Load Custom .gguf File…"}
            </button>
            <button type="button" class="btn btn-sm" id="btnScanLocalGgufs" ${state.scanningLocalGgufs ? "disabled" : ""}>
              ${state.scanningLocalGgufs ? "Scanning Mac…" : "Scan Existing Models on This Mac"}
            </button>
            ${
              state.localModels && state.localModels.running_custom_model_name
                ? `<button type="button" class="btn btn-sm" id="btnStopCustomGguf">Stop</button>`
                : ""
            }
          </div>
          ${
            Array.isArray(state.scannedLocalGgufs)
              ? state.scannedLocalGgufs.length === 0
                ? `<div style="font-size:12px;color:var(--text-muted);margin-top:10px;">No existing .gguf files found in LM Studio, Hugging Face cache, or Downloads.</div>`
                : `<div style="display:flex;flex-direction:column;gap:6px;margin-top:10px;">
                    ${state.scannedLocalGgufs
                      .map(
                        (item) => `
                      <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;padding:8px 10px;border-radius:8px;border:1px solid var(--border);background:var(--bg-surface);">
                        <div style="min-width:0;flex:1;">
                          <div style="font-size:12.5px;font-weight:600;color:var(--text-primary);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(item.display_name)}</div>
                          <div style="font-size:11px;color:var(--text-muted);">${esc(item.source_label)} · ${esc(fmtBytes(item.size_bytes))}</div>
                        </div>
                        <button type="button" class="btn btn-primary btn-sm" data-start-scanned-gguf="${esc(item.token)}" ${state.busy ? "disabled" : ""}>Load</button>
                      </div>
                    `
                      )
                      .join("")}
                  </div>`
              : ""
          }
        </div>
        ${modelPickerHtml}
        <button type="button" class="btn btn-sm" id="btnProbeAi">Check for Local AI App (LM Studio / Ollama)</button>
      </div>

      <div class="card">
        <h3>
          Security &amp; Critical Updates (Sparkle)
          ${
            state.updater && state.updater.pending_version
              ? `<span class="nav-tag ${state.updater.pending_is_critical ? "rose" : "gold"}" style="margin-left:6px;">${state.updater.pending_is_critical ? "Critical " : ""}v${esc(state.updater.pending_version)} Ready</span>`
              : state.updater && state.updater.available
                ? `<span class="nav-tag emerald" style="margin-left:6px;">Active · Zero Telemetry</span>`
                : ""
          }
        </h3>
        <p style="margin-bottom:12px;">
          ${esc(
            (state.updater && state.updater.detail) ||
              "Checks a static EdDSA-signed feed at vahren.rall.digital/appcast.xml with zero tracking, zero cookies, and system profiling turned off."
          )}
        </p>
        ${
          state.updater && state.updater.available
            ? `<label style="display:flex;align-items:center;gap:8px;margin:0 0 12px;font-size:13.5px;color:var(--text-primary);cursor:pointer;">
                 <input type="checkbox" id="chkAutoCriticalUpdates" ${state.updater.automatic_checks && state.updater.automatic_downloads ? "checked" : ""} />
                 <span>Automatically check for and install critical security updates</span>
               </label>
               <div style="display:flex;flex-wrap:wrap;align-items:center;gap:10px;">
                 <button type="button" class="btn btn-primary btn-sm" id="btnCheckUpdatesNow">Check for Updates…</button>
                 <span style="font-size:12px;color:var(--text-muted);">
                   EdDSA-verified · Apple-notarized · Profiling off${state.updater.last_check_iso ? ` · Last check: ${esc(state.updater.last_check_iso.slice(0, 16).replace("T", " "))} UTC` : ""}
                 </span>
               </div>`
            : `<p style="margin:0;font-size:12.5px;color:var(--text-muted);">Open the signed <code>Vahren.app</code> bundle to run automatic Sparkle updates.</p>`
        }
      </div>

      <details class="adv-details">
        <summary>Advanced Protection (Home Box Sync, Manual Pairing, Travel Decoy, Proof Mode &amp; Vault Files)</summary>

        <div class="card">
          <h3>Home Box Sync &amp; Off-Device Encrypted Backup <span class="nav-tag" style="margin-left:6px;">Optional · Off by Default</span></h3>
          <p>
            Keep Vahren 100% offline, or connect to your own <strong>Home Box</strong> (<code>vahren-node</code>) or blind relay to sync across Mac &amp; iPhone and store an encrypted backup snapshot. Travel Decoy is structurally barred from syncing.
          </p>
          <div style="display:flex;flex-wrap:wrap;gap:8px;margin-bottom:10px;">
            <input id="syncRelayUrlInput" class="input" type="text" style="flex:1;min-width:240px;"
                   placeholder="http://127.0.0.1:18770 (Home Box URL)"
                   value="${esc(state.syncRelayDraft || (state.syncConfig && state.syncConfig.relay_url) || "")}" />
            <button type="button" class="btn btn-sm" id="btnProbeRelay" ${state.syncBusy ? "disabled" : ""}>Test Connection</button>
          </div>
          ${
            state.syncHealth
              ? `<div class="mono-box" style="margin-bottom:10px;">Connected: <strong>${esc(state.syncHealth.service)} v${esc(state.syncHealth.version)}</strong> · Streams: ${state.syncHealth.streams_count} · Encrypted Frames: ${state.syncHealth.frames_count} · Backups: ${state.syncHealth.backups_count}</div>`
              : ""
          }
          ${
            state.syncConfig
              ? `<div style="font-size:12px;color:var(--text-muted);margin-bottom:10px;">
                   Synced Frames · Vault: ${state.syncConfig.inner_seq} · Shared Folder: ${state.syncConfig.family_seq}
                   ${state.syncConfig.last_backup_utc ? ` · Last Backup: ${esc(state.syncConfig.last_backup_utc)}` : ""}
                   ${state.syncConfig.estate_backup_id_hex ? `<br/>Family Backup ID: <code>${esc(state.syncConfig.estate_backup_id_hex.slice(0, 20))}…</code>` : ""}
                 </div>`
              : ""
          }
          <div style="display:flex;flex-wrap:wrap;gap:10px;">
            <button type="button" class="btn btn-primary btn-sm" id="btnRunLiveSync" ${state.syncBusy ? "disabled" : ""}>${state.syncBusy ? "Syncing…" : "Sync Devices Now"}</button>
            <button type="button" class="btn btn-gold btn-sm" id="btnUploadBackupRelay" ${state.syncBusy ? "disabled" : ""}>Upload Encrypted Backup Snapshot</button>
            <button type="button" class="btn btn-sm" id="btnRefreshSyncConfig">Load Saved Sync Status</button>
          </div>
        </div>

        <div class="card">
          <h3>Two-Half Presence Splitting (Zero Dongle Required)</h3>
          <p>
            Optional extra layer on top of your quantum-resistant Mac vault: keep the second half of chosen notes on your own <code>vahren-node</code> Home Box (over LAN or Tailscale) or local companion, with zero dongle to carry. Toggle off your tunnel or leave home and split notes hold mathematically 0 bits on this Mac alone. Prefer air-gapped hardware? You can still pair a USB folder below.
          </p>
          <div class="mono-box">
            Status: <strong>${
              s.paired_token_dir
                ? s.presence_kind === "remote"
                  ? s.token_dir_connected
                    ? `CONNECTED (Home Box / Companion · ${esc(s.paired_token_dir)})`
                    : `DISCONNECTED (${esc(s.paired_token_dir)} · Sealed entries hidden)`
                  : s.token_dir_connected
                    ? `CONNECTED (USB Folder · ${esc(s.paired_token_dir)})`
                    : `UNPLUGGED (USB Folder · Sealed entries hidden)`
                : "Not paired (Standard Mac encryption active)"
            }</strong> · Sealed entries: ${s.pbee_record_count}
          </div>
          <div style="display:flex;flex-wrap:wrap;gap:10px;align-items:center;margin-bottom:10px;">
            <button type="button" class="btn btn-gold btn-sm" id="btnScanCompanions" ${state.scanningCompanions || state.busy ? "disabled" : ""}>
              ${state.scanningCompanions ? "Scanning Local Wi-Fi…" : "Scan Nearby iPhone / Home Box"}
            </button>
            <span style="font-size:12px;color:var(--ink-soft);">Auto-discovers iPhones running Mac Key (<code>_vahren-pbee._tcp</code>) on the same Wi-Fi.</span>
          </div>
          ${
            state.discoveredCompanions.length
              ? `<div style="display:flex;flex-direction:column;gap:8px;margin-bottom:12px;">
                  ${state.discoveredCompanions
                    .map(
                      (c) => `
                    <div class="mono-box" style="display:flex;align-items:center;justify-content:space-between;gap:10px;margin:0;">
                      <div>
                        <strong>${esc(c.name)}</strong> <span style="opacity:.75;">(${esc(c.service_kind)})</span><br/>
                        <span style="font-size:12px;opacity:.8;">${esc(c.endpoint_url)}${c.reachable ? " · Ready" : " · Responding via Bonjour"}</span>
                      </div>
                      <button type="button" class="btn btn-gold btn-sm" data-pair-companion-url="${esc(c.endpoint_url)}" ${state.busy ? "disabled" : ""}>Pair 1-Click</button>
                    </div>`
                    )
                    .join("")}
                </div>`
              : state.scannedCompanionsOnce && !state.scanningCompanions
                ? `<div class="mono-box" style="margin-bottom:12px;opacity:.85;">No nearby iPhone Mac Key detected yet. Open Vahren on your iPhone, tap <strong>Mac Key -> Activate Mac Presence Key</strong> on the same Wi-Fi, then scan again, or paste its address below.</div>`
                : ""
          }
          <form id="remotePresenceForm" style="display:flex;flex-wrap:wrap;gap:10px;align-items:center;margin-bottom:10px;">
            <input id="remotePresenceUrl" class="input" type="url" placeholder="http://192.168.1.50:18770 (Home Box or Tailscale IP)" value="${esc(s.presence_kind === "remote" ? s.paired_token_dir : state.syncConfig && state.syncConfig.relay_url ? state.syncConfig.relay_url : "")}" style="flex:1;min-width:240px;" required />
            <button type="submit" class="btn btn-gold btn-sm" ${state.busy ? "disabled" : ""}>Pair Home Box / Companion</button>
          </form>
          <div style="display:flex;flex-wrap:wrap;gap:10px;">
            <button type="button" class="btn btn-sm" id="btnPairToken">Or Pair USB Drive / Folder…</button>
            ${s.paired_token_dir ? `<button type="button" class="btn btn-danger btn-sm" id="btnDetachToken">Unpair Presence…</button>` : ""}
          </div>
        </div>

        <div class="card">
          <h3>Travel Decoy Notebook</h3>
          <p>
            Set a separate password that opens a plain everyday notebook (Notes / Packing / Recipes) with zero indication that your private journal exists.
          </p>
          <form id="decoyConfigForm">
            <div class="field">
              <label for="cfgRealPw">Your main password</label>
              <input id="cfgRealPw" class="input" type="password" required />
            </div>
            <div class="field">
              <label for="cfgOldDecoyPw">Existing Travel Decoy password (leave blank if first time)</label>
              <input id="cfgOldDecoyPw" class="input" type="password" />
            </div>
            <div class="field">
              <label for="cfgDecoyPw">New Travel Decoy password</label>
              <input id="cfgDecoyPw" class="input" type="password" required />
            </div>
            <button type="submit" class="btn btn-gold btn-sm" ${state.busy ? "disabled" : ""}>Save Travel Decoy Password</button>
          </form>
        </div>

        <div class="card">
          <h3>Emergency Lockdown &amp; Cryptographic Proof Mode</h3>
          <p>
            <strong>Emergency Lockdown (⌘⇧L):</strong> Immediately locks Vahren <em>and</em> deletes the Touch ID KEK from macOS Data Protection Keychain (<code>SecItemDelete</code>) plus its local wrap so only your memorized password can unlock it.<br/>
            <strong>Proof Mode (⌘I):</strong> Inspect raw encrypted SQLite bucket tags, XChaCha20 nonces, and 512-byte padded ciphertext live inside the editor.
          </p>
          <div style="display:flex;flex-wrap:wrap;gap:10px;">
            <button type="button" class="btn btn-danger btn-sm" id="btnConstitutionalLockdown">Emergency Lockdown Now (⌘⇧L)</button>
            <button type="button" class="btn btn-sm" id="btnToggleProofMode">${isProof ? "Turn Off Proof Mode" : "Turn On Proof Mode (⌘I)"}</button>
          </div>
        </div>

        <div class="card">
          <h3>Crypto-Shredding: Re-Key &amp; Compact Vault</h3>
          <p>
            Deleting a single note removes it logically from SQLite (<code>PRAGMA secure_delete = ON</code>), which does <em>not</em> erase old APFS snapshots or SSD wear-leveled blocks. To crypto-shred deleted items, rotate your vault's cryptographic roots: Vahren generates brand-new keys, re-encrypts only surviving notes into a compacted database, and invalidates old keys. <em>You will need to print a fresh Backup Key and fresh Family Envelopes afterward.</em>
          </p>
          <form id="rekeyVaultForm" style="display:flex;flex-wrap:wrap;gap:10px;align-items:center;">
            <input id="rekeyCurPw" class="input" type="password" placeholder="Current password to confirm Re-Key &amp; Compact" style="flex:1;min-width:240px;" required />
            <button type="submit" class="btn btn-danger btn-sm" ${state.busy ? "disabled" : ""}>Re-Key &amp; Compact Vault</button>
          </form>
        </div>

        <div class="card">
          <h3>Vault File, JSON Export &amp; Local Stats</h3>
          <div class="mono-box">
            Vault File: ${esc(s.db_path)}<br/>
            Cipher: ${esc(s.kdf_summary)}
          </div>
          <div style="display:flex;flex-wrap:wrap;gap:10px;margin-bottom:14px;">
            <button type="button" class="btn btn-sm" id="btnOpenVault">Switch Vault File…</button>
            <button type="button" class="btn btn-sm" id="btnNewVault">Create New Vault File…</button>
            <button type="button" class="btn btn-sm" id="btnExportJson">Export Raw JSON…</button>
            <button type="button" class="btn btn-sm" id="btnOpenSharedRecovery">3-of-5 Shared Recovery Folder…</button>
          </div>
          ${pulseHtml}
        </div>

        <div class="card" style="border-color:rgba(244,63,94,0.4);">
          <h3 style="color:var(--rose);">Danger Zone · Destroy This Vault</h3>
          <p>
            Permanently crypto-shreds all wrapped header keys, deletes the Touch ID KEK from macOS Keychain, wipes <code>vault.db</code> (plus <code>-wal</code> / <code>-shm</code>), and resets Vahren to first launch. <strong>Cannot be undone</strong> unless you saved an external backup.
          </p>
          <button type="button" class="btn btn-danger btn-sm" id="btnDestroyVaultSettings">Destroy This Vault Permanently…</button>
        </div>
      </details>
    </main>
  `;
}

function openModal(modalObj) {
  state.lastFocusEl = document.activeElement;
  state.modal = modalObj;
  renderModal();
}

function closeModal() {
  stopOpticalCamera();
  stopNoteQrTimer();
  state.modal = null;
  renderModal();
  if (state.lastFocusEl && typeof state.lastFocusEl.focus === "function") {
    state.lastFocusEl.focus();
  }
  state.lastFocusEl = null;
}

function openEnvelopeCollector() {
  state.envelopeSlots = [null, null, null];
  openModal({ type: "envelope_collector", error: "" });
}

function renderModal() {
  const root = document.getElementById("modal-root");
  if (!state.modal) {
    root.innerHTML = "";
    return;
  }

  if (state.modal.type === "cmd") {
    const isReal = state.status && state.status.mode === "real";
    const hitsHtml = state.cmdHits
      .map(
        (h) => `
        <button type="button" class="cmd-item" data-jump-chamber="${esc(h.chamber)}" data-jump-id="${esc(h.id)}">
          <div>
            <strong>${esc(h.title)}</strong>
            <small>${esc(chamberDisplayName(h.chamber))} · ${esc(h.snippet || "…")}</small>
          </div>
          <span class="nav-tag">${esc(fmtDate(h.updated_at))}</span>
        </button>
      `
      )
      .join("");

    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:600px;">
          <div class="modal-head">
            <h2 id="modalTitle">Search Notes</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Esc</button>
          </div>
          <input id="cmdInput" class="input" type="search" placeholder="Search all notes &amp; #tags…" value="${esc(state.cmdQuery)}" />
          <div class="cmd-list" id="cmdResults">
            ${hitsHtml || `<div class="empty-state">No matching notes found.</div>`}
          </div>
          ${
            isReal
              ? `<div class="modal-actions">
                   <button type="button" class="btn btn-sm" id="cmdNewEntry">New Note</button>
                   <button type="button" class="btn btn-sm" id="cmdWeekly">Weekly Reflection</button>
                   <button type="button" class="btn btn-sm" id="cmdBackup">Back Up Everything…</button>
                   <button type="button" class="btn btn-sm" id="cmdLock">Lock Journal</button>
                 </div>`
              : ""
          }
        </div>
      </div>
    `;
    const inp = document.getElementById("cmdInput");
    inp?.focus();
    const bindCmdHitClicks = () => {
      document.querySelectorAll("[data-jump-id]").forEach((btn) => {
        btn.addEventListener("click", async () => {
          const ch = btn.getAttribute("data-jump-chamber");
          const id = btn.getAttribute("data-jump-id");
          closeModal();
          await flushSaveSilent();
          if (id && id.startsWith("chat-") && state.status && state.status.mode === "real") {
            state.activeTab = "chat";
            await loadChatThreads({ keepActive: false, autoSelectFirst: false });
            try {
              state.activeChatThread = await invoke("open_chat_thread", { threadId: id });
            } catch {}
            render();
            return;
          }
          state.activeTab = ch;
          if (ch === "family-estate") state.familySubTab = "notes";
          state.listSubView = "active";
          state.selectedId = null;
          await loadActiveChamber();
          await openRecordOnDemand(id, false);
          render();
        });
      });
    };
    inp?.addEventListener("input", async (e) => {
      state.cmdQuery = e.target.value;
      try {
        state.cmdHits = await invoke("search_all_chambers", { query: state.cmdQuery });
        const listEl = document.getElementById("cmdResults");
        if (listEl) {
          listEl.innerHTML =
            state.cmdHits
              .map(
                (h) => `
              <button type="button" class="cmd-item" data-jump-chamber="${esc(h.chamber)}" data-jump-id="${esc(h.id)}">
                <div>
                  <strong>${esc(h.title)}</strong>
                  <small>${esc(h.id && h.id.startsWith("chat-") ? "Private Chat" : chamberDisplayName(h.chamber))} · ${esc(h.id && h.id.startsWith("chat-") ? "Encrypted conversation" : h.snippet || "…")}</small>
                </div>
                <span class="nav-tag">${esc(fmtDate(h.updated_at))}</span>
              </button>
            `
              )
              .join("") || `<div class="empty-state">No matching notes found.</div>`;
          bindCmdHitClicks();
        }
      } catch {}
    });
    bindCmdHitClicks();
    document.getElementById("cmdNewEntry")?.addEventListener("click", async () => {
      closeModal();
      await flushSaveSilent();
      state.activeTab = "inner-hearth";
      state.listSubView = "active";
      startNewDraft();
      render();
      document.getElementById("entryTitle")?.focus();
    });
    document.getElementById("cmdWeekly")?.addEventListener("click", () => {
      closeModal();
      runWeeklyThread();
    });
    document.getElementById("cmdBackup")?.addEventListener("click", () => {
      closeModal();
      runBackupVault();
    });
    document.getElementById("cmdLock")?.addEventListener("click", () => {
      closeModal();
      lockNow("Journal locked.", false);
    });
  } else if (state.modal.type === "weekly") {
    const wt = state.modal.summary;
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox">
          <div class="modal-head">
            <h2 id="modalTitle">${wt ? esc(wt.title) : "Preparing Your Weekly Reflection…"}</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Close</button>
          </div>
          <div class="md-preview" id="weeklyBody">
            ${wt ? renderSafeMarkdown(wt.body) : renderSafeMarkdown(state.streamingText || "Reading your recent notes privately on this computer…")}
          </div>
          <div class="modal-actions">
            ${
              wt
                ? `<button type="button" class="btn btn-gold" id="btnSaveWeekly">Save into My Journal</button>`
                : `<button type="button" class="btn btn-danger" id="btnCancelWeekly">Stop</button>`
            }
          </div>
        </div>
      </div>
    `;
    document.getElementById("btnCancelWeekly")?.addEventListener("click", () => {
      invoke("cancel_local_ai").catch(() => {});
      closeModal();
    });
    document.getElementById("btnSaveWeekly")?.addEventListener("click", async () => {
      try {
        const saved = await invoke("save_entry", {
          chamber: "inner-hearth",
          existingId: null,
          title: wt.title,
          body: wt.body,
          usePbee: false,
          tags: ["weekly"],
          createdAtOverride: null,
        });
        closeModal();
        state.activeTab = "inner-hearth";
        state.selectedId = saved.id;
        await loadActiveChamber();
        showToast("Saved Weekly Reflection into My Journal.", "success");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  } else if (state.modal.type === "mnemonic") {
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:560px;">
          <div class="modal-head">
            <h2 id="modalTitle">Reset Password with Backup Key</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Cancel</button>
          </div>
          <p style="color:var(--text-secondary);font-size:13.5px;">
            Type the 24 words from your printed Personal Backup Key and choose a new password. All your notes stay safe.
          </p>
          <form id="mnemonicForm">
            <div class="field">
              <label for="mnemWords">Your 24 Backup Key words</label>
              <textarea id="mnemWords" class="textarea" style="min-height:110px;font-family:var(--font-mono);font-size:13px;" placeholder="Enter all 24 words separated by spaces…" required></textarea>
            </div>
            <div class="field">
              <label for="mnemNewPw">Choose a new password (6+ characters)</label>
              <input id="mnemNewPw" class="input" type="password" required />
            </div>
            <div class="modal-actions">
              <button type="submit" class="btn btn-gold">Unlock &amp; Set New Password</button>
            </div>
          </form>
        </div>
      </div>
    `;
    document.getElementById("mnemonicForm")?.addEventListener("submit", async (e) => {
      e.preventDefault();
      const mnemonic = document.getElementById("mnemWords").value;
      const newPw = document.getElementById("mnemNewPw").value;
      try {
        await invoke("recover_with_mnemonic", { mnemonic, newPassphrase: newPw });
        closeModal();
        showToast("Welcome back. Your password has been reset cleanly.", "success");
        await refreshStatusAndView();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  } else if (state.modal.type === "split_backup_key") {
    const m = state.modal;
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:580px;border-color:rgba(217,171,84,0.5);">
          <div class="modal-head">
            <h2 id="modalTitle">Save Your Personal Half (2-of-2 Split Key)</h2>
            <span class="nav-tag gold">Zero Apple Keychain</span>
          </div>
          <p style="color:var(--text-secondary);font-size:13.5px;margin-top:0;line-height:1.55;">
            Your <strong>Cloud Half</strong> and offline Trust Card (<code>Vahren-Backup-Key.html</code>) are now saved in <code>iCloud Drive / Vahren/</code>, and Apple iCloud Keychain holds zero keys. Save this <strong>Personal Half</strong> in 1Password, Apple Passwords, or on a printed wallet card. You will need both halves together to restore on a new Mac.
          </p>
          <div class="mono-box" style="font-size:14px;font-weight:700;letter-spacing:0.04em;text-align:center;padding:16px;user-select:all;word-break:break-all;">
            ${esc(m.personalHalfCode)}
          </div>
          <div style="font-size:12px;color:var(--text-muted);margin-bottom:14px;">
            Vault Fingerprint: <code>${esc(m.vaultFingerprint)}</code> · Key ID: <code>${esc(m.keyId)}</code> · 160-bit CSPRNG + 16-bit BLAKE3 checksum
          </div>
          <div style="display:flex;flex-wrap:wrap;gap:8px;margin-bottom:16px;">
            <button type="button" class="btn btn-gold btn-sm" id="btnCopySplitCode">Copy for Password Manager</button>
            <button type="button" class="btn btn-sm" id="btnPrintSplitCode">Print Wallet Card</button>
            <button type="button" class="btn btn-sm" id="btnPreviewTrustCardModal">Preview Trust Card in Safari</button>
          </div>
          <label style="display:flex;align-items:center;gap:8px;margin-bottom:16px;font-size:13px;color:var(--text-primary);cursor:pointer;">
            <input type="checkbox" id="chkSplitSavedConfirm" ${m.confirmed ? "checked" : ""} />
            <span>I saved this Personal Half outside iCloud Drive (it will not be shown again).</span>
          </label>
          <div class="modal-actions">
            <button type="button" class="btn btn-primary" id="btnCloseSplitModal" ${m.confirmed ? "" : "disabled"}>Done</button>
          </div>
        </div>
      </div>
    `;
    document.getElementById("btnCopySplitCode")?.addEventListener("click", () => {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(m.personalHalfCode).then(() => {
          showToast("Copied Personal Half code. Paste it into 1Password or Apple Passwords.", "success");
        });
      }
    });
    document.getElementById("btnPrintSplitCode")?.addEventListener("click", () => window.print());
    document.getElementById("btnPreviewTrustCardModal")?.addEventListener("click", () => {
      invoke("reveal_icloud_backup_card").catch((err) => showToast(String(err), "error"));
    });
    document.getElementById("chkSplitSavedConfirm")?.addEventListener("change", (e) => {
      state.modal.confirmed = Boolean(e.target.checked);
      const doneBtn = document.getElementById("btnCloseSplitModal");
      if (doneBtn) doneBtn.disabled = !state.modal.confirmed;
    });
    document.getElementById("btnCloseSplitModal")?.addEventListener("click", () => {
      if (state.modal && state.modal.confirmed) {
        closeModal();
      }
    });
  } else if (state.modal.type === "destroy_vault") {
    const dbPath = (state.status && state.status.db_path) || "vault.db";
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:520px;border-color:rgba(244,63,94,0.45);">
          <div class="modal-head">
            <h2 id="modalTitle" style="color:var(--rose);">Destroy This Vault Permanently</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Cancel</button>
          </div>
          <p style="color:var(--text-secondary);font-size:13.5px;margin-top:0;">
            This crypto-shreds all wrapped header keys, removes Touch ID Keychain access, and deletes every note, attachment, and Decoy entry in this local vault file (any iCloud Drive or external backup folder is left untouched):
          </p>
          <div class="mono-box">${esc(dbPath)}</div>
          <form id="destroyVaultForm">
            <div class="field">
              <label for="destroyConfirmInput">Type <code>DELETE</code> to confirm permanent erasure</label>
              <input id="destroyConfirmInput" class="input" type="text" autocomplete="off" placeholder="DELETE" required />
            </div>
            ${state.modal.error ? `<div class="auth-error">${esc(state.modal.error)}</div>` : ""}
            <div class="modal-actions">
              <button type="submit" class="btn btn-danger" ${state.busy ? "disabled" : ""}>
                ${state.busy ? "Shredding & erasing…" : "Destroy Vault Permanently"}
              </button>
            </div>
          </form>
        </div>
      </div>
    `;
    document.getElementById("destroyConfirmInput")?.focus();
    document.getElementById("destroyVaultForm")?.addEventListener("submit", async (e) => {
      e.preventDefault();
      const typed = (document.getElementById("destroyConfirmInput")?.value || "").trim();
      if (typed !== "DELETE") {
        state.modal.error = "Type DELETE in all caps to confirm.";
        renderModal();
        return;
      }
      state.busy = true;
      state.modal.error = "";
      renderModal();
      try {
        await invoke("destroy_vault");
        state.busy = false;
        state.onboardingStep = null;
        state.onboardingUsePassword = false;
        state.onboardingPassphrase = null;
        state.onboardingKit = null;
        state.records = [];
        state.trashedRecords = [];
        state.detachedPbee = [];
        state.selectedId = null;
        state.modal = null;
        await refreshStatusAndView();
        showToast("Vault crypto-shredded and deleted. Ready for a fresh start.", "success");
      } catch (err) {
        state.busy = false;
        state.modal.error = String(err);
        renderModal();
      }
    });
  } else if (state.modal.type === "envelope_collector") {
    // 3-Slot Collector Modal: fixes macOS multi-folder Finder picker & supports paper codes!
    const readyCount = state.envelopeSlots.filter(Boolean).length;
    const slotsHtml = state.envelopeSlots
      .map((slot, idx) => {
        if (slot) {
          return `
            <div class="envelope-slot ready">
              <div class="envelope-slot-head" style="margin-bottom:0;">
                <div>
                  <strong>✓ Envelope #${slot.index} Ready</strong>
                  <div style="font-size:12.5px;color:var(--text-secondary);">${esc(slot.label)}</div>
                </div>
                <button type="button" class="btn btn-sm" data-clear-slot="${idx}">Change</button>
              </div>
            </div>
          `;
        }
        return `
          <div class="envelope-slot">
            <div class="envelope-slot-head">
              <strong>Envelope ${idx + 1} of 3</strong>
              <button type="button" class="btn btn-sm btn-primary" data-pick-slot="${idx}">Choose File…</button>
            </div>
            <div class="envelope-code-row">
              <input type="text" class="input" id="paperCodeInput${idx}" placeholder="Or paste/type printed Paper Code (VHRN-…)" style="font-family:var(--font-mono);font-size:12.5px;" />
              <button type="button" class="btn btn-sm" data-apply-code="${idx}">Add Code</button>
            </div>
          </div>
        `;
      })
      .join("");

    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:620px;">
          <div class="modal-head">
            <h2 id="modalTitle">Open Family Folder (3 Envelopes)</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Cancel</button>
          </div>
          <p style="color:var(--text-secondary);font-size:13.5px;margin-top:0;">
            <strong>How to use this:</strong> Any <strong>3 of your 5 printed envelopes</strong> unlock only your <strong>Shared Recovery Folder</strong> without your password. Choose each <code>.vahren-shard</code> file or type the printed <code>VHRN-…</code> Paper Code below. Haven't created envelopes yet? Unlock Vahren and open <em>Settings &rarr; Advanced Protection &rarr; 3-of-5 Shared Recovery Folder</em>.
          </p>
          ${slotsHtml}
          ${state.modal.error ? `<div class="auth-error">${esc(state.modal.error)}</div>` : ""}
          <div class="modal-actions">
            <button type="button" class="btn btn-gold" id="btnRunEnvelopeUnlock" ${readyCount < 3 ? "disabled" : ""}>
              ${readyCount < 3 ? `Add ${3 - readyCount} More Envelope${3 - readyCount === 1 ? "" : "s"}` : "Open Family Folder"}
            </button>
          </div>
        </div>
      </div>
    `;

    const setSlotSafely = (idx, slot) => {
      const dup = state.envelopeSlots.some((s, i) => i !== idx && s && s.index === slot.index);
      if (dup) {
        state.modal.error = `Envelope #${slot.index} is already added. Please pick a different envelope.`;
        renderModal();
        return;
      }
      state.envelopeSlots[idx] = slot;
      state.modal.error = "";
      renderModal();
    };

    document.querySelectorAll("[data-pick-slot]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const idx = Number(btn.getAttribute("data-pick-slot"));
        try {
          const picked = await invoke("pick_single_shard_file");
          if (picked) setSlotSafely(idx, picked);
        } catch (err) {
          state.modal.error = String(err);
          renderModal();
        }
      });
    });

    document.querySelectorAll("[data-apply-code]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const idx = Number(btn.getAttribute("data-apply-code"));
        const code = (document.getElementById(`paperCodeInput${idx}`)?.value || "").trim();
        if (!code) return;
        try {
          const validated = await invoke("validate_paper_envelope_code", { code });
          setSlotSafely(idx, validated);
        } catch (err) {
          state.modal.error = String(err);
          renderModal();
        }
      });
    });

    document.querySelectorAll("[data-clear-slot]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const idx = Number(btn.getAttribute("data-clear-slot"));
        state.envelopeSlots[idx] = null;
        state.modal.error = "";
        renderModal();
      });
    });

    document.getElementById("btnRunEnvelopeUnlock")?.addEventListener("click", async () => {
      const inputs = state.envelopeSlots
        .filter(Boolean)
        .map((s) => ({ kind: s.kind, value: s.value }));
      try {
        const report = await invoke("verify_heir_recovery_inputs", { inputs });
        openModal({ type: "recovery", report, envelopeInputs: inputs });
      } catch (err) {
        state.modal.error = String(err);
        renderModal();
      }
    });
  } else if (state.modal.type === "recovery") {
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
            <strong>Included Family Documents (${rep.recovered_attachments.length}):</strong><br/>
            ${rep.recovered_attachments.map((a) => `${esc(a.filename)} (${esc(fmtBytes(a.size_bytes))})`).join(" · ")}
          </div>`
        : "";

    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox">
          <div class="modal-head">
            <h2 id="modalTitle">Everything works: your recovery folder is ready.</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Close</button>
          </div>
          <div class="card" style="margin-bottom:14px;border-color:rgba(16,185,129,0.4);background:var(--emerald-soft);">
            <strong style="display:block;margin-bottom:4px;">
              Unlocked ${rep.recovered_bequeath_records.length} Family Folder note${rep.recovered_bequeath_records.length === 1 ? "" : "s"} and ${rep.recovered_attachments.length} attached document${rep.recovered_attachments.length === 1 ? "" : "s"}.
            </strong>
            <div style="font-size:13px;color:var(--text-secondary);">
              Private personal journal entries stayed 100% locked and unreadable (${rep.unreadable_private_records_count} protected items).
            </div>
          </div>
          ${attChips}
          ${unlockedCards || `<p style="color:var(--text-muted);">No notes have been added to the Family Folder yet.</p>`}
          <div class="modal-actions">
            <button type="button" class="btn btn-gold" id="btnExportHeirPack">Save Readable Family Binder (HTML + Files)…</button>
          </div>
        </div>
      </div>
    `;
    document.getElementById("btnExportHeirPack")?.addEventListener("click", async () => {
      try {
        const res = await invoke("export_heir_recovery_pack_inputs_dialog", {
          inputs: state.modal.envelopeInputs,
        });
        if (res) {
          showToast(
            `Saved Family Binder (Open-Family-Folder.html + ${res.attachments_written} files) to ${res.output_dir}`,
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
            <h2 id="modalTitle">Delete Note Forever?</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Cancel</button>
          </div>
          <p style="color:var(--text-secondary);">
            <strong>"${esc(state.modal.title)}"</strong> and any attached files will be removed from your vault database. This cannot be undone.
          </p>
          <p style="color:var(--text-muted);font-size:12.5px;margin-top:8px;">
            Note: Single-note deletion is a logical database removal (not physical SSD/APFS erasure). For crypto-shredding against old disk blocks, run <strong>Re-Key &amp; Compact</strong> in <em>Settings &rarr; Advanced Protection</em>.
          </p>
          <div class="modal-actions">
            <button type="button" class="btn btn-danger" id="btnConfirmShred">Delete Forever</button>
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
        showToast("Note permanently deleted.", "info");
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
            <h2 id="modalTitle">Unpair Two-Half Presence?</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Cancel</button>
          </div>
          <p style="color:var(--text-secondary);">
            You currently have <strong>${state.modal.count}</strong> note(s) split across this second-half target.
          </p>
          <div class="modal-actions">
            ${
              state.status && state.status.token_dir_connected
                ? `<button type="button" class="btn btn-primary" id="btnConvertUnpair">Move Back to Regular Storage &amp; Unpair (Recommended)</button>`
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
        showToast("Notes moved back to standard Mac storage and second-half presence unpaired.", "success");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
    document.getElementById("btnForceUnpair")?.addEventListener("click", async () => {
      closeModal();
      try {
        state.status = await invoke("detach_token_dir", { convertToStandardFirst: false });
        showToast("Presence pairing removed.", "info");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  } else if (state.modal.type === "counsel") {
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:540px;">
          <div class="modal-head">
            <h2 id="modalTitle">Share Encrypted Packet with Counsel / Clinician</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Cancel</button>
          </div>
          <p style="font-size:13px;color:var(--text-secondary);margin-top:0;">
            Creates a standalone encrypted <code>.vahren-counsel</code> file containing <strong>"${esc(state.modal.title)}"</strong> and its attachments. Your recipient can open it offline with <code>vahren-cli counsel-open</code>.
          </p>
          <div style="padding:10px 12px;border:1px solid var(--border);border-radius:10px;background:var(--bg-base);font-size:12px;color:var(--text-secondary);margin-bottom:14px;">
            <strong>Legal Reality Notice (post-<em>U.S. v. Heppner</em>):</strong> Software encryption protects this file in transit and storage, but does <em>not</em> by itself create courtroom privilege. Statutory privilege comes strictly from sharing directly with your retained licensed attorney or clinician and communicating the passphrase out-of-band.
          </div>
          <form id="counselExportForm">
            <div class="field">
              <label for="counselRole">Recipient Role</label>
              <select id="counselRole" class="select">
                <option value="attorney">Licensed Legal Counsel (Attorney)</option>
                <option value="clinician">Licensed Therapist / Clinician</option>
                <option value="advisor">Trusted Advisor</option>
              </select>
            </div>
            <div class="field">
              <label for="counselNote">Optional Cover Note</label>
              <input id="counselNote" class="input" type="text" placeholder="e.g., Prepared at your request under our engagement letter" />
            </div>
            <div class="field">
              <label for="counselPass">One-Time Handoff Passphrase (min 8 chars, share by phone or in person)</label>
              <input id="counselPass" class="input" type="password" minlength="8" required />
            </div>
            <div class="modal-actions">
              <button type="submit" class="btn btn-primary">Save .vahren-counsel Packet…</button>
              <button type="button" class="btn" id="btnCancelCounsel">Cancel</button>
            </div>
          </form>
        </div>
      </div>
    `;
    document.getElementById("btnCancelCounsel")?.addEventListener("click", closeModal);
    document.getElementById("counselExportForm")?.addEventListener("submit", async (e) => {
      e.preventDefault();
      const role = document.getElementById("counselRole").value;
      const note = document.getElementById("counselNote").value;
      const pass = document.getElementById("counselPass").value;
      const recId = state.modal.id;
      closeModal();
      try {
        const res = await invoke("export_counsel_handoff_dialog", {
          chamber: state.modal.chamber || state.activeTab,
          recordIds: [recId],
          recipientRole: role,
          senderNote: note,
          handoffPassphrase: pass,
        });
        if (res) {
          showToast(`Encrypted counsel packet saved (BLAKE3: ${res.packet_digest_hex.slice(0, 14)}…).`, "success");
        }
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  } else if (state.modal.type === "chat_pin_notes") {
    const selected = new Set(state.modal.selectedIds || []);
    const items = state.attachableNotes || [];
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:560px;">
          <div class="modal-head">
            <h2 id="modalTitle">Attach Vault Notes &amp; PDFs (In-RAM Only)</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Cancel</button>
          </div>
          <p style="font-size:13px;color:var(--text-secondary);margin-top:0;">
            Selected notes and their attached PDFs are decrypted strictly in volatile RAM during this chat turn. Zero disk index or temp files are ever written.
          </p>
          <div style="max-height:320px;overflow-y:auto;display:flex;flex-direction:column;gap:8px;margin-bottom:14px;">
            ${
              items.length === 0
                ? `<div class="empty-state" style="padding:18px;">No notes in My Vault yet. Add a note or PDF in My Vault first.</div>`
                : items
                    .map(
                      (n) => `
                  <label style="display:flex;align-items:center;gap:10px;padding:10px 12px;border-radius:10px;border:1px solid var(--border);background:var(--bg-base);cursor:pointer;">
                    <input type="checkbox" data-pin-checkbox="${esc(n.id)}" ${selected.has(n.id) ? "checked" : ""} />
                    <div style="flex:1;min-width:0;">
                      <div style="font-weight:600;font-size:13.5px;color:var(--text-primary);">${esc(n.title || "Untitled Note")}</div>
                      <div style="font-size:11.5px;color:var(--text-muted);">${esc(fmtDate(n.updated_at))}${n.attachment_count ? ` · ${n.attachment_count} attachment${n.attachment_count === 1 ? "" : "s"} / PDF` : ""}</div>
                    </div>
                  </label>
                `
                    )
                    .join("")
            }
          </div>
          <div class="modal-actions">
            <button type="button" class="btn btn-primary" id="btnSaveChatPins">Apply Pinned Sources</button>
            <button type="button" class="btn" id="btnClearChatPins">Clear All</button>
          </div>
        </div>
      </div>
    `;
    document.getElementById("btnClearChatPins")?.addEventListener("click", async () => {
      if (!state.activeChatThread) return;
      try {
        state.activeChatThread = await invoke("update_chat_thread_settings", {
          threadId: state.activeChatThread.id,
          title: null,
          useVaultMemory: null,
          pinnedRecordIds: [],
          modelHint: null,
        });
        closeModal();
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
    document.getElementById("btnSaveChatPins")?.addEventListener("click", async () => {
      if (!state.activeChatThread) return;
      const checked = Array.from(document.querySelectorAll("[data-pin-checkbox]:checked")).map((el) =>
        el.getAttribute("data-pin-checkbox")
      );
      try {
        state.activeChatThread = await invoke("update_chat_thread_settings", {
          threadId: state.activeChatThread.id,
          title: null,
          useVaultMemory: null,
          pinnedRecordIds: checked,
          modelHint: null,
        });
        closeModal();
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  } else if (state.modal.type === "privacy_guide") {
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:640px;">
          <div class="modal-head">
            <h2 id="modalTitle">How Your Privacy Works (Plain English)</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Close</button>
          </div>
          <p style="margin:0 0 14px;font-size:13.5px;color:var(--text-secondary);">
            A password alone is a front-door lock where a cloud company still holds a spare key. Here is how Vahren works differently, in four clear rules:
          </p>

          <div style="display:flex;flex-direction:column;gap:10px;">
            <div class="card" style="margin:0;padding:14px 16px;">
              <strong style="display:block;margin-bottom:4px;">1. No Company Holds Your Key</strong>
              <p style="margin:0;font-size:13px;color:var(--text-secondary);">
                Your journal lives encrypted right on this Mac with zero cloud account and zero vendor servers. Because no third party receives a copy, no company breach, buyout, or cloud AI policy change can expose your words. Optional sync is off by default and connects only to your own Home Box or blind relay.
              </p>
            </div>

            <div class="card" style="margin:0;padding:14px 16px;">
              <strong style="display:block;margin-bottom:4px;">2. Touch ID vs. Password vs. Emergency Lockdown</strong>
              <p style="margin:0;font-size:13px;color:var(--text-secondary);">
                Daily unlock takes 1 second with Touch ID (macOS protects a random hardware-gated unlock key, so your raw password is never saved). Traveling? Press <strong>⌘⇧L</strong> for <strong>Emergency Lockdown</strong> to remove the Touch ID key immediately so only your memorized password can open Vahren.
              </p>
            </div>

            <div class="card" style="margin:0;padding:14px 16px;">
              <strong style="display:block;margin-bottom:4px;">3. Zero-Dongle Two-Half Splitting &amp; Travel Decoy</strong>
              <p style="margin:0;font-size:13px;color:var(--text-secondary);">
                Your Mac alone already uses quantum-resistant 256-bit encryption. For an extra mathematical wall, split chosen entries across your Mac and your own Home Box (over private LAN/Tailscale), local companion, or optional USB drive. When disconnected, the Mac alone holds 0 bits of those entries. Traveling? Set a <strong>Travel Decoy</strong> password that opens a realistic everyday notebook with no sign your real vault exists.
              </p>
            </div>

            <div class="card" style="margin:0;padding:14px 16px;">
              <strong style="display:block;margin-bottom:4px;">4. Honest Limits (What No Software Can Do)</strong>
              <p style="margin:0;font-size:13px;color:var(--text-secondary);">
                Pick a real 3- or 4-word passphrase and print your 1-page Backup Key (we cannot email a reset link), keep an encrypted backup off your Mac in case of hardware loss, keep macOS updated, and remember software protects local privacy; only a licensed attorney or clinician creates legal privilege.
              </p>
            </div>
          </div>

          <p style="margin:12px 0 0;font-size:12px;color:var(--text-muted);">
            <strong>100% Open Source (Apache-2.0):</strong> Signed &amp; notarized by Apple with zero cloud servers and zero trackers. Every line of Rust cryptography is public and inspectable.
          </p>
        </div>
      </div>
    `;
  } else if (state.modal.type === "note_optical_qr") {
    const stream = state.modal.stream;
    const len = stream.svg_frames.length;
    const idx = (state.modal.frameIdx || 0) % len;
    const paused = Boolean(state.modal.paused);
    const fps = state.modal.fps || 4;
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:520px;">
          <div class="modal-head">
            <h2 id="modalTitle">Send to Other Device</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Close</button>
          </div>
          <p style="margin:0 0 12px;font-size:13px;color:var(--text-secondary);">
            Point your iPhone camera here (tap <strong>Scan</strong> in My Vault) to open <strong>"${esc(state.modal.title)}"</strong>. No password or Wi-Fi needed.
          </p>
          <div style="display:flex;justify-content:center;margin-bottom:12px;">
            <div id="noteOpticalQrHost" style="width:280px;height:280px;padding:12px;background:#ffffff;border-radius:14px;">
              ${stream.svg_frames[idx]}
            </div>
          </div>
          <div class="mono-box" style="margin-bottom:12px;font-size:12px;text-align:center;">
            <span id="noteOpticalCounter">${stream.part_count <= 1 ? "Ready to scan" : `Part ${(idx % Math.max(1, stream.part_count)) + 1} of ${stream.part_count} · Keep pointing until finished`}</span>
            <span class="proof-only"><br/>Frame ${idx + 1}/${len} · ${stream.total_bytes} B · BLAKE3 ${esc(stream.digest_hex)}</span>
          </div>
          <div style="display:flex;flex-wrap:wrap;gap:8px;justify-content:center;">
            <button type="button" class="btn btn-sm" id="btnNoteQrPause">${paused ? "Resume" : "Pause"}</button>
            <button type="button" class="btn btn-sm" id="btnNoteQrSpeed">${fps === 2 ? "Faster" : "Slower"}</button>
          </div>
        </div>
      </div>
    `;
    document.getElementById("btnNoteQrPause")?.addEventListener("click", () => {
      state.modal.paused = !state.modal.paused;
      if (state.modal.paused) stopNoteQrTimer();
      else startNoteQrTimer();
      renderModal();
    });
    document.getElementById("btnNoteQrSpeed")?.addEventListener("click", () => {
      state.modal.fps = state.modal.fps === 2 ? 4 : 2;
      if (!state.modal.paused) startNoteQrTimer();
      renderModal();
    });
    if (!paused && len > 1) {
      startNoteQrTimer();
    }
  } else if (state.modal.type === "optical_scanner") {
    const waitingBackup = Boolean(state.modal.awaitingBackupPass);
    const resolved = state.modal.resolvedParts || 0;
    const total = state.modal.totalParts || 0;
    const pct = total > 0 ? Math.min(100, Math.round((resolved / total) * 100)) : 0;
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:560px;">
          <div class="modal-head">
            <h2 id="modalTitle">Scan from Other Device</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Close</button>
          </div>
          ${
            waitingBackup
              ? `<div class="card" style="margin:0 0 12px;border-color:rgba(16,185,129,0.45);">
                   <strong style="display:block;margin-bottom:6px;">Whole Vault Scanned</strong>
                   <p style="margin:0 0 10px;font-size:13px;color:var(--text-secondary);">
                     Enter the one-time passphrase you chose on your phone to unlock and import your notes.
                   </p>
                   <form id="opticalBackupPassForm" style="display:flex;flex-wrap:wrap;gap:8px;">
                     <input id="opticalBackupPassInput" class="input" type="password" placeholder="One-time passphrase" style="flex:1;min-width:220px;" required />
                     <button type="submit" class="btn btn-gold btn-sm">Unlock &amp; Import</button>
                   </form>
                 </div>`
              : `<p style="margin:0 0 10px;font-size:13px;color:var(--text-secondary);">
                   Hold your phone's QR screen steadily in front of your Mac camera. Individual notes open automatically with no password.
                 </p>
                 <div style="position:relative;border-radius:14px;overflow:hidden;background:#0a0b0d;margin-bottom:10px;min-height:240px;display:flex;align-items:center;justify-content:center;">
                   <video id="opticalCamVideo" autoplay playsinline muted style="width:100%;max-height:300px;object-fit:cover;display:block;"></video>
                   <canvas id="opticalCamCanvas" width="400" height="300" style="display:none;"></canvas>
                 </div>
                 <div class="mono-box" style="margin-bottom:10px;font-size:12px;">
                   <div id="opticalScanStatus">${esc(state.modal.statusText || "Starting Mac camera…")}</div>
                   <div class="strength-track" style="margin-top:6px;"><div class="strength-fill" id="opticalScanFill" style="width:${pct}%;background:var(--gold);"></div></div>
                 </div>`
          }
          ${state.modal.error ? `<div class="auth-error" id="opticalScanErr">${esc(state.modal.error)}</div>` : `<div class="auth-error" id="opticalScanErr" style="display:none;"></div>`}
          <details class="proof-only" style="margin-top:10px;">
            <summary style="font-size:12.5px;color:var(--text-muted);cursor:pointer;">Paste raw VUR1 frames manually</summary>
            <form id="opticalPasteForm" style="margin-top:8px;">
              <textarea id="opticalPasteInput" class="input" rows="3" placeholder="Paste one or more VUR1/... lines here" style="font-family:var(--font-mono);font-size:11.5px;width:100%;"></textarea>
              <button type="submit" class="btn btn-sm" style="margin-top:6px;">Decode Pasted Frames</button>
            </form>
          </details>
        </div>
      </div>
    `;
    document.getElementById("opticalBackupPassForm")?.addEventListener("submit", async (e) => {
      e.preventDefault();
      const pw = document.getElementById("opticalBackupPassInput")?.value || "";
      if (!pw) return;
      try {
        const importedCount = await invoke("import_completed_optical_backup", { passphrase: pw });
        closeModal();
        await loadActiveChamber();
        render();
        showToast(`Imported ${importedCount} encrypted note(s) via zero-radio Optical QR.`, "success");
      } catch (err) {
        state.modal.error = String(err);
        renderModal();
      }
    });
    document.getElementById("opticalPasteForm")?.addEventListener("submit", async (e) => {
      e.preventDefault();
      const raw = document.getElementById("opticalPasteInput")?.value || "";
      if (!raw.trim()) return;
      try {
        const res = await invoke("scan_optical_text_frame", { frame: raw });
        await handleOpticalScanOutcome(res);
      } catch (err) {
        state.modal.error = String(err);
        renderModal();
      }
    });
    if (!waitingBackup) {
      startOpticalCameraLoop();
    }
  }

  document.getElementById("btnCloseModal")?.addEventListener("click", closeModal);
  document.getElementById("modalBackdrop")?.addEventListener("click", (e) => {
    if (e.target.id === "modalBackdrop") {
      if (state.modal && state.modal.type === "split_backup_key" && !state.modal.confirmed) {
        return;
      }
      closeModal();
    }
  });
  if (state.modal.type !== "cmd" && state.modal.type !== "mnemonic" && state.modal.type !== "envelope_collector") {
    const firstBtn = document.querySelector("#modalBox button");
    if (firstBtn) firstBtn.focus();
  }
}

function bindThemeSwitchEvents() {
  document.querySelectorAll("[data-theme-val]").forEach((btn) => {
    btn.addEventListener("click", () => setTheme(btn.getAttribute("data-theme-val")));
  });
}

function bindAuthEvents() {
  bindThemeSwitchEvents();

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
      label.textContent = "Choose something easy for you to remember";
      return;
    }
    const res = measureStrength(val);
    fill.style.width = `${res.pct}%`;
    fill.style.background = res.color;
    label.textContent = res.label;
  });

  document.getElementById("btnTouchIdUnlock")?.addEventListener("click", async () => {
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("touchid_unlock");
      state.busy = false;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });

  document.getElementById("btnCreateWithTouchId")?.addEventListener("click", async () => {
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("create_sanctuary_with_touchid");
      state.busy = false;
      state.onboardingPassphrase = null;
      state.onboardingKit = null;
      state.onboardingStep = 2;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });

  document.getElementById("btnOpenTouchIdSettings")?.addEventListener("click", async () => {
    try {
      await invoke("open_touchid_settings");
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("btnSwitchToPwCreate")?.addEventListener("click", () => {
    state.authError = "";
    state.onboardingUsePassword = true;
    render();
  });

  document.getElementById("btnSwitchToTouchIdCreate")?.addEventListener("click", () => {
    state.authError = "";
    state.onboardingUsePassword = false;
    render();
  });

  document.getElementById("createForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const realPw = document.getElementById("realPw").value;
    const confirmPw = document.getElementById("realPwConfirm").value;
    const wantTouchId = Boolean(document.getElementById("chkEnableTouchIdCreate")?.checked);
    if (realPw !== confirmPw) {
      state.authError = "Those two passwords didn't match. Please try again.";
      render();
      return;
    }
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("create_sanctuary", {
        realPassphrase: realPw,
        decoyPassphrase: null,
      });
      let enabledNow = false;
      if (wantTouchId) {
        try {
          state.touchId = await invoke("touchid_enable", { passphrase: realPw });
          enabledNow = Boolean(state.touchId && state.touchId.enabled);
        } catch {
          // User may have cancelled Touch ID prompt; they can still enable it on Step 2 or in Settings.
        }
      }
      state.busy = false;
      state.onboardingPassphrase = enabledNow ? null : realPw;
      state.onboardingKit = null;
      state.onboardingStep = 2;
      lastActivityMs = Date.now();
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
  document.getElementById("btnOpenIcloudSettingsAuth")?.addEventListener("click", async () => {
    try {
      await invoke("open_icloud_keychain_settings");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnRestoreKeychainAuth")?.addEventListener("click", async () => {
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("restore_and_unlock_from_icloud_keychain");
      state.busy = false;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
      showToast("Restored & unlocked cleanly with your iCloud Backup Key.", "success");
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("splitRestoreFormAuth")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const code = (document.getElementById("splitCodeInputAuth")?.value || "").trim();
    if (!code) return;
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("restore_and_unlock_from_icloud_split", { personalHalfCode: code });
      state.busy = false;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
      showToast("Restored & unlocked cleanly with your 2-of-2 Split Backup Key.", "success");
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("btnUnlockIcloudKeychainLocked")?.addEventListener("click", async () => {
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("unlock_with_icloud_backup_key", { personalHalfCode: null });
      state.busy = false;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
      showToast("Unlocked with your iCloud Backup Key.", "success");
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("splitUnlockFormLocked")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const code = (document.getElementById("splitCodeInputLocked")?.value || "").trim();
    if (!code) return;
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("unlock_with_icloud_backup_key", { personalHalfCode: code });
      state.busy = false;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
      showToast("Unlocked with your 2-of-2 Split Backup Key.", "success");
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("btnRestoreFromIcloudAuth")?.addEventListener("click", async () => {
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("restore_vault_from_icloud");
      state.busy = false;
      await refreshStatusAndView();
      showToast("Encrypted vault restored locally from iCloud Drive. Unlock with your Backup Password or Backup Key.", "success");
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("btnRestoreFromFolderAuth")?.addEventListener("click", async () => {
    state.authError = "";
    state.busy = true;
    render();
    try {
      const restored = await invoke("restore_vault_from_folder_dialog");
      state.busy = false;
      if (restored) {
        await refreshStatusAndView();
        showToast("Encrypted vault restored locally from folder. Unlock with your Backup Password or Backup Key.", "success");
      } else {
        render();
      }
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("btnHeirRecoveryLocked")?.addEventListener("click", openEnvelopeCollector);
  document.getElementById("btnDestroyVaultLocked")?.addEventListener("click", () => {
    openModal({ type: "destroy_vault", error: "" });
  });
  document.getElementById("btnPrivacyGuideAuth")?.addEventListener("click", () => {
    openModal({ type: "privacy_guide" });
  });
  document.getElementById("btnMnemonicRecover")?.addEventListener("click", () => {
    openModal({ type: "mnemonic" });
  });
}

function bindEntryCardClicks() {
  document.querySelectorAll("[data-entry-id]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.getAttribute("data-entry-id");
      if (id) await openRecordOnDemand(id, false);
    });
  });
  document.querySelectorAll("[data-open-pbee-id]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.getAttribute("data-open-pbee-id");
      if (id) await openRecordOnDemand(id, true);
    });
  });
}

function bindWorkspaceEvents() {
  bindThemeSwitchEvents();
  if (state.activeTab === "chat" && state.status && state.status.mode === "real") {
    bindChatWorkspaceEvents();
  }
  document.getElementById("btnOpenCmdPalette")?.addEventListener("click", openCmdPalette);

  document.getElementById("btnExitProof")?.addEventListener("click", () => {
    state.uiMode = "calm";
    render();
  });

  document.getElementById("btnBannerBackupKey")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.activeTab = "settings";
    try {
      state.inlineRecoveryKit = await invoke("generate_recovery_kit_inline");
      state.status = await invoke("vault_status");
      state.touchId = await invoke("touchid_status");
      state.updater = await invoke("updater_status");
    } catch (err) {
      showToast(String(err), "error");
    }
    render();
  });

  document.getElementById("btnBannerAddPw")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.activeTab = "settings";
    try {
      state.touchId = await invoke("touchid_status");
      state.updater = await invoke("updater_status");
    } catch {}
    render();
    document.getElementById("initBackupPw")?.focus();
  });

  document.getElementById("btnBannerDismiss")?.addEventListener("click", () => {
    state.dismissedBackupBanner = true;
    render();
  });

  document.querySelectorAll("[data-tab]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      await flushSaveSilent();
      state.activeTab = btn.getAttribute("data-tab");
      if (state.activeTab === "family-estate") state.familySubTab = "notes";
      state.listSubView = "active";
      state.selectedId = null;
      state.searchQuery = "";
      state.transientGuide = null;
      if (state.activeTab === "chat") {
        await loadChatThreads({ keepActive: true, autoSelectFirst: true });
        try {
          state.aiStatus = await invoke("probe_local_ai");
          state.localModels = await invoke("local_models_status");
          syncDefaultChatTier();
          state.attachableNotes = await invoke("list_attachable_vault_notes");
        } catch {}
      } else if (isJournalTab(state.activeTab)) {
        await loadActiveChamber();
      } else if (state.activeTab === "settings") {
        try {
          state.touchId = await invoke("touchid_status");
          state.aiStatus = await invoke("probe_local_ai");
          state.localModels = await invoke("local_models_status");
          state.updater = await invoke("updater_status");
          await refreshIcloudProbe();
        } catch {}
      }
      render();
    });
  });

  document.querySelectorAll("[data-family-sub]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      await flushSaveSilent();
      state.familySubTab = btn.getAttribute("data-family-sub");
      if (state.familySubTab === "notes") {
        await loadActiveChamber();
      }
      render();
    });
  });

  document.querySelectorAll("[data-edmode]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.editorMode = btn.getAttribute("data-edmode");
      render();
    });
  });

  // Single Lock button (keeps Touch ID working! Emergency Lockdown lives in Advanced Protection & ⌘⇧L)
  document.getElementById("btnLockSidebar")?.addEventListener("click", () =>
    lockNow("Vault locked.", false)
  );
  document.getElementById("btnConstitutionalLockdown")?.addEventListener("click", () =>
    lockNow("Emergency Lockdown complete: Touch ID removed until you enter your password.", true)
  );
  document.getElementById("btnToggleProofMode")?.addEventListener("click", async () => {
    state.uiMode = state.uiMode === "calm" ? "proof" : "calm";
    if (state.uiMode === "proof") await refreshDiskProof();
    render();
  });

  document.getElementById("btnExportMd")?.addEventListener("click", () => exportVault("markdown"));
  document.getElementById("btnExportJson")?.addEventListener("click", () => exportVault("json"));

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

  document.getElementById("btnWeeklyThread")?.addEventListener("click", runWeeklyThread);

  document.getElementById("searchInput")?.addEventListener("input", (e) => {
    state.searchQuery = e.target.value;
    updateListScrollOnly();
  });

  bindEntryCardClicks();

  document.querySelectorAll("[data-journal-starter]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.getAttribute("data-journal-starter");
      const st = JOURNAL_STARTERS.find((s) => s.id === id);
      if (!st) return;
      state.draftTitle = st.entryTitle;
      state.draftBody = st.body;
      state.draftTags = st.tags;
      scheduleAutoSave();
      render();
      document.getElementById("entryBody")?.focus();
    });
  });

  document.querySelectorAll("[data-template]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const tpl = btn.getAttribute("data-template");
      try {
        const rec = await invoke("create_estate_template", { templateId: tpl });
        state.selectedId = rec.id;
        await loadActiveChamber();
        showToast(`Added "${rec.title}" to your Family Folder.`, "success");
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
  document.getElementById("entryTags")?.addEventListener("input", (e) => {
    state.draftTags = e.target.value;
    scheduleAutoSave();
  });
  document.getElementById("entryDate")?.addEventListener("change", (e) => {
    state.draftDateStr = e.target.value;
    scheduleAutoSave();
  });
  document.getElementById("chkPbee")?.addEventListener("change", (e) => {
    state.draftUsePbee = e.target.checked;
    scheduleAutoSave();
  });
  document.getElementById("lensSelect")?.addEventListener("change", (e) => {
    state.aiLens = e.target.value;
  });

  document.getElementById("btnSaveEntry")?.addEventListener("click", saveActiveEntry);
  document.getElementById("btnTrashEntry")?.addEventListener("click", trashActiveEntry);
  document.getElementById("btnRestoreEntry")?.addEventListener("click", restoreActiveEntry);
  document.getElementById("btnShredEntry")?.addEventListener("click", () => {
    if (!state.selectedId) return;
    openModal({ type: "shred", id: state.selectedId, title: state.draftTitle || "Untitled note" });
  });
  document.getElementById("btnShareCounsel")?.addEventListener("click", () => {
    if (!state.selectedId) return;
    openModal({ type: "counsel", id: state.selectedId, title: state.draftTitle || "Untitled note" });
  });
  document.getElementById("btnNoteOpticalQr")?.addEventListener("click", async () => {
    await flushSaveSilent();
    if (!state.selectedId) return;
    try {
      state.busy = true;
      render();
      const stream = await invoke("generate_note_airgap_qr", {
        chamber: state.activeTab,
        recordId: state.selectedId,
      });
      openModal({
        type: "note_optical_qr",
        title: state.draftTitle || "Untitled note",
        stream,
        frameIdx: 0,
        paused: false,
        fps: 4,
      });
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      state.busy = false;
      render();
    }
  });
  document.getElementById("btnScanOpticalSidebar")?.addEventListener("click", openOpticalScannerModal);
  document.getElementById("btnScanOpticalSettings")?.addEventListener("click", openOpticalScannerModal);
  document.getElementById("memoryDetails")?.addEventListener("toggle", (e) => {
    state.memoryDrawerOpen = e.target.open;
  });
  document.getElementById("btnRefreshMemory")?.addEventListener("click", async () => {
    state.memoryDrawerOpen = true;
    try {
      const [overview, related] = await Promise.all([
        invoke("get_memory_overview"),
        invoke("get_related_memories", {
          targetRecordId: state.selectedId || null,
          queryText: `${state.draftTitle || ""} ${state.draftBody || ""}`,
          queryTags: (state.draftTags || "")
            .split(/[\s,]+/)
            .map((t) => t.trim())
            .filter(Boolean),
        }),
      ]);
      state.memoryOverview = overview;
      state.relatedMemories = related || [];
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.querySelectorAll("[data-open-memory]").forEach((el) => {
    el.addEventListener("click", async () => {
      const targetId = el.getAttribute("data-open-memory");
      if (targetId) await openRecordOnDemand(targetId, false);
    });
  });
  document.getElementById("btnReflect")?.addEventListener("click", reflectActiveEntry);
  document.getElementById("btnCancelAi")?.addEventListener("click", () => {
    invoke("cancel_local_ai").catch(() => {});
  });
  document.getElementById("btnDismissGuide")?.addEventListener("click", () => {
    state.transientGuide = null;
    render();
  });
  document.getElementById("btnFollowUpGuide")?.addEventListener("click", () => {
    if (!state.transientGuide) return;
    const firstPrompt = state.transientGuide.response.split("\n")[0].replace(/^[•\-*\s]+/, "").trim();
    const spacer = state.draftBody.trim() ? "\n\n---\n\n" : "";
    state.draftBody = `${state.draftBody.trimEnd()}${spacer}> ${firstPrompt}\n\n`;
    state.transientGuide = null;
    state.editorMode = "write";
    scheduleAutoSave();
    render();
    const ta = document.getElementById("entryBody");
    if (ta) {
      ta.focus();
      ta.setSelectionRange(ta.value.length, ta.value.length);
    }
  });

  // Voice memo recording (works immediately even on a blank note!)
  document.getElementById("btnStartVoice")?.addEventListener("click", startVoiceRecording);
  document.getElementById("btnStopVoice")?.addEventListener("click", stopVoiceRecording);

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

  // Attachments & offline audio playback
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
        scheduleIcloudSync();
        showToast(`Attached "${meta.filename}" privately.`, "success");
        render();
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.querySelectorAll("[data-play-att]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.getAttribute("data-play-att");
      try {
        const [meta, bytes] = await invoke("read_attachment_bytes", {
          chamber: state.activeTab,
          attachmentId: id,
        });
        revokeAudioBlob();
        const blob = new Blob([new Uint8Array(bytes)], { type: meta.mime_type || "audio/webm" });
        state.activeAudioUrl = URL.createObjectURL(blob);
        state.activeAudioId = id;
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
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
        if (dest) showToast(`Saved copy to ${dest}`, "success");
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
        if (state.activeAudioId === id) revokeAudioBlob();
        await loadRecordSideData();
        showToast("Attachment removed.", "info");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  // Unified 3-level Protection Picker (Everyday / Paired Phone / Offline Phone)
  document.querySelectorAll("[data-prot-level]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      if (!state.status) return;
      const level = btn.getAttribute("data-prot-level");
      state.protectionTab = level;
      const wantIsolation = level === "paired";
      if (Boolean(state.status.high_isolation_mode) !== wantIsolation) {
        try {
          state.busy = true;
          render();
          state.status = await invoke("set_high_isolation_mode", { enabled: wantIsolation });
          state.selectedId = null;
          state.draftTitle = "";
          state.draftBody = "";
          state.memoryOverview = null;
          state.relatedMemories = [];
          showToast(
            wantIsolation
              ? "Paired Phone protection on: 1 note opens at a time."
              : "Switched to Everyday protection.",
            "success"
          );
        } catch (err) {
          showToast(String(err), "error");
        } finally {
          state.busy = false;
        }
      }
      render();
    });
  });

  document.querySelectorAll("[data-move-mode]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.moveVaultMode = btn.getAttribute("data-move-mode") === "camera" ? "camera" : "wifi";
      render();
    });
  });

  document.getElementById("btnScanOpticalProtection")?.addEventListener("click", openOpticalScannerModal);
  document.getElementById("btnGoCameraTransfer")?.addEventListener("click", () => {
    state.moveVaultMode = "camera";
    render();
    document.getElementById("airgapPassInput")?.focus();
  });
  document.getElementById("btnScanCompanionsTop")?.addEventListener("click", async () => {
    try {
      state.scanningCompanions = true;
      render();
      const found = await invoke("discover_presence_companions");
      state.discoveredCompanions = Array.isArray(found) ? found : [];
      state.scannedCompanionsOnce = true;
      if (state.discoveredCompanions.length > 0) {
        showToast(`Found ${state.discoveredCompanions.length} nearby iPhone(s).`, "success");
      } else {
        showToast("No nearby iPhone found on local Wi-Fi.", "info");
      }
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      state.scanningCompanions = false;
      render();
    }
  });
  document.getElementById("btnDetachTokenTop")?.addEventListener("click", async () => {
    const count = state.status ? state.status.pbee_record_count : 0;
    if (count > 0) {
      openModal({ type: "unpair", count });
      return;
    }
    try {
      state.status = await invoke("detach_token_dir", { convertToStandardFirst: false });
      showToast("iPhone unpaired.", "info");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  // Zero-Radio Optical Air-Gap QR Player (VUR1 fountain stream)
  document.getElementById("airgapQrForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const passEl = document.getElementById("airgapPassInput");
    const passphrase = passEl ? passEl.value : "";
    if (!passphrase || passphrase.trim().length < 8) {
      showToast("Enter a backup passphrase of at least 8 characters.", "error");
      return;
    }
    try {
      state.airgapBusy = true;
      render();
      const stream = await invoke("generate_airgap_qr_frames", {
        passphrase,
        extraFountainFrames: 16,
      });
      if (passEl) passEl.value = "";
      state.airgapStream = stream;
      state.airgapFrameIdx = 0;
      state.airgapPaused = false;
      state.airgapFps = 4;
      startAirgapTimer();
      showToast(`Optical QR ready (${stream.svg_frames.length} fountain frames).`, "success");
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      state.airgapBusy = false;
      render();
    }
  });
  document.getElementById("btnAirgapPause")?.addEventListener("click", () => {
    state.airgapPaused = !state.airgapPaused;
    if (state.airgapPaused) {
      stopAirgapTimer();
    } else {
      startAirgapTimer();
    }
    render();
  });
  document.getElementById("btnAirgapSpeed")?.addEventListener("click", () => {
    state.airgapFps = state.airgapFps === 2 ? 4 : 2;
    if (!state.airgapPaused) startAirgapTimer();
    render();
  });
  document.getElementById("btnAirgapStop")?.addEventListener("click", () => {
    stopAirgapTimer();
    state.airgapStream = null;
    state.airgapFrameIdx = 0;
    render();
  });

  // Local Wi-Fi Single-Use Device Transfer (Mac -> iPhone QR)
  document.getElementById("btnStartTransfer")?.addEventListener("click", async () => {
    try {
      state.busy = true;
      state.transferClaimed = false;
      render();
      const offer = await invoke("start_device_transfer");
      state.transferOffer = offer;
      showToast("Single-use transfer QR ready (valid 120 seconds).", "success");
      startTransferPoll();
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      state.busy = false;
      render();
    }
  });
  document.getElementById("btnStopTransfer")?.addEventListener("click", async () => {
    try {
      await invoke("stop_device_transfer");
    } catch {}
    stopTransferPoll();
    state.transferOffer = null;
    render();
  });
  document.getElementById("btnCopyTransferUri")?.addEventListener("click", async () => {
    if (!state.transferOffer) return;
    try {
      await navigator.clipboard.writeText(state.transferOffer.uri);
      showToast("Pairing code copied to clipboard.", "success");
    } catch {
      showToast("Select and copy the pairing code above.", "info");
    }
  });

  // Zero-Dongle Home Box / Companion Presence + Bonjour 1-Click Scan + Optional USB Folder
  document.getElementById("btnScanCompanions")?.addEventListener("click", async () => {
    try {
      state.scanningCompanions = true;
      render();
      const found = await invoke("discover_presence_companions");
      state.discoveredCompanions = Array.isArray(found) ? found : [];
      state.scannedCompanionsOnce = true;
      if (state.discoveredCompanions.length > 0) {
        showToast(`Found ${state.discoveredCompanions.length} nearby Vahren companion(s).`, "success");
      } else {
        showToast("No nearby iPhone Mac Key found on local Wi-Fi.", "info");
      }
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      state.scanningCompanions = false;
      render();
    }
  });
  document.querySelectorAll("[data-pair-companion-url]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const url = btn.getAttribute("data-pair-companion-url");
      if (!url) return;
      try {
        state.busy = true;
        render();
        const updated = await invoke("pair_remote_presence", { endpointUrl: url });
        state.status = updated;
        showToast(`Paired with ${url}.`, "success");
      } catch (err) {
        showToast(String(err), "error");
      } finally {
        state.busy = false;
        render();
      }
    });
  });
  document.getElementById("remotePresenceForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const url = (document.getElementById("remotePresenceUrl")?.value || "").trim();
    if (!url) return;
    try {
      state.busy = true;
      render();
      const updated = await invoke("pair_remote_presence", { endpointUrl: url });
      state.status = updated;
      showToast("Zero-dongle Home Box / Companion presence paired.", "success");
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      state.busy = false;
      render();
    }
  });
  document.getElementById("btnPairToken")?.addEventListener("click", async () => {
    try {
      const updated = await invoke("choose_and_pair_token_dir");
      if (updated) {
        state.status = updated;
        showToast("USB folder paired for two-half splitting.", "success");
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
      showToast("Presence pairing removed.", "info");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  // Family Envelopes
  document.querySelectorAll("[data-guardian-idx]").forEach((inp) => {
    inp.addEventListener("input", (e) => {
      const idx = Number(inp.getAttribute("data-guardian-idx"));
      state.guardianNames[idx] = e.target.value;
    });
  });
  document.getElementById("btnGenerateShards")?.addEventListener("click", async () => {
    try {
      const shards = await invoke("export_heirloom_shards_dialog", {
        guardianNames: state.guardianNames,
      });
      if (shards) {
        state.exportedShards = shards;
        showToast("Created 5 printable Family Envelopes with Paper Codes.", "success");
        render();
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnVerifyRecovery")?.addEventListener("click", openEnvelopeCollector);

  // Local AI check & 1-Click On-Device Model Manager (8-way parallel resumable)
  document.querySelectorAll("[data-download-model]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const modelId = btn.getAttribute("data-download-model");
      startModelDownloadInBackground(modelId, { autoStartOnFinish: false });
    });
  });
  document.querySelectorAll("[data-discard-partial]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const modelId = btn.getAttribute("data-discard-partial");
      if (!modelId) return;
      try {
        state.localModels = await invoke("discard_partial_model_download", { modelId });
        showToast("Discarded paused download chunks.", "info");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });
  document.getElementById("btnScanLocalGgufs")?.addEventListener("click", async () => {
    state.scanningLocalGgufs = true;
    render();
    try {
      state.scannedLocalGgufs = await invoke("scan_existing_local_ggufs_cmd");
    } catch (err) {
      showToast(String(err), "error");
    } finally {
      state.scanningLocalGgufs = false;
      render();
    }
  });
  document.querySelectorAll("[data-start-scanned-gguf]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const token = btn.getAttribute("data-start-scanned-gguf");
      if (!token) return;
      state.busy = true;
      render();
      try {
        state.localModels = await invoke("start_scanned_local_gguf", { token });
        state.aiStatus = await invoke("probe_local_ai");
        state.chatTier = "on_device_silicon";
        state.chatTierManual = true;
        showToast("Loaded existing local GGUF model on Metal (100% offline).", "success");
      } catch (err) {
        showToast(String(err), "error");
      } finally {
        state.busy = false;
        render();
      }
    });
  });
  document.getElementById("btnCancelModelDl")?.addEventListener("click", () => {
    invoke("cancel_model_download").catch(() => {});
  });
  document.querySelectorAll("[data-start-model]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const modelId = btn.getAttribute("data-start-model");
      try {
        showToast("Starting Private On-Device AI…", "info");
        state.localModels = await invoke("start_managed_local_ai", { modelId });
        state.aiStatus = await invoke("probe_local_ai");
        showToast("Private On-Device AI is running offline on your Mac.", "success");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });
  document.getElementById("btnSettingsLoadCustomGguf")?.addEventListener("click", triggerLoadCustomGguf);
  const stopManagedAiHandler = async () => {
    try {
      state.localModels = await invoke("stop_managed_local_ai");
      state.aiStatus = await invoke("probe_local_ai");
      showToast("On-Device AI stopped.", "info");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  };
  document.getElementById("btnStopManagedAi")?.addEventListener("click", stopManagedAiHandler);
  document.getElementById("btnStopCustomGguf")?.addEventListener("click", stopManagedAiHandler);
  document.querySelectorAll("[data-delete-model]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const modelId = btn.getAttribute("data-delete-model");
      try {
        state.localModels = await invoke("delete_on_device_model", { modelId });
        state.aiStatus = await invoke("probe_local_ai");
        showToast("Model removed from disk.", "info");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  document.getElementById("btnProbeAi")?.addEventListener("click", async () => {
    try {
      state.aiStatus = await invoke("probe_local_ai");
      render();
      showToast(
        state.aiStatus.available
          ? `Connected privately to ${state.aiStatus.active_model || "local AI"}.`
          : "Built-in Guided Reflection prompts are active (no separate local AI app running).",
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
      showToast(val ? `Using ${val} for on-device reflections.` : "Model selection set to Automatic.", "success");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  // Backup Key (inline print + file save)
  document.getElementById("btnShowInlineKit")?.addEventListener("click", async () => {
    try {
      state.inlineRecoveryKit = await invoke("generate_recovery_kit_inline");
      state.status = await invoke("vault_status");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnPrintInlineKit")?.addEventListener("click", () => window.print());
  document.getElementById("btnHideInlineKit")?.addEventListener("click", () => {
    state.inlineRecoveryKit = null;
    render();
  });
  document.getElementById("btnGenRecoveryKit")?.addEventListener("click", async () => {
    try {
      const kit = await invoke("generate_recovery_kit_dialog");
      if (kit) {
        state.status = await invoke("vault_status");
        showToast("Backup Key saved. Print it and store it offline in a safe place.", "success");
        render();
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  // Touch ID
  document.getElementById("enableTouchIdForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const pw = document.getElementById("touchIdPw").value;
    try {
      state.touchId = await invoke("touchid_enable", { passphrase: pw });
      showToast("Touch ID turned on.", "success");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnEnableTouchIdUnlocked")?.addEventListener("click", async () => {
    try {
      state.touchId = await invoke("touchid_enable_from_unlocked");
      showToast("Touch ID Quick-Unlock turned on for this Mac.", "success");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnDisableTouchId")?.addEventListener("click", async () => {
    try {
      state.touchId = await invoke("touchid_disable");
      showToast("Touch ID turned off.", "info");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("setInitialPwForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const pw = document.getElementById("initBackupPw").value;
    const confirmPw = document.getElementById("initBackupPwConfirm").value;
    if (pw !== confirmPw) {
      showToast("Those two passwords didn't match.", "error");
      return;
    }
    state.busy = true;
    render();
    try {
      state.status = await invoke("set_initial_passphrase", { newPassphrase: pw });
      state.busy = false;
      showToast("Backup password saved. Touch ID stays active.", "success");
      render();
    } catch (err) {
      state.busy = false;
      showToast(String(err), "error");
      render();
    }
  });

  document.getElementById("btnCheckUpdatesNow")?.addEventListener("click", async () => {
    try {
      await invoke("check_for_updates");
      state.updater = await invoke("updater_status").catch(() => state.updater);
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("chkAutoCriticalUpdates")?.addEventListener("change", async (e) => {
    const enabled = Boolean(e.target.checked);
    try {
      state.updater = await invoke("set_auto_updates", {
        automaticChecks: enabled,
        automaticDownloads: enabled,
      });
      showToast(
        enabled
          ? "Automatic critical security updates turned on."
          : "Automatic update checks turned off (strict offline mode).",
        "success"
      );
      render();
    } catch (err) {
      showToast(String(err), "error");
      render();
    }
  });

  document.getElementById("btnBackupVault")?.addEventListener("click", runBackupVault);

  // iCloud Drive Backup & Multi-Mac E2EE Sync
  document.getElementById("btnIcloudJumpPw")?.addEventListener("click", () => {
    document.getElementById("initBackupPw")?.focus();
    document.getElementById("initBackupPw")?.scrollIntoView({ behavior: "smooth", block: "center" });
  });
  document.getElementById("btnIcloudJumpKit")?.addEventListener("click", async () => {
    try {
      state.inlineRecoveryKit = await invoke("generate_recovery_kit_inline");
      state.status = await invoke("vault_status");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnEnableIcloudDefault")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.icloudSyncBusy = true;
    render();
    try {
      const [status, report] = await invoke("enable_icloud_sync_default");
      state.status = status;
      state.icloudLastReport = report;
      state.icloudSyncBusy = false;
      await refreshIcloudProbe();
      showToast(
        `iCloud Drive backup & Trust Card active (snapshot ${fmtBytes(report.snapshot_bytes || 0)}).`,
        "success"
      );
      render();
    } catch (err) {
      state.icloudSyncBusy = false;
      showToast(String(err), "error");
      render();
    }
  });
  document.getElementById("btnSetupIcloudKeychain")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.icloudSyncBusy = true;
    render();
    try {
      const [status, report] = await invoke("setup_icloud_backup_key_keychain");
      state.status = status;
      state.icloudLastReport = report;
      state.icloudSyncBusy = false;
      await refreshIcloudProbe();
      showToast("iCloud Keychain E2EE Backup Key & Trust Card active.", "success");
      render();
    } catch (err) {
      state.icloudSyncBusy = false;
      showToast(String(err), "error");
      render();
    }
  });
  document.getElementById("btnSetupIcloudSplit")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.icloudSyncBusy = true;
    render();
    try {
      const res = await invoke("setup_icloud_backup_key_split");
      state.status = res.status;
      state.icloudLastReport = res.report;
      state.icloudSyncBusy = false;
      await refreshIcloudProbe();
      openModal({
        type: "split_backup_key",
        personalHalfCode: res.personal_half_code,
        keyId: res.key_id,
        vaultFingerprint: res.vault_fingerprint,
        confirmed: false,
      });
      render();
    } catch (err) {
      state.icloudSyncBusy = false;
      showToast(String(err), "error");
      render();
    }
  });
  document.getElementById("btnRevealIcloudCard")?.addEventListener("click", async () => {
    try {
      await invoke("reveal_icloud_backup_card");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnOpenIcloudSettings")?.addEventListener("click", async () => {
    try {
      await invoke("open_icloud_keychain_settings");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnRevokeIcloudKey")?.addEventListener("click", async () => {
    try {
      state.status = await invoke("revoke_icloud_backup_key");
      await refreshIcloudProbe();
      showToast("Cloud Backup Key removed from iCloud Drive and iCloud Keychain.", "info");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnEnableIcloudCustom")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.icloudSyncBusy = true;
    render();
    try {
      const res = await invoke("enable_icloud_sync_custom_dialog");
      state.icloudSyncBusy = false;
      if (res) {
        const [status, report] = res;
        state.status = status;
        state.icloudLastReport = report;
        showToast(
          `Encrypted folder backup & sync active at ${report.folder_path}.`,
          "success"
        );
      }
      render();
    } catch (err) {
      state.icloudSyncBusy = false;
      showToast(String(err), "error");
      render();
    }
  });
  document.getElementById("btnSyncIcloudNow")?.addEventListener("click", async () => {
    await flushSaveSilent();
    await runBackgroundIcloudSync({ writeSnapshot: true, silent: false, reloadIfPulled: true });
  });
  document.getElementById("btnRevealIcloudFolder")?.addEventListener("click", async () => {
    try {
      await invoke("reveal_icloud_folder");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnDisableIcloudSync")?.addEventListener("click", async () => {
    try {
      state.status = await invoke("disable_icloud_sync");
      state.icloudLastReport = null;
      showToast("Automatic iCloud Drive sync turned off (existing encrypted backup files were kept).", "info");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("idleLockSelect")?.addEventListener("change", async (e) => {
    const mins = Number(e.target.value);
    try {
      state.status = await invoke("set_idle_lock_minutes", { minutes: mins });
      showToast(mins > 0 ? `Auto-lock set to ${mins} minutes.` : "Auto-lock turned off.", "success");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnOpenVault")?.addEventListener("click", () => switchVault(false));
  document.getElementById("btnNewVault")?.addEventListener("click", () => switchVault(true));
  document.getElementById("btnOpenIcloudSettingsAuth")?.addEventListener("click", async () => {
    try {
      await invoke("open_icloud_keychain_settings");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnRestoreKeychainAuth")?.addEventListener("click", async () => {
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("restore_and_unlock_from_icloud_keychain");
      state.busy = false;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
      showToast("Restored & unlocked cleanly with your iCloud Backup Key.", "success");
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("splitRestoreFormAuth")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const code = (document.getElementById("splitCodeInputAuth")?.value || "").trim();
    if (!code) return;
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("restore_and_unlock_from_icloud_split", { personalHalfCode: code });
      state.busy = false;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
      showToast("Restored & unlocked cleanly with your 2-of-2 Split Backup Key.", "success");
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("btnUnlockIcloudKeychainLocked")?.addEventListener("click", async () => {
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("unlock_with_icloud_backup_key", { personalHalfCode: null });
      state.busy = false;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
      showToast("Unlocked with your iCloud Backup Key.", "success");
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("splitUnlockFormLocked")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const code = (document.getElementById("splitCodeInputLocked")?.value || "").trim();
    if (!code) return;
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("unlock_with_icloud_backup_key", { personalHalfCode: code });
      state.busy = false;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
      showToast("Unlocked with your 2-of-2 Split Backup Key.", "success");
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("btnRestoreFromIcloudAuth")?.addEventListener("click", async () => {
    state.authError = "";
    state.busy = true;
    render();
    try {
      await invoke("restore_vault_from_icloud");
      state.busy = false;
      await refreshStatusAndView();
      showToast("Encrypted vault restored locally from iCloud Drive. Unlock with your Backup Password or Backup Key.", "success");
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("btnRestoreFromFolderAuth")?.addEventListener("click", async () => {
    state.authError = "";
    state.busy = true;
    render();
    try {
      const restored = await invoke("restore_vault_from_folder_dialog");
      state.busy = false;
      if (restored) {
        await refreshStatusAndView();
        showToast("Encrypted vault restored locally from folder. Unlock with your Backup Password or Backup Key.", "success");
      } else {
        render();
      }
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });
  document.getElementById("btnOpenSharedRecovery")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.activeTab = "family-estate";
    state.familySubTab = "notes";
    state.listSubView = "active";
    state.selectedId = null;
    await loadActiveChamber();
    render();
  });
  document.getElementById("btnDestroyVaultSettings")?.addEventListener("click", () => {
    openModal({ type: "destroy_vault", error: "" });
  });
  document.getElementById("btnPrivacyGuideSettings")?.addEventListener("click", () => {
    openModal({ type: "privacy_guide" });
  });

  document.getElementById("btnImportVahren")?.addEventListener("click", async () => {
    try {
      const res = await invoke("import_vahren_json_dialog");
      if (res) showToast(`Imported ${res.imported} notes (${res.skipped_duplicates} already existed).`, "success");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnImportMd")?.addEventListener("click", async () => {
    try {
      const res = await invoke("import_markdown_folder_dialog", { chamber: "inner-hearth" });
      if (res) showToast(`Imported ${res.imported} notes into My Journal.`, "success");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnImportChatGpt")?.addEventListener("click", async () => {
    try {
      const res = await invoke("import_chatgpt_dialog");
      if (res) {
        scheduleIcloudSync();
        showToast(`Imported ${res.imported} ChatGPT chats into Private Chat (${res.skipped_duplicates} already existed).`, "success");
      }
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnImportClaude")?.addEventListener("click", async () => {
    try {
      const res = await invoke("import_claude_dialog");
      if (res) {
        scheduleIcloudSync();
        showToast(`Imported ${res.imported} Claude chats into Private Chat (${res.skipped_duplicates} already existed).`, "success");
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
      state.touchId = await invoke("touchid_status").catch(() => state.touchId);
      showToast("Password updated. Your Family Envelopes still work with no changes needed.", "success");
      render();
    } catch (err) {
      state.busy = false;
      showToast(String(err), "error");
      render();
    }
  });

  document.getElementById("syncRelayUrlInput")?.addEventListener("input", (e) => {
    state.syncRelayDraft = e.target.value;
  });
  document.getElementById("btnRefreshSyncConfig")?.addEventListener("click", async () => {
    try {
      state.syncConfig = await invoke("get_sync_config");
      if (state.syncConfig && state.syncConfig.relay_url && !state.syncRelayDraft) {
        state.syncRelayDraft = state.syncConfig.relay_url;
      }
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnProbeRelay")?.addEventListener("click", async () => {
    const url = (document.getElementById("syncRelayUrlInput")?.value || "").trim();
    if (!url) return showToast("Enter a Home Node or blind relay URL first (e.g. http://127.0.0.1:18770).", "error");
    state.syncRelayDraft = url;
    state.syncBusy = true;
    render();
    try {
      state.syncHealth = await invoke("probe_sync_relay", { relayUrl: url });
      state.syncBusy = false;
      showToast(`Connected to ${state.syncHealth.service} v${state.syncHealth.version}.`, "success");
      render();
    } catch (err) {
      state.syncBusy = false;
      state.syncHealth = null;
      showToast(String(err), "error");
      render();
    }
  });
  document.getElementById("btnRunLiveSync")?.addEventListener("click", async () => {
    const url = (document.getElementById("syncRelayUrlInput")?.value || "").trim();
    if (!url) return showToast("Enter a Home Node or blind relay URL first.", "error");
    state.syncRelayDraft = url;
    state.syncBusy = true;
    render();
    try {
      const rep = await invoke("run_live_sync", { relayUrl: url });
      state.syncConfig = await invoke("get_sync_config").catch(() => state.syncConfig);
      state.syncBusy = false;
      showToast(
        `Synced: +${rep.pushed_inner_frames + rep.pushed_family_frames} sent, +${rep.pulled_inner_frames + rep.pulled_family_frames} received${rep.conflict_copies_created ? ` (${rep.conflict_copies_created} conflict copy preserved)` : ""}.`,
        "success"
      );
      render();
    } catch (err) {
      state.syncBusy = false;
      showToast(String(err), "error");
      render();
    }
  });
  document.getElementById("btnUploadBackupRelay")?.addEventListener("click", async () => {
    const url = (document.getElementById("syncRelayUrlInput")?.value || "").trim();
    if (!url) return showToast("Enter a Home Node or blind relay URL first.", "error");
    state.syncRelayDraft = url;
    state.syncBusy = true;
    render();
    try {
      const rec = await invoke("upload_encrypted_backup_to_relay", { relayUrl: url });
      state.syncConfig = await invoke("get_sync_config").catch(() => state.syncConfig);
      state.syncBusy = false;
      showToast(`Encrypted vault snapshot uploaded (${fmtBytes(rec.bytes)}).`, "success");
      render();
    } catch (err) {
      state.syncBusy = false;
      showToast(String(err), "error");
      render();
    }
  });

  document.getElementById("rekeyVaultForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    const cur = document.getElementById("rekeyCurPw").value;
    state.busy = true;
    render();
    try {
      const summary = await invoke("rotate_vault_roots", { currentPassphrase: cur });
      state.busy = false;
      state.status = await invoke("vault_status").catch(() => state.status);
      state.touchId = await invoke("touchid_status").catch(() => state.touchId);
      state.inlineRecoveryKit = null;
      state.exportedShards = [];
      state.syncConfig = null;
      state.diskProof = null;
      state.memoryOverview = null;
      state.relatedMemories = [];
      if (isJournalTab(state.activeTab)) {
        await loadActiveChamber();
      }
      showToast(
        `Re-keyed ${summary.rotated_records} note(s) and ${summary.rotated_attachments} file(s) with fresh roots. Print a fresh Backup Key in Settings.`,
        "success"
      );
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
          ? "Travel Decoy password updated; existing notes kept."
          : "Travel Decoy password saved.",
        "success"
      );
      render();
    } catch (err) {
      state.busy = false;
      showToast(String(err), "error");
      render();
    }
  });

  document.getElementById("btnLoadPulse")?.addEventListener("click", async () => {
    try {
      state.pulse = await invoke("sanctuary_pulse");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnCopyPulse")?.addEventListener("click", () => {
    if (!state.pulse) return;
    const summary = `Vahren v0.2 Local Summary (Zero Content): journal=${state.pulse.hearth_entries}, family=${state.pulse.family_entries}, files=${state.pulse.total_attachments}, active_days_30d=${state.pulse.distinct_active_days_30d}, backup_key=${state.pulse.has_recovery_kit}`;
    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(summary).then(() => showToast("Copied anonymous summary.", "success"));
    }
  });
}

async function openCmdPalette() {
  state.cmdQuery = "";
  try {
    state.cmdHits = await invoke("search_all_chambers", { query: "" });
  } catch {
    state.cmdHits = [];
  }
  openModal({ type: "cmd" });
}

async function runBackupVault() {
  await flushSaveSilent();
  try {
    const res = await invoke("backup_encrypted_vault_dialog");
    if (res) {
      const [path, bytes] = res;
      showToast(`Backup saved (${fmtBytes(bytes)}) to ${path}`, "success");
    }
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function startVoiceRecording() {
  if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
    showToast("Voice recording is unavailable on this system.", "error");
    return;
  }
  // Auto-create a dated note if recording on a blank page (zero friction!)
  if (!state.selectedId && !state.draftTitle.trim() && !state.draftBody.trim()) {
    state.draftTitle = `Voice Note (${fmtShortDay()})`;
    state.dirty = true;
  }
  if (state.dirty || !state.selectedId) {
    const ok = await flushSaveSilent();
    if (!ok || !state.selectedId) return;
  }
  const targetChamber = state.activeTab;
  const targetRecordId = state.selectedId;
  try {
    activeMicStream = await navigator.mediaDevices.getUserMedia({ audio: true });
    recordedChunks = [];
    mediaRecorder = new MediaRecorder(activeMicStream);
    mediaRecorder.ondataavailable = (e) => {
      if (e.data && e.data.size > 0) recordedChunks.push(e.data);
    };
    mediaRecorder.onstop = async () => {
      const chunks = recordedChunks;
      recordedChunks = [];
      const mime = (mediaRecorder && mediaRecorder.mimeType) || "audio/webm";
      if (activeMicStream) {
        activeMicStream.getTracks().forEach((t) => t.stop());
        activeMicStream = null;
      }
      state.recordingVoice = false;
      if (!state.status || !state.status.unlocked || chunks.length === 0) {
        render();
        return;
      }
      const blob = new Blob(chunks, { type: mime });
      const buf = new Uint8Array(await blob.arrayBuffer());
      try {
        const saved = await invoke("save_voice_memo", {
          chamber: targetChamber,
          recordId: targetRecordId,
          audioBytes: Array.from(buf),
          mimeType: mime,
        });
        if (state.activeTab === targetChamber && state.selectedId === targetRecordId) {
          await loadRecordSideData();
          if (saved.transcript && saved.transcript.trim()) {
            const spacer = state.draftBody.trim() ? "\n\n" : "";
            state.draftBody = `${state.draftBody.trimEnd()}${spacer}**Voice Note Transcript:**\n${saved.transcript.trim()}\n`;
            state.dirty = true;
            await flushSaveSilent();
            showToast(`Voice note saved & transcribed offline (${fmtBytes(saved.attachment.size_bytes)}).`, "success");
          } else {
            showToast(`Voice note saved privately (${fmtBytes(saved.attachment.size_bytes)}).`, "success");
          }
          scheduleIcloudSync();
        } else {
          scheduleIcloudSync();
          showToast(`Voice note saved privately to original note (${fmtBytes(saved.attachment.size_bytes)}).`, "success");
        }
      } catch (err) {
        showToast(String(err), "error");
      }
      render();
    };
    mediaRecorder.start();
    state.recordingVoice = true;
    render();
  } catch (err) {
    showToast(`Please allow microphone access in macOS Privacy Settings to record voice notes. (${err})`, "error");
  }
}

function stopVoiceRecording() {
  if (mediaRecorder && mediaRecorder.state !== "inactive") {
    mediaRecorder.stop();
  }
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
  if (icloudSyncTimer) {
    clearTimeout(icloudSyncTimer);
    icloudSyncTimer = null;
  }
  state.icloudSyncBusy = false;
  state.icloudLastReport = null;
  state.busy = true;
  render();
  try {
    const saved = await invoke("save_entry", {
      chamber: state.activeTab,
      existingId: state.selectedId,
      title: state.draftTitle,
      body: state.draftBody,
      usePbee: state.draftUsePbee,
      tags: parseTagsInput(state.draftTags),
      createdAtOverride: dateInputToEpoch(state.draftDateStr),
    });
    state.selectedId = saved.id;
    state.dirty = false;
    state.busy = false;
    await loadActiveChamber();
    state.status = await invoke("vault_status");
    scheduleIcloudSync();
    showToast(
      saved.pbee_sealed ? "Saved with two-half presence protection." : "Saved privately.",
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
    scheduleIcloudSync();
    render();
    showToast("Moved to Trash.", "info", {
      label: "Undo",
      onClick: async () => {
        try {
          await invoke("restore_entry", { chamber, recordId: id });
          state.listSubView = "active";
          state.selectedId = null;
          await loadActiveChamber();
          await openRecordOnDemand(id, false);
          render();
          showToast("Note restored.", "success");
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
    scheduleIcloudSync();
    showToast("Note restored.", "success");
    render();
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function reflectActiveEntry() {
  if (state.dirty || !state.selectedId) {
    const ok = await flushSaveSilent();
    if (!ok || !state.selectedId) return;
  }
  state.isStreamingAi = true;
  state.streamingText = "";
  render();
  try {
    const res = await invoke("reflect_on_entry", {
      chamber: state.activeTab,
      recordId: state.selectedId,
      lens: state.aiLens,
    });
    state.isStreamingAi = false;
    state.streamingText = "";
    if (res.persisted && res.updated_record) {
      state.transientGuide = null;
      await loadActiveChamber();
      loadRecordIntoEditor(res.updated_record);
      showToast("Reflection saved privately.", "success");
    } else if (res.transient_guide) {
      // Warm built-in Guided Reflection (zero error toast)
      state.transientGuide = res.transient_guide;
    }
    render();
  } catch (err) {
    state.isStreamingAi = false;
    state.streamingText = "";
    showToast(String(err), "error");
    render();
  }
}

async function runWeeklyThread() {
  await flushSaveSilent();
  state.streamingText = "";
  openModal({ type: "weekly", summary: null });
  try {
    const summary = await invoke("generate_weekly_thread");
    if (state.modal && state.modal.type === "weekly") {
      state.modal = { type: "weekly", summary };
      renderModal();
    }
  } catch (err) {
    closeModal();
    showToast(String(err), "error");
  }
}

async function exportVault(format) {
  await flushSaveSilent();
  try {
    const summary = await invoke("export_sanctuary_dialog", { format });
    if (summary) {
      showToast(`Saved ${summary.records_exported} notes to ${summary.path}`, "success");
    }
  } catch (err) {
    showToast(String(err), "error");
  }
}

function scrubAllSensitiveUiState() {
  if (autoSaveTimer) {
    clearTimeout(autoSaveTimer);
    autoSaveTimer = null;
  }
  if (icloudSyncTimer) {
    clearTimeout(icloudSyncTimer);
    icloudSyncTimer = null;
  }
  state.icloudSyncBusy = false;
  state.icloudLastReport = null;
  if (mediaRecorder && mediaRecorder.state !== "inactive") {
    try {
      mediaRecorder.onstop = null;
      mediaRecorder.stop();
    } catch {}
  }
  mediaRecorder = null;
  recordedChunks = [];
  if (activeMicStream) {
    activeMicStream.getTracks().forEach((t) => t.stop());
    activeMicStream = null;
  }
  state.recordingVoice = false;
  revokeAudioBlob();

  state.onboardingStep = null;
  state.onboardingPassphrase = null;
  state.onboardingKit = null;
  state.inlineRecoveryKit = null;
  state.records = [];
  state.trashedRecords = [];
  state.detachedPbee = [];
  state.attachments = [];
  state.selectedId = null;
  state.draftTitle = "";
  state.draftBody = "";
  state.draftTags = "";
  state.draftDateStr = "";
  state.dirty = false;
  state.saveStatusText = "";
  state.searchQuery = "";
  state.diskProof = null;
  state.transientGuide = null;
  state.isStreamingAi = false;
  state.streamingText = "";
  state.chatThreads = [];
  state.chatTrashedThreads = [];
  state.activeChatThread = null;
  state.chatSearchQuery = "";
  state.chatPromptDraft = "";
  state.chatStreaming = false;
  state.chatStreamingText = "";
  state.attachableNotes = [];
  state.scannedLocalGgufs = null;
  state.scanningLocalGgufs = false;
  state.chatTierManual = false;
  state.dismissedUpgradeStrip = false;
  state.homeBoxAiStatus = null;
  state.homeBoxProbing = false;
  state.memoryOverview = null;
  state.relatedMemories = [];
  state.memoryDrawerOpen = false;
  state.syncConfig = null;
  state.syncHealth = null;
  state.syncRelayDraft = "";
  state.exportedShards = [];
  state.envelopeSlots = [null, null, null];
  state.cmdQuery = "";
  state.cmdHits = [];
  state.modal = null;
  state.pulse = null;
  state.lastFocusEl = null;
  state.authError = "";
  state.openingRecordId = null;
  stopAirgapTimer();
  stopNoteQrTimer();
  stopOpticalCamera();
  state.airgapStream = null;
  state.airgapFrameIdx = 0;
  state.protectionTab = null;
}

async function switchVault(createNew) {
  await flushSaveSilent();
  try {
    const updated = await invoke("switch_vault_dialog", { createNew });
    if (updated) {
      scrubAllSensitiveUiState();
      state.status = updated;
      state.touchId = await invoke("touchid_status").catch(() => state.touchId);
      showToast("Switched vault file.", "info");
      render();
    }
  } catch (err) {
    showToast(String(err), "error");
  }
}

async function lockNow(reason = "Vault locked.", constitutionalLockdown = false) {
  if (lockInFlight) return;
  lockInFlight = true;
  try {
    if (!constitutionalLockdown) {
      await flushSaveSilent();
      if (state.status && state.status.unlocked && state.status.mode === "real" && state.status.icloud_folder_path) {
        await invoke("sync_icloud_now", { writeSnapshot: true }).catch(() => {});
      }
    }
    scrubAllSensitiveUiState();
    state.status = await invoke("lock_sanctuary", { constitutionalLockdown });
    state.touchId = await invoke("touchid_status").catch(() => state.touchId);
    render();
    showToast(reason, "info");
  } catch (err) {
    state.status = await invoke("vault_status").catch(() => state.status);
    render();
    showToast(String(err), "error");
  } finally {
    lockInFlight = false;
  }
}

// Subscribe to live local AI token streams & 1-click model download progress (in-place DOM update so inputs aren't wiped)
listenEvent("model-download-progress", (ev) => {
  if (!state.downloadingModelId) return;
  state.downloadProgress = ev.payload;
  const formatted = fmtDownloadProgress(ev.payload);
  const fill = document.getElementById("dlProgressFill");
  const label = document.getElementById("dlProgressLabel");
  if (fill && label) {
    fill.style.width = `${ev.payload.pct || 0}%`;
    label.textContent = formatted;
  }
  const auraPill = document.getElementById("auraDownloadPill");
  if (auraPill) {
    auraPill.textContent = `Downloading: ${formatted}`;
  }
});

listenEvent("ai-token", (ev) => {
  if (!state.isStreamingAi) return;
  state.streamingText += String(ev.payload || "");
  const el = document.getElementById("streamingBody");
  if (el) el.textContent = state.streamingText;
});

listenEvent("chat-token", (ev) => {
  if (!state.chatStreaming) return;
  state.chatStreamingText += String(ev.payload || "");
  const el = document.getElementById("chatStreamingBody");
  if (el) el.innerHTML = renderSafeMarkdown(state.chatStreamingText);
  const scroller = document.getElementById("chatMessagesScroll");
  if (scroller) scroller.scrollTop = scroller.scrollHeight;
});

listenEvent("ai-weekly-token", (ev) => {
  if (!state.modal || state.modal.type !== "weekly" || state.modal.summary) return;
  state.streamingText += String(ev.payload || "");
  const el = document.getElementById("weeklyBody");
  if (el) el.innerHTML = renderSafeMarkdown(state.streamingText);
});

["pointerdown", "keydown", "mousemove"].forEach((ev) => {
  window.addEventListener(ev, () => {
    lastActivityMs = Date.now();
  }, { passive: true });
});

setInterval(async () => {
  if (!state.status || !state.status.unlocked) return;
  const mins = state.status.idle_lock_minutes;
  if (mins > 0 && Date.now() - lastActivityMs >= mins * 60_000) {
    await lockNow(`Locked automatically after ${mins} minutes of inactivity.`, false);
    return;
  }
  if (state.status.mode === "real" && state.status.paired_token_dir) {
    try {
      const fresh = await invoke("vault_status");
      if (fresh.token_dir_connected !== state.status.token_dir_connected) {
        state.status = fresh;
        if (isEditingNotesView()) {
          await loadActiveChamber();
        }
        render();
        showToast(
          fresh.token_dir_connected
            ? fresh.presence_kind === "remote"
              ? "Home Box / Companion presence connected."
              : "USB folder connected."
            : fresh.presence_kind === "remote"
              ? "Home Box / Companion offline: split notes hidden."
              : "USB folder unplugged: split notes hidden.",
          fresh.token_dir_connected ? "success" : "info"
        );
      }
    } catch {}
  }
  icloudPollTicks += 1;
  if (
    icloudPollTicks % 10 === 0 &&
    state.status.mode === "real" &&
    state.status.icloud_folder_path &&
    !state.dirty &&
    !state.icloudSyncBusy &&
    document.visibilityState === "visible"
  ) {
    runBackgroundIcloudSync({ writeSnapshot: false, silent: true, reloadIfPulled: true }).catch(() => {});
  }
}, 3000);

document.addEventListener("visibilitychange", () => {
  if (
    document.visibilityState === "hidden" &&
    state.status &&
    state.status.unlocked &&
    state.status.mode === "real" &&
    state.status.high_isolation_mode &&
    ((!state.dirty && state.selectedId) || (!state.chatStreaming && state.activeChatThread))
  ) {
    state.selectedId = null;
    state.draftTitle = "";
    state.draftBody = "";
    state.attachments = [];
    state.diskProof = null;
    if (!state.chatStreaming) state.activeChatThread = null;
    render();
    return;
  }
  if (document.visibilityState === "visible" && state.status && state.status.unlocked) {
    const mins = state.status.idle_lock_minutes;
    if (mins > 0 && Date.now() - lastActivityMs >= mins * 60_000) {
      lockNow("Locked automatically while away.", false);
    }
  }
});

window.addEventListener("blur", () => {
  if (
    state.status &&
    state.status.unlocked &&
    state.status.mode === "real" &&
    state.status.high_isolation_mode &&
    ((!state.dirty && state.selectedId) || (!state.chatStreaming && state.activeChatThread))
  ) {
    state.selectedId = null;
    state.draftTitle = "";
    state.draftBody = "";
    state.attachments = [];
    state.diskProof = null;
    if (!state.chatStreaming) state.activeChatThread = null;
    render();
  }
});

// Keyboard shortcuts: ⌘K (Search), ⌘I (Proof Mode), ⌘⇧L (Emergency Lockdown + Touch ID purge), ⌘S (Save), ⌘N (New), Escape
document.addEventListener("keydown", (e) => {
  if (state.modal) {
    if (e.key === "Escape") {
      e.preventDefault();
      if (state.modal && state.modal.type === "split_backup_key" && !state.modal.confirmed) {
        return;
      }
      closeModal();
      return;
    }
    if (e.key === "Tab") {
      const focusables = Array.from(
        document.querySelectorAll("#modalBox button, #modalBox input, #modalBox textarea, #modalBox select")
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
  if (mod && e.key.toLowerCase() === "k") {
    if (state.status && state.status.unlocked && !state.onboardingStep) {
      e.preventDefault();
      openCmdPalette();
    }
    return;
  }
  if (mod && e.shiftKey && e.key.toLowerCase() === "l") {
    if (state.status && state.status.unlocked) {
      e.preventDefault();
      lockNow("Emergency Lockdown complete: Touch ID removed until you enter your password.", true);
    }
    return;
  }
  if (mod && e.key.toLowerCase() === "i") {
    if (state.status && state.status.unlocked && state.status.mode === "real" && !state.onboardingStep) {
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
    if (state.status && state.status.unlocked && isEditingNotesView()) {
      e.preventDefault();
      saveActiveEntry();
    }
    return;
  }
  if (mod && e.key.toLowerCase() === "n") {
    if (state.status && state.status.unlocked && isEditingNotesView()) {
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

let noteQrTimer = null;
function stopNoteQrTimer() {
  if (noteQrTimer) {
    clearInterval(noteQrTimer);
    noteQrTimer = null;
  }
}
function startNoteQrTimer() {
  stopNoteQrTimer();
  if (!state.modal || state.modal.type !== "note_optical_qr" || state.modal.paused) return;
  const stream = state.modal.stream;
  if (!stream || stream.svg_frames.length <= 1) return;
  const intervalMs = Math.round(1000 / Math.max(1, state.modal.fps || 4));
  noteQrTimer = setInterval(() => {
    if (!state.modal || state.modal.type !== "note_optical_qr" || state.modal.paused) {
      stopNoteQrTimer();
      return;
    }
    const len = state.modal.stream.svg_frames.length;
    state.modal.frameIdx = ((state.modal.frameIdx || 0) + 1) % len;
    const host = document.getElementById("noteOpticalQrHost");
    if (host) host.innerHTML = state.modal.stream.svg_frames[state.modal.frameIdx];
    const counter = document.getElementById("noteOpticalCounter");
    if (counter) {
      const k = Math.max(1, state.modal.stream.part_count || 1);
      counter.textContent = k <= 1 ? "Ready to scan" : `Part ${(state.modal.frameIdx % k) + 1} of ${k} · Keep pointing until finished`;
    }
  }, intervalMs);
}

let opticalCamStream = null;
let opticalCamTimer = null;
let opticalScanBusy = false;

function stopOpticalCamera() {
  if (opticalCamTimer) {
    clearInterval(opticalCamTimer);
    opticalCamTimer = null;
  }
  opticalScanBusy = false;
  if (opticalCamStream) {
    try {
      opticalCamStream.getTracks().forEach((t) => t.stop());
    } catch {}
    opticalCamStream = null;
  }
}

function bytesToBase64(bytes) {
  let bin = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    bin += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
  }
  return btoa(bin);
}

async function openOpticalScannerModal() {
  await flushSaveSilent();
  try {
    await invoke("reset_optical_scanner");
  } catch {}
  openModal({
    type: "optical_scanner",
    statusText: "Requesting Mac camera access…",
    resolvedParts: 0,
    totalParts: 0,
    awaitingBackupPass: false,
    error: "",
  });
}

async function handleOpticalScanOutcome(res) {
  if (!state.modal || state.modal.type !== "optical_scanner") return;
  state.modal.resolvedParts = res.resolved_parts || 0;
  state.modal.totalParts = res.total_parts || 0;
  const statusEl = document.getElementById("opticalScanStatus");
  const fillEl = document.getElementById("opticalScanFill");
  const errEl = document.getElementById("opticalScanErr");

  if (res.error) {
    state.modal.error = res.error;
    if (errEl) {
      errEl.textContent = res.error;
      errEl.style.display = "block";
    }
  } else if (errEl) {
    state.modal.error = "";
    errEl.style.display = "none";
  }

  if (res.imported_note) {
    stopOpticalCamera();
    const rec = res.imported_note;
    closeModal();
    state.activeTab = "inner-hearth";
    state.listSubView = "active";
    await loadActiveChamber();
    loadRecordIntoEditor(rec);
    await loadRecordSideData();
    render();
    showToast(`Received "${rec.title}" via zero-radio Optical QR.`, "success");
    return;
  }

  if (res.is_complete && res.payload_kind === "full_backup") {
    stopOpticalCamera();
    state.modal.awaitingBackupPass = true;
    renderModal();
    return;
  }

  const pct =
    res.total_parts > 0 ? Math.min(100, Math.round((res.resolved_parts / res.total_parts) * 100)) : 0;
  const txt =
    res.total_parts > 0
      ? `Scanning... ${res.resolved_parts} of ${res.total_parts}`
      : "Camera on: hold your phone's QR steadily in front of the lens…";
  state.modal.statusText = txt;
  if (statusEl) statusEl.textContent = txt;
  if (fillEl) fillEl.style.width = `${pct}%`;
}

async function startOpticalCameraLoop() {
  stopOpticalCamera();
  if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
    if (state.modal && state.modal.type === "optical_scanner") {
      state.modal.statusText = "Webcam API unavailable. Paste VUR1 frames below.";
      const el = document.getElementById("opticalScanStatus");
      if (el) el.textContent = state.modal.statusText;
    }
    return;
  }
  try {
    const stream = await navigator.mediaDevices.getUserMedia({
      video: { width: { ideal: 640 }, height: { ideal: 480 } },
      audio: false,
    });
    if (!state.modal || state.modal.type !== "optical_scanner") {
      stream.getTracks().forEach((t) => t.stop());
      return;
    }
    opticalCamStream = stream;
    const video = document.getElementById("opticalCamVideo");
    const canvas = document.getElementById("opticalCamCanvas");
    if (!video || !canvas) return;
    video.srcObject = stream;
    await video.play().catch(() => {});

    state.modal.statusText = "Camera active: hold Cold Phone QR steady inside the frame…";
    const statusEl = document.getElementById("opticalScanStatus");
    if (statusEl) statusEl.textContent = state.modal.statusText;

    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    const luma = new Uint8Array(canvas.width * canvas.height);

    opticalCamTimer = setInterval(async () => {
      if (opticalScanBusy || !opticalCamStream || !state.modal || state.modal.type !== "optical_scanner") {
        return;
      }
      if (video.readyState < 2) return;
      opticalScanBusy = true;
      try {
        ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
        const rgba = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
        for (let i = 0, j = 0; i < luma.length; i++, j += 4) {
          luma[i] = (rgba[j] * 77 + rgba[j + 1] * 150 + rgba[j + 2] * 29) >> 8;
        }
        const lumaB64 = bytesToBase64(luma);
        const res = await invoke("scan_optical_luma_frame", {
          width: canvas.width,
          height: canvas.height,
          lumaB64,
        });
        await handleOpticalScanOutcome(res);
      } catch {
        // Ignore transient decode errors while frame moves
      } finally {
        opticalScanBusy = false;
      }
    }, 260);
  } catch (err) {
    if (state.modal && state.modal.type === "optical_scanner") {
      state.modal.error = `Could not open Mac camera (${err}). Check macOS Camera permissions or paste VUR1 frames below.`;
      renderModal();
    }
  }
}

let airgapTimer = null;
function stopAirgapTimer() {
  if (airgapTimer) {
    clearInterval(airgapTimer);
    airgapTimer = null;
  }
}
function startAirgapTimer() {
  stopAirgapTimer();
  if (!state.airgapStream || state.airgapStream.svg_frames.length <= 1 || state.airgapPaused) {
    return;
  }
  const intervalMs = Math.round(1000 / Math.max(1, state.airgapFps));
  airgapTimer = setInterval(() => {
    if (!state.airgapStream || state.airgapPaused) {
      stopAirgapTimer();
      return;
    }
    const len = state.airgapStream.svg_frames.length;
    state.airgapFrameIdx = (state.airgapFrameIdx + 1) % len;
    const host = document.getElementById("airgapQrHost");
    if (host) {
      host.innerHTML = state.airgapStream.svg_frames[state.airgapFrameIdx];
    }
    const counter = document.getElementById("airgapFrameCounter");
    if (counter) {
      const k = Math.max(1, state.airgapStream.part_count || 1);
      counter.textContent = `Part ${(state.airgapFrameIdx % k) + 1} of ${k} · Keep pointing until finished`;
    }
  }, intervalMs);
}

let transferPollTimer = null;
function stopTransferPoll() {
  if (transferPollTimer) {
    clearInterval(transferPollTimer);
    transferPollTimer = null;
  }
}
function startTransferPoll() {
  stopTransferPoll();
  transferPollTimer = setInterval(async () => {
    try {
      const st = await invoke("device_transfer_status");
      if (st && st.claimed) {
        stopTransferPoll();
        state.transferOffer = null;
        state.transferClaimed = true;
        showToast("iPhone linked cleanly.", "success");
        render();
      } else if (st && !st.active && state.transferOffer) {
        stopTransferPoll();
        state.transferOffer = null;
        render();
      }
    } catch {
      stopTransferPoll();
    }
  }, 1500);
}

window.addEventListener("focus", () => {
  if (state.status && !state.status.initialized && !state.busy) {
    invoke("touchid_status")
      .then((tid) => {
        if (
          !state.touchId ||
          state.touchId.enrolled !== tid.enrolled ||
          state.touchId.user_presence !== tid.user_presence ||
          state.touchId.entitled !== tid.entitled
        ) {
          state.touchId = tid;
          render();
        }
      })
      .catch(() => {});
  }
});

refreshStatusAndView().catch((err) => {
  document.getElementById("app").innerHTML = `<div class="boot-state">Could not open Vahren: ${esc(err)}</div>`;
});
