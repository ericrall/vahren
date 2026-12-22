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

function loadBoolPref(key, fallback = false) {
  try {
    const val = window.localStorage.getItem(key);
    if (val === "1" || val === "true") return true;
    if (val === "0" || val === "false") return false;
  } catch {}
  return fallback;
}

function saveBoolPref(key, value) {
  try {
    window.localStorage.setItem(key, value ? "1" : "0");
  } catch {}
}

function svgIcon(name, size = 16) {
  const paths = {
    shield: `<path d="M12 3l7 3v6c0 5-3.2 8.2-7 9-3.8-.8-7-4-7-9V6l7-3z"/>`,
    chat: `<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>`,
    vault: `<path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H20v20H6.5a2.5 2.5 0 0 1 0-5H20"/>`,
    settings: `<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>`,
    lock: `<rect x="3" y="11" width="18" height="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>`,
    plus: `<path d="M12 5v14M5 12h14"/>`,
    "arrow-up": `<path d="M12 19V5M5 12l7-7 7 7"/>`,
    stop: `<rect x="6" y="6" width="12" height="12" rx="2"/>`,
    more: `<circle cx="5" cy="12" r="1.4"/><circle cx="12" cy="12" r="1.4"/><circle cx="19" cy="12" r="1.4"/>`,
    paperclip: `<path d="M21.44 11.05l-9.19 9.19a6 6 0 0 1-8.49-8.49l9.19-9.19a4 4 0 0 1 5.66 5.66l-9.2 9.19a2 2 0 0 1-2.83-2.83l8.49-8.48"/>`,
    mic: `<path d="M12 1a3 3 0 0 0-3 3v8a3 3 0 0 0 6 0V4a3 3 0 0 0-3-3z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><line x1="12" y1="19" x2="12" y2="23"/><line x1="8" y1="23" x2="16" y2="23"/>`,
    sun: `<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/>`,
    moon: `<path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/>`,
    "chevron-right": `<path d="M9 18l6-6-6-6"/>`,
    "chevron-left": `<path d="M15 18l-6-6 6-6"/>`,
    trash: `<polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6M14 11v6"/><path d="M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/>`,
    check: `<polyline points="20 6 9 17 4 12"/>`,
    search: `<circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>`,
    close: `<line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/>`,
    sidebar: `<rect x="3" y="3" width="18" height="18" rx="2"/><line x1="9" y1="3" x2="9" y2="21"/>`,
    sparkles: `<path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z"/>`,
    tag: `<path d="M20.59 13.41l-7.17 7.17a2 2 0 0 1-2.83 0L2 12V2h10l8.59 8.59a2 2 0 0 1 0 2.82z"/><line x1="7" y1="7" x2="7.01" y2="7"/>`,
    eye: `<path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/>`,
    touchid: `<path d="M12 10a2 2 0 0 0-2 2c0 1.02-.1 2.51-.26 4"/><path d="M14 13.12c0 2.38 0 6.38-1 8.88"/><path d="M17.29 21.02c.12-.6.43-2.3.5-3.02"/><path d="M2 12a10 10 0 0 1 18-6"/><path d="M2 16h.01"/><path d="M21.8 16c.2-2 .131-5.354 0-6"/><path d="M5 19.5C5.5 18 6 15 6 12a6 6 0 0 1 .34-2"/><path d="M8.65 22c.21-.66.45-1.32.57-2"/><path d="M9 6.8a6 6 0 0 1 9 5.2v2"/>`,
    qr: `<rect x="3" y="3" width="7" height="7"/><rect x="14" y="3" width="7" height="7"/><rect x="3" y="14" width="7" height="7"/><path d="M14 14h3v3h-3zM18 18h3v3h-3zM14 19h2"/>`,
    icloud: `<path d="M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9Z"/>`,
    flame: `<path d="M12 2c.5 3-2 4.5-2 7a4 4 0 0 0 8 0c0-2.5-1.5-4-2-5.5C14.5 5 13 6 12 2Z"/><path d="M8.5 14.5A4.5 4.5 0 0 0 12 22a5 5 0 0 0 5-5c0-2.2-1.2-3.8-2-4.8"/>`,
  };
  const body = paths[name] || paths.shield;
  return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${body}</svg>`;
}

function svgVisual(name, { compact = false, caption = "" } = {}) {
  const f = "font-family='var(--font-sans)'";
  const fm = "font-family='var(--font-mono)'";
  const diagrams = {
    "local-ai": `
      <svg viewBox="0 0 460 104" fill="none" aria-hidden="true">
        <rect x="8" y="10" width="298" height="84" rx="12" fill="var(--bg-surface)" stroke="var(--emerald)" stroke-width="1.5"/>
        <text x="22" y="27" ${fm} font-size="9.5" font-weight="600" fill="var(--badge-emerald-text)">INSIDE YOUR MAC (100% OFFLINE)</text>
        <rect x="22" y="38" width="114" height="44" rx="8" fill="var(--bg-elevated)" stroke="var(--border-strong)" stroke-width="1.2"/>
        <text x="79" y="57" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Encrypted Vault</text>
        <text x="79" y="72" text-anchor="middle" ${fm} font-size="8.8" fill="var(--text-secondary)">Private Mac storage</text>
        <path d="M140 60h32" stroke="var(--gold)" stroke-width="1.6" stroke-dasharray="3 3"/>
        <path d="M167 55l6 5-6 5" stroke="var(--gold)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="176" y="38" width="118" height="44" rx="8" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.4"/>
        <text x="235" y="57" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Local Mac AI</text>
        <text x="235" y="72" text-anchor="middle" ${fm} font-size="8.8" fill="var(--badge-gold-text)">Runs on this Mac</text>
        <line x1="330" y1="14" x2="330" y2="90" stroke="var(--rose)" stroke-width="1.6" stroke-dasharray="4 4"/>
        <circle cx="330" cy="52" r="11" fill="var(--bg-base)" stroke="var(--rose)" stroke-width="1.5"/>
        <path d="M326 48l8 8M334 48l-8 8" stroke="var(--rose)" stroke-width="1.6" stroke-linecap="round"/>
        <rect x="354" y="28" width="98" height="48" rx="10" fill="var(--bg-elevated)" stroke="var(--border-strong)" stroke-width="1.2" opacity="0.82"/>
        <text x="403" y="50" text-anchor="middle" ${f} font-size="10.5" font-weight="600" fill="var(--text-secondary)">Cloud Servers</text>
        <text x="403" y="65" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-rose-text)">0 bytes sent</text>
      </svg>`,
    "icloud-e2ee": `
      <svg viewBox="0 0 460 104" fill="none" aria-hidden="true">
        <rect x="10" y="20" width="118" height="64" rx="10" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.4"/>
        <text x="69" y="44" text-anchor="middle" ${f} font-size="11.5" font-weight="600" fill="var(--text-primary)">Your Mac</text>
        <text x="69" y="60" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-emerald-text)">Locked locally</text>
        <text x="69" y="74" text-anchor="middle" ${f} font-size="9" fill="var(--text-secondary)">Before upload</text>
        <path d="M130 52h32" stroke="var(--gold)" stroke-width="1.6"/>
        <path d="M157 47l6 5-6 5" stroke="var(--gold)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="166" y="16" width="128" height="72" rx="12" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.4"/>
        <text x="230" y="38" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">iCloud Drive</text>
        <text x="230" y="54" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-gold-text)">9f3a c1e0 7b84 ...</text>
        <text x="230" y="71" text-anchor="middle" ${f} font-size="9.5" fill="var(--text-secondary)">Unreadable to Apple</text>
        <path d="M296 52h32" stroke="var(--gold)" stroke-width="1.6"/>
        <path d="M323 47l6 5-6 5" stroke="var(--gold)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="332" y="20" width="118" height="64" rx="10" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.4"/>
        <text x="391" y="44" text-anchor="middle" ${f} font-size="11.5" font-weight="600" fill="var(--text-primary)">Your iPhone</text>
        <text x="391" y="60" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-emerald-text)">Unlocks locally</text>
        <text x="391" y="74" text-anchor="middle" ${f} font-size="9" fill="var(--text-secondary)">Only your devices</text>
      </svg>`,
    "split-2of2": `
      <svg viewBox="0 0 460 104" fill="none" aria-hidden="true">
        <rect x="8" y="18" width="136" height="68" rx="10" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.4"/>
        <text x="76" y="41" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">iCloud Half</text>
        <text x="76" y="57" text-anchor="middle" ${f} font-size="9.5" fill="var(--text-secondary)">Stored in iCloud Drive</text>
        <text x="76" y="73" text-anchor="middle" ${fm} font-size="8.8" font-weight="600" fill="var(--badge-rose-text)">Useless alone</text>
        <circle cx="164" cy="52" r="12" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.4"/>
        <text x="164" y="56" text-anchor="middle" ${fm} font-size="13" font-weight="700" fill="var(--badge-gold-text)">+</text>
        <rect x="184" y="18" width="136" height="68" rx="10" fill="var(--bg-surface)" stroke="var(--gold)" stroke-width="1.5"/>
        <text x="252" y="41" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Personal Half</text>
        <text x="252" y="57" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-gold-text)">VHRN-K2-XXXX</text>
        <text x="252" y="73" text-anchor="middle" ${f} font-size="9" fill="var(--text-secondary)">Kept offline by you</text>
        <path d="M324 52h22" stroke="var(--emerald)" stroke-width="1.6"/>
        <path d="M341 47l6 5-6 5" stroke="var(--emerald)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="352" y="22" width="100" height="60" rx="10" fill="var(--emerald-soft)" stroke="var(--emerald)" stroke-width="1.5"/>
        <text x="402" y="49" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Vault Key</text>
        <text x="402" y="65" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-emerald-text)">Unlocks Mac</text>
      </svg>`,
    "prot-everyday": `
      <svg viewBox="0 0 460 100" fill="none" aria-hidden="true">
        <rect x="12" y="16" width="134" height="68" rx="10" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.4"/>
        <text x="79" y="44" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Touch ID / Password</text>
        <text x="79" y="62" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-gold-text)">1-second unlock</text>
        <path d="M150 50h26" stroke="var(--gold)" stroke-width="1.6"/>
        <path d="M171 45l6 5-6 5" stroke="var(--gold)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="180" y="14" width="268" height="72" rx="12" fill="var(--bg-surface)" stroke="var(--emerald)" stroke-width="1.5"/>
        <text x="314" y="38" text-anchor="middle" ${f} font-size="12" font-weight="600" fill="var(--text-primary)">Encrypted Local Vault</text>
        <text x="314" y="56" text-anchor="middle" ${fm} font-size="9.2" font-weight="600" fill="var(--badge-emerald-text)">256-bit post-quantum encryption</text>
        <text x="314" y="72" text-anchor="middle" ${f} font-size="10" fill="var(--text-secondary)">Hidden from Spotlight · Zero cloud accounts</text>
      </svg>`,
    "prot-paired": `
      <svg viewBox="0 0 460 104" fill="none" aria-hidden="true">
        <rect x="10" y="18" width="128" height="68" rx="10" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.4"/>
        <text x="74" y="42" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Half A on Mac</text>
        <text x="74" y="58" text-anchor="middle" ${f} font-size="9.5" fill="var(--text-secondary)">Scrambled share</text>
        <text x="74" y="73" text-anchor="middle" ${fm} font-size="8.8" font-weight="600" fill="var(--badge-rose-text)">Unreadable alone</text>
        <path d="M142 52h34" stroke="var(--gold)" stroke-width="1.6" stroke-dasharray="3 3"/>
        <circle cx="192" cy="52" r="14" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.5"/>
        <text x="192" y="56" text-anchor="middle" ${fm} font-size="13" font-weight="700" fill="var(--badge-gold-text)">+</text>
        <path d="M208 52h34" stroke="var(--gold)" stroke-width="1.6" stroke-dasharray="3 3"/>
        <rect x="244" y="14" width="110" height="76" rx="12" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.5"/>
        <text x="299" y="38" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Half B: iPhone</text>
        <text x="299" y="55" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-gold-text)">1 physical tap</text>
        <text x="299" y="72" text-anchor="middle" ${f} font-size="9.5" fill="var(--text-secondary)">Blocks bulk theft</text>
        <path d="M358 52h18" stroke="var(--emerald)" stroke-width="1.6"/>
        <path d="M371 47l6 5-6 5" stroke="var(--emerald)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="380" y="24" width="70" height="56" rx="10" fill="var(--emerald-soft)" stroke="var(--emerald)" stroke-width="1.4"/>
        <text x="415" y="49" text-anchor="middle" ${f} font-size="10.5" font-weight="600" fill="var(--text-primary)">1 Note</text>
        <text x="415" y="64" text-anchor="middle" ${fm} font-size="8.5" font-weight="600" fill="var(--badge-emerald-text)">Memory only</text>
      </svg>`,
    "prot-offline": `
      <svg viewBox="0 0 460 104" fill="none" aria-hidden="true">
        <rect x="10" y="18" width="126" height="68" rx="10" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.4"/>
        <text x="73" y="40" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Daily Mac</text>
        <rect x="57" y="48" width="32" height="28" rx="4" fill="var(--bg-elevated)" stroke="var(--gold)" stroke-width="1.4"/>
        <rect x="63" y="54" width="7" height="7" fill="var(--gold)"/>
        <rect x="76" y="54" width="7" height="7" fill="var(--gold)"/>
        <rect x="63" y="65" width="7" height="6" fill="var(--gold)"/>
        <rect x="75" y="64" width="8" height="7" fill="var(--text-primary)" opacity="0.5"/>
        <path d="M142 40l156 -12M142 64l156 12" stroke="var(--gold)" stroke-width="1.4" stroke-dasharray="4 4"/>
        <rect x="172" y="34" width="114" height="36" rx="8" fill="var(--bg-surface)" stroke="var(--emerald)" stroke-width="1.3"/>
        <text x="229" y="50" text-anchor="middle" ${fm} font-size="9.2" font-weight="600" fill="var(--badge-emerald-text)">CAMERA QR ONLY</text>
        <text x="229" y="63" text-anchor="middle" ${fm} font-size="8.5" font-weight="600" fill="var(--badge-rose-text)">No Wi-Fi · BT · USB</text>
        <rect x="304" y="14" width="146" height="76" rx="12" fill="var(--emerald-soft)" stroke="var(--emerald)" stroke-width="1.5"/>
        <text x="377" y="40" text-anchor="middle" ${f} font-size="11.5" font-weight="600" fill="var(--text-primary)">Offline iPhone</text>
        <text x="377" y="57" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-emerald-text)">Airplane Mode</text>
        <text x="377" y="73" text-anchor="middle" ${f} font-size="9.5" fill="var(--text-secondary)">Completely offline</text>
      </svg>`,
    "move-wifi": `
      <svg viewBox="0 0 460 96" fill="none" aria-hidden="true">
        <rect x="14" y="18" width="124" height="60" rx="10" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.4"/>
        <text x="76" y="44" text-anchor="middle" ${f} font-size="11.5" font-weight="600" fill="var(--text-primary)">This Mac</text>
        <text x="76" y="61" text-anchor="middle" ${fm} font-size="8.8" font-weight="600" fill="var(--badge-gold-text)">2-min one-time QR</text>
        <path d="M142 48h172" stroke="var(--gold)" stroke-width="1.6"/>
        <path d="M308 43l6 5-6 5" stroke="var(--gold)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="168" y="28" width="120" height="40" rx="8" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.2"/>
        <text x="228" y="45" text-anchor="middle" ${fm} font-size="9.2" font-weight="600" fill="var(--text-primary)">Home Wi-Fi Only</text>
        <text x="228" y="60" text-anchor="middle" ${fm} font-size="8.5" font-weight="600" fill="var(--badge-emerald-text)">Encrypted · No cloud</text>
        <rect x="322" y="18" width="124" height="60" rx="10" fill="var(--bg-surface)" stroke="var(--emerald)" stroke-width="1.4"/>
        <text x="384" y="44" text-anchor="middle" ${f} font-size="11.5" font-weight="600" fill="var(--text-primary)">New Device</text>
        <text x="384" y="61" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-emerald-text)">Scan once &amp; done</text>
      </svg>`,
    "home-box": `
      <svg viewBox="0 0 460 100" fill="none" aria-hidden="true">
        <rect x="8" y="14" width="112" height="32" rx="8" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.3"/>
        <text x="64" y="34" text-anchor="middle" ${f} font-size="10.5" font-weight="600" fill="var(--text-primary)">Your Mac</text>
        <rect x="8" y="54" width="112" height="32" rx="8" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.3"/>
        <text x="64" y="74" text-anchor="middle" ${f} font-size="10.5" font-weight="600" fill="var(--text-primary)">Your iPhone</text>
        <path d="M124 30l48 16M124 70l48 -16" stroke="var(--gold)" stroke-width="1.5"/>
        <rect x="176" y="18" width="140" height="64" rx="10" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.4"/>
        <text x="246" y="41" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Private Home Server</text>
        <text x="246" y="57" text-anchor="middle" ${f} font-size="9.5" font-weight="600" fill="var(--badge-gold-text)">Your spare Mac or PC</text>
        <text x="246" y="71" text-anchor="middle" ${f} font-size="9" fill="var(--text-secondary)">Encrypted sync &amp; backup</text>
        <path d="M320 50h20" stroke="var(--emerald)" stroke-width="1.6"/>
        <path d="M335 45l6 5-6 5" stroke="var(--emerald)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="344" y="18" width="108" height="64" rx="10" fill="var(--emerald-soft)" stroke="var(--emerald)" stroke-width="1.4"/>
        <text x="398" y="45" text-anchor="middle" ${f} font-size="10.8" font-weight="600" fill="var(--text-primary)">Home AI Engine</text>
        <text x="398" y="62" text-anchor="middle" ${f} font-size="9.2" font-weight="600" fill="var(--badge-emerald-text)">Bigger local models</text>
      </svg>`,
    "travel-decoy": `
      <svg viewBox="0 0 260 100" fill="none" aria-hidden="true">
        <rect x="6" y="14" width="90" height="30" rx="7" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.4"/>
        <text x="51" y="33" text-anchor="middle" ${f} font-size="9.5" font-weight="600" fill="var(--text-primary)">Main Password</text>
        <rect x="6" y="56" width="90" height="30" rx="7" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.3"/>
        <text x="51" y="75" text-anchor="middle" ${f} font-size="9.5" font-weight="600" fill="var(--text-secondary)">Decoy Password</text>
        <path d="M98 29h24M98 71h24" stroke="var(--gold)" stroke-width="1.4"/>
        <rect x="124" y="10" width="130" height="80" rx="10" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.4"/>
        <rect x="134" y="18" width="110" height="26" rx="6" fill="var(--emerald-soft)" stroke="var(--emerald)" stroke-width="1.2"/>
        <text x="189" y="35" text-anchor="middle" ${f} font-size="9.5" font-weight="600" fill="var(--text-primary)">Real Vault + AI</text>
        <rect x="134" y="54" width="110" height="26" rx="6" fill="var(--bg-elevated)" stroke="var(--border-strong)" stroke-width="1.2"/>
        <text x="189" y="71" text-anchor="middle" ${f} font-size="9.5" font-weight="600" fill="var(--text-secondary)">Decoy Notebook</text>
      </svg>`,
    "envelopes-3of5": `
      <svg viewBox="0 0 260 100" fill="none" aria-hidden="true">
        <g transform="translate(8,14)">
          <rect x="0" y="0" width="38" height="30" rx="5" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.5"/>
          <path d="M2 3l17 12L36 3" stroke="var(--gold)" stroke-width="1.3"/>
          <text x="19" y="25" text-anchor="middle" ${fm} font-size="8.5" font-weight="700" fill="var(--badge-gold-text)">#1</text>
          <rect x="48" y="0" width="38" height="30" rx="5" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.5"/>
          <path d="M50 3l17 12L84 3" stroke="var(--gold)" stroke-width="1.3"/>
          <text x="67" y="25" text-anchor="middle" ${fm} font-size="8.5" font-weight="700" fill="var(--badge-gold-text)">#2</text>
          <rect x="96" y="0" width="38" height="30" rx="5" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.5"/>
          <path d="M98 3l17 12L132 3" stroke="var(--gold)" stroke-width="1.3"/>
          <text x="115" y="25" text-anchor="middle" ${fm} font-size="8.5" font-weight="700" fill="var(--badge-gold-text)">#3</text>
          <rect x="144" y="0" width="38" height="30" rx="5" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.2" opacity="0.78"/>
          <path d="M146 3l17 12L180 3" stroke="var(--text-secondary)" stroke-width="1.2"/>
          <text x="163" y="25" text-anchor="middle" ${fm} font-size="8.5" fill="var(--text-secondary)">#4</text>
          <rect x="192" y="0" width="38" height="30" rx="5" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.2" opacity="0.78"/>
          <path d="M194 3l17 12L228 3" stroke="var(--text-secondary)" stroke-width="1.2"/>
          <text x="211" y="25" text-anchor="middle" ${fm} font-size="8.5" fill="var(--text-secondary)">#5</text>
        </g>
        <path d="M27 47v8h96v-8M75 47v21" stroke="var(--gold)" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="16" y="68" width="228" height="24" rx="7" fill="var(--emerald-soft)" stroke="var(--emerald)" stroke-width="1.3"/>
        <text x="130" y="84" text-anchor="middle" ${f} font-size="9.5" font-weight="600" fill="var(--text-primary)">Any 3 of 5 Unlock Shared Folder</text>
      </svg>`,
    "rekey-shred": `
      <svg viewBox="0 0 460 94" fill="none" aria-hidden="true">
        <rect x="8" y="18" width="128" height="58" rx="10" fill="var(--bg-surface)" stroke="var(--rose)" stroke-width="1.4" stroke-dasharray="4 3"/>
        <text x="72" y="42" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--badge-rose-text)">Old Vault Key</text>
        <text x="72" y="59" text-anchor="middle" ${f} font-size="9.5" fill="var(--text-secondary)">Erased on refresh</text>
        <path d="M140 47h28" stroke="var(--gold)" stroke-width="1.6"/>
        <path d="M163 42l6 5-6 5" stroke="var(--gold)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="172" y="16" width="132" height="62" rx="10" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.5"/>
        <text x="238" y="42" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Fresh 256-Bit Key</text>
        <text x="238" y="59" text-anchor="middle" ${f} font-size="9.5" font-weight="600" fill="var(--badge-gold-text)">Re-locks active notes</text>
        <path d="M308 47h22" stroke="var(--emerald)" stroke-width="1.6"/>
        <path d="M325 42l6 5-6 5" stroke="var(--emerald)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="334" y="18" width="118" height="58" rx="10" fill="var(--emerald-soft)" stroke="var(--emerald)" stroke-width="1.4"/>
        <text x="393" y="42" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Clean Disk File</text>
        <text x="393" y="59" text-anchor="middle" ${f} font-size="9.5" font-weight="600" fill="var(--badge-emerald-text)">Old data unreadable</text>
      </svg>`,
    "vault-local": `
      <svg viewBox="0 0 460 96" fill="none" aria-hidden="true">
        <rect x="12" y="18" width="126" height="60" rx="10" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.4"/>
        <text x="75" y="44" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Notes, PDFs &amp; Voice</text>
        <text x="75" y="61" text-anchor="middle" ${f} font-size="9.2" fill="var(--text-secondary)">Saved instantly</text>
        <path d="M142 48h26" stroke="var(--gold)" stroke-width="1.6"/>
        <path d="M163 43l6 5-6 5" stroke="var(--gold)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="172" y="16" width="144" height="64" rx="10" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.4"/>
        <text x="244" y="42" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Encrypted on Mac</text>
        <text x="244" y="59" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-gold-text)">Zero cloud · Zero index</text>
        <path d="M320 48h22" stroke="var(--emerald)" stroke-width="1.6"/>
        <path d="M337 43l6 5-6 5" stroke="var(--emerald)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="346" y="18" width="102" height="60" rx="10" fill="var(--emerald-soft)" stroke="var(--emerald)" stroke-width="1.4"/>
        <text x="397" y="44" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Locked Tight</text>
        <text x="397" y="61" text-anchor="middle" ${f} font-size="9.2" font-weight="600" fill="var(--badge-emerald-text)">Only you unlock</text>
      </svg>`,
    "backup-paper-key": `
      <svg viewBox="0 0 460 96" fill="none" aria-hidden="true">
        <rect x="12" y="18" width="130" height="60" rx="10" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.4"/>
        <text x="77" y="44" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">24 Recovery Words</text>
        <text x="77" y="61" text-anchor="middle" ${fm} font-size="9" font-weight="600" fill="var(--badge-gold-text)">1-page printable sheet</text>
        <path d="M146 48h24" stroke="var(--gold)" stroke-width="1.6"/>
        <path d="M165 43l6 5-6 5" stroke="var(--gold)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="174" y="18" width="128" height="60" rx="10" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.4"/>
        <text x="238" y="44" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Keep Offline</text>
        <text x="238" y="61" text-anchor="middle" ${f} font-size="9.2" fill="var(--text-secondary)">Home safe or lockbox</text>
        <path d="M306 48h24" stroke="var(--emerald)" stroke-width="1.6"/>
        <path d="M325 43l6 5-6 5" stroke="var(--emerald)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="334" y="18" width="114" height="60" rx="10" fill="var(--emerald-soft)" stroke="var(--emerald)" stroke-width="1.4"/>
        <text x="391" y="44" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Never Locked Out</text>
        <text x="391" y="61" text-anchor="middle" ${f} font-size="9.2" font-weight="600" fill="var(--badge-emerald-text)">Reset password anytime</text>
      </svg>`,
    "touchid-seal": `
      <svg viewBox="0 0 460 92" fill="none" aria-hidden="true">
        <rect x="12" y="16" width="124" height="60" rx="10" fill="var(--gold-soft)" stroke="var(--gold)" stroke-width="1.4"/>
        <text x="74" y="42" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Your Touch ID</text>
        <text x="74" y="59" text-anchor="middle" ${f} font-size="9.2" font-weight="600" fill="var(--badge-gold-text)">1-second tap</text>
        <path d="M140 46h26" stroke="var(--gold)" stroke-width="1.6"/>
        <path d="M161 41l6 5-6 5" stroke="var(--gold)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="170" y="16" width="144" height="60" rx="10" fill="var(--bg-surface)" stroke="var(--border-strong)" stroke-width="1.4"/>
        <text x="242" y="42" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Mac Hardware Key</text>
        <text x="242" y="59" text-anchor="middle" ${f} font-size="9.2" fill="var(--text-secondary)">Never leaves this Mac</text>
        <path d="M318 46h24" stroke="var(--emerald)" stroke-width="1.6"/>
        <path d="M337 41l6 5-6 5" stroke="var(--emerald)" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>
        <rect x="346" y="16" width="102" height="60" rx="10" fill="var(--emerald-soft)" stroke="var(--emerald)" stroke-width="1.4"/>
        <text x="397" y="42" text-anchor="middle" ${f} font-size="11" font-weight="600" fill="var(--text-primary)">Private Vault</text>
        <text x="397" y="59" text-anchor="middle" ${f} font-size="9.2" font-weight="600" fill="var(--badge-emerald-text)">Unlocks offline</text>
      </svg>`,
  };
  const svg = diagrams[name];
  if (!svg) return "";
  return `
    <div class="feature-visual${compact ? " compact" : ""}">
      ${svg}
      ${caption ? `<div class="feature-visual-caption">${esc(caption)}</div>` : ""}
    </div>
  `;
}

const state = {
  status: null,
  touchId: {
    supported: false,
    enrolled: false,
    locked_out: false,
    user_presence: false,
    entitled: false,
    enabled: false,
    has_passphrase_hint: true,
    detail: "",
  },
  theme: detectInitialTheme(), // "paper" | "dark"
  uiMode: "calm", // "calm" | "proof" (Proof Mode toggled in Settings -> Advanced or ⌘I)
  editorMode: "write", // "write" | "preview"
  activeTab: "chat", // "chat" | "inner-hearth" | "family-estate" | "settings" | decoy tabs
  settingsPage: "main", // "main" | "backup-more" | "ai-models" | "advanced"
  openPopover: null, // null | "chat-plus" | "chat-more" | "vault-plus" | "vault-more" | "auth-restore"
  chatListCollapsed: false,
  chatListSubView: "active", // "active" | "trash"
  noteListCollapsed: false,
  vaultDetailsOpen: false,
  showVaultReflectBar: false,
  showPasswordUnlock: false,
  showPasswordFormInSettings: false,
  chatThreads: [],
  chatTrashedThreads: [],
  activeChatThread: null,
  ephemeralChatMode: false,
  ephemeralMessages: [],
  ephemeralUseMemory: false,
  ephemeralPinnedIds: [],
  localBackupBusy: false,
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
  onboardingStep: null,
  onboardingUsePassword: false, // false -> default to 1-click Touch ID when available
  onboardingPassphrase: null,
  onboardingKit: null,
  onboardingPhoneOffer: null,
  onboardingPhoneExpiresAt: 0,
  onboardingPhoneStatus: "idle", // "idle" | "starting" | "waiting" | "linked" | "error"
  onboardingPhoneError: "",
  onboardingPhoneCompanionName: "",
  reconnectingPhone: false,
  upgradingPendingPbee: false,
  dismissedBackupBanner: loadBoolPref("vahren_dismissed_safety_nudge", false),
  dismissedPhoneBackupGuardrail: loadBoolPref("vahren_dismissed_phone_backup_guardrail", false),
  dismissedLinkIphoneChip: loadBoolPref("vahren_dismissed_link_iphone_chip", false),
  clearOnBlur: loadBoolPref("vahren_clear_on_blur", false),
  notifiedMacLocalQueueThisSession: false,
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
  openingChatId: null,
  showDiagnosticsPanel: false,
  diagnosticsEvents: [],
  diagnosticsReport: "",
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
  authNotice: "",
};

let autoSaveTimer = null;
let icloudSyncTimer = null;
let localBackupTimer = null;
let onboardingPhonePollTimer = null;
let icloudPollTicks = 0;
let lastActivityMs = Date.now();
let mediaRecorder = null;
let recordedChunks = [];
let activeMicStream = null;
let lockInFlight = false;
let sessionEpoch = 0;
let draftRevision = 0;
let saveInFlightPromise = null;
let skipNextChatScrollRestore = false;
let tabSwitchSeq = 0;

function isPhoneProtectionActive(s = state.status) {
  return Boolean(
    s &&
      s.mode === "real" &&
      s.paired_token_dir &&
      (s.default_pbee_split || s.high_isolation_mode)
  );
}

// Primary navigation: Chat and Vault at top; Settings & Lock anchored cleanly at bottom.
const REAL_TABS = [
  { id: "chat", calm: "Chat", proof: "Private AI Chat", icon: "chat" },
  { id: "inner-hearth", calm: "Vault", proof: "Inner Hearth", icon: "vault" },
];

const CHAT_STARTERS = [
  {
    title: "Think through a decision",
    prompt: "Help me think through an important decision objectively. Ask me 3 sharp clarifying questions first before suggesting options.",
  },
  {
    title: "Prep for an appointment",
    prompt: "Help me organize a clear timeline of facts and focused questions to bring to my upcoming doctor or attorney appointment.",
  },
  {
    title: "Draft a private note",
    prompt: "Help me turn my rough notes into a clear, structured one-page brief.",
  },
];

function computeJourney(input = null) {
  const s = (input && input.status) || state.status || {};
  const lm = (input && input.localModels) || state.localModels || {};
  const chatThreads = (input && input.chatThreads) || state.chatThreads || [];
  const records = (input && input.records) || state.records || [];
  const attachableNotes = (input && input.attachableNotes) || state.attachableNotes || [];
  const trashedRecords = (input && input.trashedRecords) || state.trashedRecords || [];
  const detachedPbee = (input && input.detachedPbee) || state.detachedPbee || [];
  const syncConfig = (input && input.syncConfig) || state.syncConfig || null;
  const syncRelayDraft = input ? input.syncRelayDraft || "" : state.syncRelayDraft || "";
  const protectionTab = input ? input.protectionTab : state.protectionTab;
  const dismissedBackupBanner = input ? Boolean(input.dismissedBackupBanner) : Boolean(state.dismissedBackupBanner);
  const chatListCollapsed = input ? Boolean(input.chatListCollapsed) : Boolean(state.chatListCollapsed);
  const noteListCollapsed = input ? Boolean(input.noteListCollapsed) : Boolean(state.noteListCollapsed);
  const searchQuery = input ? input.searchQuery || "" : state.searchQuery || "";
  const listSubView = input ? input.listSubView || "active" : state.listSubView || "active";

  const chatCount = chatThreads.length;
  const totalChatMsgs = chatThreads.reduce((acc, t) => acc + (t.message_count || 0), 0);
  const noteCount = Math.max(records.length, attachableNotes.length);
  const trashCount = trashedRecords.length;
  const hasAnyContent = chatCount > 0 || noteCount > 0;
  const hasBackup = Boolean(s.icloud_folder_path || s.local_backup_dir || s.has_recovery_kit || s.has_passphrase);
  const hasHomeBox = Boolean((syncConfig && syncConfig.relay_url) || syncRelayDraft);
  const hasInstalledGguf = Boolean(
    (lm.models || []).some((m) => m.kind === "chat_llm" && m.installed) || lm.running_custom_model_name
  );
  const hasHighSecurity = Boolean(s.high_isolation_mode || s.paired_token_dir || protectionTab === "offline");
  const vaultAiUnlocked = noteCount > 0;
  const showSafetyNudge = Boolean(s.mode === "real" && hasAnyContent && !hasBackup && !dismissedBackupBanner);
  const showThreadList = chatCount > 0 && !chatListCollapsed;
  const showNoteList = (noteCount > 0 || detachedPbee.length > 0 || trashCount > 0) && !noteListCollapsed;
  const showNoteSearch = noteCount >= 3 || Boolean(searchQuery);
  const showTrashTab = trashCount > 0 || listSubView === "trash";
  const showGlobalSearch = chatCount + noteCount >= 3;
  const showModelUpgradeHint = totalChatMsgs >= 6 && !hasInstalledGguf;

  let stage = 1;
  if (!s.initialized) stage = 0;
  else if (!hasAnyContent) stage = 1;
  else if (!hasBackup) stage = 3;
  else if (!vaultAiUnlocked) stage = 2;
  else stage = 4;

  return {
    stage,
    chatCount,
    totalChatMsgs,
    noteCount,
    trashCount,
    hasAnyContent,
    hasBackup,
    hasHomeBox,
    hasInstalledGguf,
    hasHighSecurity,
    vaultAiUnlocked,
    showSafetyNudge,
    showThreadList,
    showNoteList,
    showNoteSearch,
    showTrashTab,
    showGlobalSearch,
    showModelUpgradeHint,
  };
}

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
  const num = Number(n);
  if (!Number.isFinite(num) || num < 0) return "0 B";
  if (num < 1024) return `${Math.round(num)} B`;
  if (num < 1024 * 1024) return `${(num / 1024).toFixed(1)} KB`;
  if (num < 1024 * 1024 * 1024) return `${(num / (1024 * 1024)).toFixed(1)} MB`;
  return `${(num / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function fmtEta(secs) {
  if (secs == null || !Number.isFinite(secs) || secs <= 0) return "";
  if (secs < 60) return `~${Math.round(secs)}s left`;
  const m = Math.floor(secs / 60);
  const s = Math.round(secs % 60);
  return `~${m}m ${s}s left`;
}

function fmtLocalTimestamp(utcStr) {
  if (!utcStr) return "";
  const iso = utcStr.includes("T") ? (utcStr.endsWith("Z") || /[+-]\d\d:?\d\d$/.test(utcStr) ? utcStr : `${utcStr}Z`) : utcStr;
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return utcStr.slice(0, 19).replace("T", " ");
  return d.toLocaleString(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
}

function fmtModelLabel(raw, fallback = "Local AI") {
  const s = String(raw || "").trim();
  if (!s) return fallback;
  const base = s.includes("/") || s.includes("\\") ? s.split(/[\\/]/).pop() || s : s;
  const cleaned = base.replace(/\.gguf$/i, "").trim();
  return cleaned || fallback;
}

function fmtDownloadProgress(p) {
  if (!p) return "Connecting…";
  if (p.phase === "resolving") return "Connecting…";
  if (p.phase === "verifying") return `Checking file integrity · ${p.pct || 0}%`;
  if (p.phase === "starting") return "Starting local AI…";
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

function humanizeErrorMessage(raw) {
  let msg = String(raw || "").trim();
  msg = msg.replace(
    /^(PresenceAbsent|PresenceDenied|PresenceUnauthorized|PresenceBusy|IPHONE_OFFLINE_CHOICE|Error):\s*/i,
    ""
  );
  return msg || "Something went wrong. Please try again.";
}

function showToast(message, kind = "info", action = null) {
  const root = document.getElementById("toast-root");
  if (!root) return;
  while (root.children.length >= 3) {
    root.firstElementChild?.remove();
  }
  const el = document.createElement("div");
  el.className = `toast ${kind}`;
  el.setAttribute("role", kind === "error" ? "alert" : "status");
  el.setAttribute("aria-live", kind === "error" ? "assertive" : "polite");
  const span = document.createElement("span");
  span.textContent = kind === "error" ? humanizeErrorMessage(message) : String(message || "");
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

let lastSyncedNativeTheme = null;
function syncBodyAura() {
  document.body.setAttribute("data-theme", state.theme);
  if (lastSyncedNativeTheme !== state.theme) {
    lastSyncedNativeTheme = state.theme;
    invoke("set_window_theme", { theme: state.theme }).catch(() => {});
  }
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
  const phoneActive = isPhoneProtectionActive(s);
  if (phoneActive && s.token_dir_connected) {
    document.body.setAttribute("data-aura", "pbee");
  } else if (phoneActive && !s.token_dir_connected) {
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
  draftRevision += 1;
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
  if (saveInFlightPromise) {
    await saveInFlightPromise;
    if (!state.dirty) return true;
  }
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
  const myEpoch = sessionEpoch;
  const myRev = draftRevision;
  const myChamber = state.activeTab;
  const myExistingId = state.selectedId;
  const myTitle = state.draftTitle;
  const myBody = state.draftBody;
  const myUsePbee = state.draftUsePbee;
  const myTags = parseTagsInput(state.draftTags);
  const myDateEpoch = dateInputToEpoch(state.draftDateStr);

  updateSaveIndicator("Saving privately…", "dirty");
  const run = (async () => {
    try {
      const saved = await invoke("save_entry", {
        chamber: myChamber,
        existingId: myExistingId,
        title: myTitle,
        body: myBody,
        usePbee: myUsePbee,
        tags: myTags,
        createdAtOverride: myDateEpoch,
      });
      if (myEpoch !== sessionEpoch || !state.status || !state.status.unlocked) {
        return true;
      }
      if (!state.selectedId || state.selectedId === myExistingId) {
        state.selectedId = saved.id;
      }
      if (draftRevision === myRev) {
        state.dirty = false;
      }
      const res = await invoke("list_chamber", { chamber: myChamber });
      if (myEpoch !== sessionEpoch || !state.status || !state.status.unlocked) {
        return true;
      }
      if (state.activeTab === myChamber) {
        state.records = (res.records || []).filter((r) => !isChatRecord(r));
        state.trashedRecords = (res.trashed_records || []).filter((r) => !isChatRecord(r));
        state.detachedPbee = (res.detached_pbee_records || []).filter(
          (stub) => !(stub && String(stub.id || "").startsWith("chat-"))
        );
        updateListScrollOnly();
      }
      state.status = await invoke("vault_status").catch(() => state.status);
      updateSaveIndicator(draftRevision === myRev ? "Saved privately" : "Saving…", draftRevision === myRev ? "saved" : "dirty");
      scheduleIcloudSync();
      if (state.uiMode === "proof") {
        await refreshDiskProof();
        renderProofBoxOnly();
      }
      return true;
    } catch (err) {
      if (myEpoch === sessionEpoch) {
        if (isIphoneOfflineChoiceError(err) && myUsePbee) {
          // Seamless Mac-alone fallback: never interrupt typing with a blocking modal.
          // Save privately on this Mac and auto-queue for 2-of-2 upgrade when iPhone returns.
          try {
            state.draftUsePbee = false;
            const savedLocal = await invoke("save_entry", {
              chamber: myChamber,
              existingId: myExistingId,
              title: myTitle,
              body: myBody,
              usePbee: false,
              tags: myTags,
              createdAtOverride: myDateEpoch,
            });
            if (myEpoch !== sessionEpoch || !state.status || !state.status.unlocked) {
              return true;
            }
            if (!state.selectedId || state.selectedId === myExistingId) {
              state.selectedId = savedLocal.id;
            }
            if (draftRevision === myRev) {
              state.dirty = false;
            }
            const res = await invoke("list_chamber", { chamber: myChamber });
            if (state.activeTab === myChamber) {
              state.records = (res.records || []).filter((r) => !isChatRecord(r));
              state.trashedRecords = (res.trashed_records || []).filter((r) => !isChatRecord(r));
              state.detachedPbee = (res.detached_pbee_records || []).filter(
                (stub) => !(stub && String(stub.id || "").startsWith("chat-"))
              );
              updateListScrollOnly();
            }
            state.status = await invoke("vault_status").catch(() => state.status);
            updateSaveIndicator(draftRevision === myRev ? "Saved on Mac" : "Saving…", draftRevision === myRev ? "saved" : "dirty");
            scheduleIcloudSync();
            if (!state.notifiedMacLocalQueueThisSession) {
              state.notifiedMacLocalQueueThisSession = true;
              showToast("iPhone away: saved privately on this Mac. You can split items 2-of-2 once your iPhone reconnects.", "info");
            }
            return true;
          } catch (fallbackErr) {
            updateSaveIndicator("Could not save", "dirty");
            showToast(String(fallbackErr), "error");
            return false;
          }
        }
        updateSaveIndicator("Could not save", "dirty");
        showToast(String(err), "error");
      }
      return false;
    } finally {
      if (saveInFlightPromise === run) {
        saveInFlightPromise = null;
      }
    }
  })();
  saveInFlightPromise = run;
  return run;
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
    state.status.mode !== "real"
  ) {
    return;
  }
  if (state.status.local_backup_dir) {
    if (localBackupTimer) clearTimeout(localBackupTimer);
    localBackupTimer = setTimeout(() => {
      localBackupTimer = null;
      if (state.status && state.status.unlocked && state.status.mode === "real" && state.status.local_backup_dir) {
        invoke("run_local_backup_now")
          .then(([st]) => {
            if (st) state.status = st;
            const lbl = document.getElementById("localBackupTimeLabel");
            if (lbl && st && st.local_backup_last_utc) {
              lbl.textContent = `Last backed up ${fmtLocalTimestamp(st.local_backup_last_utc)}`;
            }
          })
          .catch(() => {});
      }
    }, 4500);
  }
  if (!state.status.icloud_folder_path) {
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
      // Update last-synced text in place without re-rendering DOM or disturbing scroll position.
      const ts = state.status && state.status.icloud_last_sync_utc
        ? `Last synced ${fmtLocalTimestamp(state.status.icloud_last_sync_utc)}`
        : "Encrypted Mac & iPhone sync active";
      const lbl = document.getElementById("icloudSyncTimeLabel");
      if (lbl) lbl.textContent = ts;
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
    state.touchId = {
      supported: false,
      enrolled: false,
      locked_out: false,
      user_presence: false,
      entitled: false,
      enabled: false,
      has_passphrase_hint: true,
      detail: "",
    };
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
    } else if (!REAL_TABS.some((t) => t.id === state.activeTab) && state.activeTab !== "settings" && state.activeTab !== "family-estate") {
      state.activeTab = "chat";
    }
    if (state.activeTab === "chat" && state.status.mode === "real") {
      await loadChatThreads({ keepActive: true, autoSelectFirst: true });
    } else if (isJournalTab(state.activeTab)) {
      await loadActiveChamber();
    }
    syncBodyAura();
    render();

    // Coalesce secondary probes into ONE background batch so unlocking never triggers
    // 3 staggered full-page DOM wipes while the user starts typing.
    if (state.status.mode === "real") {
      const myEpoch = sessionEpoch;
      const tasks = [];
      if (state.activeTab === "chat") {
        tasks.push(
          invoke("list_attachable_vault_notes")
            .then((notes) => {
              state.attachableNotes = notes || [];
              return true;
            })
            .catch(() => false)
        );
      }
      if (!state.aiStatus) {
        tasks.push(
          invoke("probe_local_ai")
            .then((res) => {
              state.aiStatus = res;
              return true;
            })
            .catch(() => false)
        );
      }
      if (!state.localModels) {
        tasks.push(
          invoke("local_models_status")
            .then((res) => {
              state.localModels = res;
              return true;
            })
            .catch(() => false)
        );
      }
      if (!state.syncConfig) {
        tasks.push(
          invoke("get_sync_config")
            .then((cfg) => {
              state.syncConfig = cfg;
              if (cfg && cfg.relay_url && !state.syncRelayDraft) {
                state.syncRelayDraft = cfg.relay_url;
              }
              return false;
            })
            .catch(() => false)
        );
      }
      if (tasks.length > 0) {
        Promise.allSettled(tasks).then((results) => {
          if (myEpoch !== sessionEpoch || !state.status || !state.status.unlocked) return;
          syncDefaultChatTier();
          const needsRepaint = results.some((r) => r.status === "fulfilled" && r.value === true);
          if (needsRepaint && (state.activeTab === "chat" || state.activeTab === "settings")) {
            render();
          }
        });
      }
      if (state.status.icloud_folder_path) {
        runBackgroundIcloudSync({ writeSnapshot: false, silent: true, reloadIfPulled: true }).catch(() => {});
      }
    }
    return;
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
  state.detachedPbee = (res.detached_pbee_records || []).filter(
    (stub) => !(stub && String(stub.id || "").startsWith("chat-"))
  );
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
    const isRemote = Boolean(state.status && state.status.presence_kind === "remote");
    // If the paired iPhone briefly appeared offline, attempt a silent Bonjour reconnect first.
    if (isPbeeStub && isRemote && state.status && !state.status.token_dir_connected) {
      showToast("Looking for your paired iPhone on Wi-Fi…", "info");
      const reconnected = await runReconnectPairedPhone({ silent: true });
      if (!reconnected) {
        showToast(
          "Could not reach your paired iPhone. Open Vahren on your iPhone on the same Wi-Fi, then click this note again.",
          "error"
        );
        return;
      }
    }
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
  state.openingChatId = null;
      loadRecordIntoEditor(full);
      await loadRecordSideData();
      render();
    } catch (err) {
      state.openingRecordId = null;
  state.openingChatId = null;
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

let lastRenderScrollKeys = null;

function computeRenderScrollKeys() {
  if (!state.status) {
    return { auth: "boot", list: "boot", detail: "boot", chat: "boot" };
  }
  if (!state.status.unlocked) {
    const k = `auth|${state.status.initialized ? "locked" : "init"}|${state.onboardingUsePassword ? "pw" : "bio"}|${state.showPasswordUnlock ? "showpw" : "nopw"}`;
    return { auth: k, list: k, detail: k, chat: k };
  }
  if (state.status.mode === "real" && state.onboardingStep) {
    const k = `wizard|${state.onboardingStep}`;
    return { auth: k, list: k, detail: k, chat: k };
  }
  const chatId = state.ephemeralChatMode
    ? "__ephemeral__"
    : state.activeChatThread
      ? state.activeChatThread.id
      : "";
  return {
    auth: "ws",
    list: `ws|${state.status.mode}|${state.activeTab}|${state.listSubView}|${state.chatListSubView}`,
    detail: `ws|${state.status.mode}|${state.activeTab}|${state.settingsPage || "main"}|${state.familySubTab || "notes"}|${state.listSubView}|${state.selectedId || ""}`,
    chat: `ws|${state.status.mode}|${state.activeTab}|${chatId}`,
  };
}

function capturePaneScrollSnapshots(root, prevKeys, nextKeys) {
  if (!prevKeys) return [];
  const snaps = [];
  const maybeCapture = (sel, same) => {
    if (!same) return;
    const el = root.querySelector(sel);
    if (el) snaps.push({ sel, top: el.scrollTop, left: el.scrollLeft });
  };
  maybeCapture(".sidebar", prevKeys.list === nextKeys.list);
  maybeCapture(".list-scroll", prevKeys.list === nextKeys.list);
  maybeCapture(".panel-scroll", prevKeys.detail === nextKeys.detail);
  maybeCapture(".editor-col", prevKeys.detail === nextKeys.detail);
  maybeCapture(".auth-shell", prevKeys.auth === nextKeys.auth);
  if (!state.chatStreaming && !skipNextChatScrollRestore) {
    maybeCapture(".chat-messages", prevKeys.chat === nextKeys.chat);
  }
  return snaps;
}

function restoreScrollSnapshots(root, snaps) {
  for (const s of snaps) {
    const el = root.querySelector(s.sel);
    if (el) {
      el.scrollTop = s.top;
      el.scrollLeft = s.left;
    }
  }
}

function captureActiveFocusSnapshot(root) {
  const el = document.activeElement;
  if (!el || !root || !root.contains(el) || !el.id) return null;
  const tag = (el.tagName || "").toUpperCase();
  if (tag !== "INPUT" && tag !== "TEXTAREA") return null;
  return {
    id: el.id,
    selectionStart: typeof el.selectionStart === "number" ? el.selectionStart : null,
    selectionEnd: typeof el.selectionEnd === "number" ? el.selectionEnd : null,
    scrollTop: typeof el.scrollTop === "number" ? el.scrollTop : 0,
  };
}

function restoreActiveFocusSnapshot(snap) {
  if (!snap || !snap.id) return;
  const el = document.getElementById(snap.id);
  if (!el || el.disabled) return;
  try {
    el.focus({ preventScroll: true });
    if (
      typeof snap.selectionStart === "number" &&
      typeof snap.selectionEnd === "number" &&
      typeof el.setSelectionRange === "function"
    ) {
      const len = (el.value || "").length;
      el.setSelectionRange(Math.min(snap.selectionStart, len), Math.min(snap.selectionEnd, len));
    }
    if (typeof snap.scrollTop === "number") {
      el.scrollTop = snap.scrollTop;
    }
  } catch {}
}

function render() {
  syncBodyAura();
  const root = document.getElementById("app");
  if (!state.status) {
    lastRenderScrollKeys = null;
    root.innerHTML = `<div class="boot-state">Opening Vahren…</div>`;
    return;
  }

  const focusSnap = captureActiveFocusSnapshot(root);
  const nextKeys = computeRenderScrollKeys();
  const scrollSnaps = capturePaneScrollSnapshots(root, lastRenderScrollKeys, nextKeys);
  const chatChanged = !lastRenderScrollKeys || lastRenderScrollKeys.chat !== nextKeys.chat;
  lastRenderScrollKeys = nextKeys;
  const shouldScrollChatBottom = Boolean(state.chatStreaming || skipNextChatScrollRestore || chatChanged);
  skipNextChatScrollRestore = false;

  if (!state.status.unlocked) {
    root.innerHTML = renderAuthScreen();
    bindAuthEvents();
    renderModal();
    restoreScrollSnapshots(root, scrollSnaps);
    restoreActiveFocusSnapshot(focusSnap);
    return;
  }
  if (state.status.mode === "real" && state.onboardingStep) {
    root.innerHTML = renderOnboardingWizardStep();
    bindOnboardingWizardEvents();
    renderModal();
    restoreScrollSnapshots(root, scrollSnaps);
    restoreActiveFocusSnapshot(focusSnap);
    return;
  }
  if (state.status.mode === "decoy") {
    root.innerHTML = renderDecoyWorkspace();
    bindWorkspaceEvents();
    renderModal();
    restoreScrollSnapshots(root, scrollSnaps);
    restoreActiveFocusSnapshot(focusSnap);
    return;
  }
  root.innerHTML = renderRealWorkspace();
  bindWorkspaceEvents();
  renderModal();
  restoreScrollSnapshots(root, scrollSnaps);
  restoreActiveFocusSnapshot(focusSnap);
  if (shouldScrollChatBottom) {
    const chatScroll = document.getElementById("chatMessagesScroll");
    const hasChatMessages = state.ephemeralChatMode
      ? state.ephemeralMessages.length > 0 || state.chatStreaming
      : Boolean(
          state.activeChatThread &&
            (state.activeChatThread.payload?.messages?.length > 0 || state.chatStreaming)
        );
    if (chatScroll && hasChatMessages) {
      chatScroll.scrollTop = chatScroll.scrollHeight;
    }
  }
}

function renderThemeSwitchHtml() {
  const isPaper = state.theme === "paper";
  return `
    <button type="button" class="icon-btn" id="btnToggleThemeQuick" data-theme-val="${isPaper ? "dark" : "paper"}" title="${isPaper ? "Switch to Obsidian Dark" : "Switch to Paper Light"}" aria-label="${isPaper ? "Switch to Dark theme" : "Switch to Paper theme"}">
      ${svgIcon(isPaper ? "moon" : "sun", 16)}
    </button>
  `;
}

function renderAuthScreen() {
  const s = state.status;
  const errHtml = state.authError
    ? `<div class="auth-error" role="alert" style="text-align:left;">${esc(state.authError)}</div>`
    : "";
  const noticeHtml = state.authNotice
    ? `<div class="auth-notice" role="status" style="text-align:left;">${esc(state.authNotice)}</div>`
    : "";

  if (!s.initialized) {
    const tid = state.touchId || {};
    const canUseTouchId = Boolean(tid.entitled && (tid.enrolled || tid.user_presence));
    const showTouchIdFirst = canUseTouchId && !state.onboardingUsePassword;
    const isStrictBio = Boolean(tid.enrolled);
    const p = state.icloudProbe;
    const hasIcloudVault = Boolean(
      p && (p.snapshot_found || p.backup_key_found || p.backup_key_evicted || p.snapshot_evicted)
    );

    let icloudRestoreCard = "";
    if (hasIcloudVault) {
      const isKc = p.backup_key_found && p.backup_key_mode === "icloud_keychain_e2ee";
      const isSplit = p.backup_key_found && p.backup_key_mode === "split_2_of_2_zero_apple";
      if ((p.backup_key_evicted || p.snapshot_evicted) && !isKc && !isSplit) {
        icloudRestoreCard = `
          <div style="margin:18px 0 6px;padding:16px;border-radius:14px;border:1px solid rgba(166,108,17,0.34);background:var(--gold-soft);text-align:left;">
            ${svgVisual("icloud-e2ee", { compact: true })}
            <div style="font-weight:600;font-size:14px;margin-bottom:4px;color:var(--text-primary);display:flex;align-items:center;gap:8px;">
              <span class="aura-dot" style="background:var(--gold);"></span>
              Downloading your vault from iCloud Drive…
            </div>
            <p style="margin:0 0 12px;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
              Your encrypted Backup Key is syncing down from iCloud Drive. Wait a few seconds and check again so you don't accidentally start an empty vault.
            </p>
            <button type="button" class="btn btn-gold btn-full" id="btnRecheckIcloudAuth" ${state.busy ? "disabled" : ""}>
              ${state.busy ? "Checking iCloud Drive…" : "Check Again"}
            </button>
          </div>`;
      } else if (isKc && p.keychain_key_available) {
        icloudRestoreCard = `
          <div style="margin:18px 0 6px;padding:16px;border-radius:14px;border:1px solid rgba(21,128,61,0.34);background:var(--emerald-soft);text-align:left;">
            ${svgVisual("icloud-e2ee", { compact: true })}
            <div style="font-weight:600;font-size:14px;margin-bottom:4px;color:var(--text-primary);">Found your vault in iCloud Drive</div>
            <p style="margin:0 0 12px;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
              Your encrypted vault and iCloud Backup Key are ready on this Mac.
            </p>
            <button type="button" class="btn btn-gold btn-full" id="btnRestoreKeychainAuth" ${state.busy ? "disabled" : ""}>
              ${state.busy ? "Restoring…" : "Restore & Unlock"}
            </button>
            ${p.snapshot_found ? `<div style="text-align:center;margin-top:8px;"><button type="button" class="text-link-btn" id="btnRestoreFromIcloudAuth" style="font-size:12.5px;" ${state.busy ? "disabled" : ""}>Unlock with password instead</button></div>` : ""}
          </div>`;
      } else if (isSplit) {
        icloudRestoreCard = `
          <div style="margin:18px 0 6px;padding:16px;border-radius:14px;border:1px solid rgba(166,108,17,0.34);background:var(--gold-soft);text-align:left;">
            ${svgVisual("split-2of2", { compact: true })}
            <div style="font-weight:600;font-size:14px;margin-bottom:4px;color:var(--text-primary);">Found your vault in iCloud Drive</div>
            <p style="margin:0 0 10px;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
              Enter your saved <code>VHRN-K2-…</code> Personal Half to restore on this Mac.
            </p>
            <form id="splitRestoreFormAuth" style="display:flex;gap:8px;align-items:center;">
              <input id="splitCodeInputAuth" class="input" type="text" autocomplete="off" placeholder="VHRN-K2-…" style="flex:1;font-family:var(--font-mono);font-size:12px;" required />
              <button type="submit" class="btn btn-gold btn-sm" ${state.busy ? "disabled" : ""}>${state.busy ? "Unlocking…" : "Restore"}</button>
            </form>
          </div>`;
      } else {
        icloudRestoreCard = `
          <div style="margin:18px 0 6px;padding:16px;border-radius:14px;border:1px solid var(--border-strong);background:var(--bg-elevated);text-align:left;">
            ${svgVisual("icloud-e2ee", { compact: true })}
            <div style="font-weight:600;font-size:14px;margin-bottom:4px;color:var(--text-primary);">Found your vault in iCloud Drive</div>
            <p style="margin:0 0 10px;font-size:12.5px;color:var(--text-secondary);line-height:1.5;">
              ${isKc ? "Turn on iCloud Passwords & Keychain in System Settings to restore in one click." : "Restore your encrypted copy locally and unlock with your password."}
            </p>
            <div style="display:flex;gap:8px;flex-wrap:wrap;">
              ${isKc ? `<button type="button" class="btn btn-sm" id="btnOpenIcloudSettingsAuth" ${state.busy ? "disabled" : ""}>Open iCloud Settings…</button>` : ""}
              ${p.snapshot_found ? `<button type="button" class="btn btn-primary btn-sm" id="btnRestoreFromIcloudAuth" ${state.busy ? "disabled" : ""}>Restore Vault</button>` : ""}
            </div>
          </div>`;
      }
    }

    const setupBodyHtml = showTouchIdFirst
      ? `
          <div style="margin:${hasIcloudVault ? "12px" : "20px"} 0 6px;">
            ${!hasIcloudVault ? svgVisual("touchid-seal", { compact: true }) : ""}
            <button type="button" class="btn ${hasIcloudVault ? "" : "btn-gold"} btn-full" id="btnCreateWithTouchId" style="min-height:48px;font-size:15px;" ${state.busy ? "disabled" : ""}>
              ${svgIcon("touchid", 18)}
              <span>${
                state.busy
                  ? "Securing your vault…"
                  : hasIcloudVault
                    ? isStrictBio
                      ? "Start Fresh with Touch ID"
                      : "Start Fresh with Mac Unlock"
                    : isStrictBio
                      ? "Continue with Touch ID"
                      : "Continue with Mac Unlock"
              }</span>
            </button>
          </div>
          ${noticeHtml}
          ${errHtml}
        `
      : `
          <form id="createForm" style="text-align:left;margin-top:20px;">
            <div class="field">
              <label for="realPw">Create a password</label>
              <div class="pw-wrap">
                <input id="realPw" class="input" type="password" autocomplete="off" placeholder='Try 3 or 4 words' autofocus required />
                <button type="button" class="pw-toggle" data-toggle-pw="realPw">Show</button>
              </div>
              <div class="strength-meter" id="strengthMeter" aria-live="polite">
                <div class="strength-track"><div class="strength-fill" id="strengthFill" style="width:0%;"></div></div>
                <span id="strengthLabel">Easy to remember, kept only on this Mac</span>
              </div>
            </div>
            <div class="field">
              <label for="realPwConfirm">Repeat password</label>
              <div class="pw-wrap">
                <input id="realPwConfirm" class="input" type="password" autocomplete="off" placeholder="Type it once more" required />
                <button type="button" class="pw-toggle" data-toggle-pw="realPwConfirm">Show</button>
              </div>
            </div>
            ${
              canUseTouchId
                ? `<label style="display:flex;align-items:center;gap:8px;margin:0 0 16px;font-size:13px;color:var(--text-secondary);cursor:pointer;">
                     <input type="checkbox" id="chkEnableTouchIdCreate" checked />
                     <span>Also unlock with Touch ID</span>
                   </label>`
                : ""
            }
            ${noticeHtml}
            ${errHtml}
            <button type="submit" class="btn btn-gold btn-full" style="min-height:48px;" ${state.busy ? "disabled" : ""}>
              ${state.busy ? "Securing your vault…" : "Continue"}
            </button>
          </form>
        `;

    const restorePanelHtml =
      state.openPopover === "auth-restore"
        ? `<div style="margin-top:14px;padding:12px;border-radius:12px;border:1px solid var(--border);background:var(--bg-base);display:flex;flex-direction:column;gap:8px;">
             <button type="button" class="btn btn-sm btn-full" id="btnRestoreFromFolderAuth" ${state.busy ? "disabled" : ""}>Restore from Sync Folder…</button>
             <button type="button" class="btn btn-sm btn-full" id="btnOpenVault" ${state.busy ? "disabled" : ""}>Open Existing Vault File…</button>
             <button type="button" class="text-link-btn" id="btnPrivacyGuideAuth" style="font-size:12.5px;" ${state.busy ? "disabled" : ""}>How Vahren protects your privacy (60s)</button>
           </div>`
        : "";

    const hasSwitchLink = showTouchIdFirst || canUseTouchId;

    return `
      <div class="auth-shell">
        <div style="position:fixed;top:14px;right:16px;">${renderThemeSwitchHtml()}</div>
        <div class="auth-minimal-card">
          <div class="auth-minimal-crest" aria-hidden="true">${svgIcon("shield", 24)}</div>
          <h1 class="auth-heading" style="font-size:27px;margin-bottom:8px;">Welcome to Vahren.</h1>
          <p class="auth-copy" style="margin-bottom:4px;">
            Private AI and encrypted notes, wholly on your Mac.
          </p>

          ${icloudRestoreCard}
          ${setupBodyHtml}

          <div class="auth-minimal-links">
            ${
              showTouchIdFirst
                ? `<button type="button" class="text-link-btn" id="btnSwitchToPwCreate" ${state.busy ? "disabled" : ""}>Use a password</button>`
                : canUseTouchId
                  ? `<button type="button" class="text-link-btn" id="btnSwitchToTouchIdCreate" ${state.busy ? "disabled" : ""}>Use Touch ID</button>`
                  : ""
            }
            ${hasSwitchLink ? `<span aria-hidden="true">·</span>` : ""}
            <button type="button" class="text-link-btn" id="btnToggleAuthRestore" ${state.busy ? "disabled" : ""}>Restore</button>
          </div>
          ${restorePanelHtml}
        </div>
      </div>
    `;
  }

  const tid = state.touchId || {};
  const hasTouchId = Boolean(tid.enabled);
  const hasPassHint = tid.has_passphrase_hint !== false;
  const showPwForm = !hasTouchId || state.showPasswordUnlock;
  const hasIcloudKc = Boolean(
    state.icloudProbe &&
      state.icloudProbe.backup_key_found &&
      state.icloudProbe.backup_key_mode === "icloud_keychain_e2ee" &&
      state.icloudProbe.keychain_key_available
  );
  const hasIcloudSplit = Boolean(
    state.icloudProbe &&
      state.icloudProbe.backup_key_found &&
      state.icloudProbe.backup_key_mode === "split_2_of_2_zero_apple"
  );
  const touchIdNoPwHintHtml =
    hasTouchId && showPwForm && !hasPassHint && !state.authNotice
      ? `<div class="auth-notice" role="status" style="text-align:left;">
           This vault was set up with Touch ID only (no password yet). Click <strong>Unlock with Touch ID</strong> above, then add a Backup Password in Settings anytime.
         </div>`
      : "";

  return `
    <div class="auth-shell">
      <div style="position:fixed;top:14px;right:16px;">${renderThemeSwitchHtml()}</div>
      <div class="auth-minimal-card">
        <div class="auth-minimal-crest" aria-hidden="true">${svgIcon("shield", 24)}</div>
        <h1 class="auth-heading" style="font-size:26px;margin-bottom:6px;">${esc(timeGreeting())}</h1>
        <p class="auth-copy" style="margin-bottom:22px;">Your private vault is locked.</p>

        ${
          hasTouchId
            ? `<button type="button" class="btn btn-gold btn-full" id="btnTouchIdUnlock" style="min-height:48px;font-size:15px;margin-bottom:${showPwForm ? "14px" : "6px"};" ${state.busy ? "disabled" : ""}>
                 ${svgIcon("touchid", 18)}
                 <span>${
                   state.busy
                     ? "Checking Touch ID…"
                     : tid.enrolled
                       ? "Unlock with Touch ID"
                       : "Unlock with Mac"
                 }</span>
               </button>
               ${
                 tid.locked_out
                   ? `<div class="auth-notice" role="status" style="text-align:left;">
                        Touch ID is temporarily locked after too many attempts. Click the button above to enter your Mac password and unlock.
                      </div>`
                   : tid.supported && !tid.enrolled
                     ? `<p style="margin:6px 0 12px;font-size:12px;color:var(--text-secondary);line-height:1.45;">
                          Touch ID is not set up on this Mac yet, so Vahren will ask for your Mac password instead.
                          <button type="button" class="text-link-btn" id="btnOpenTouchIdSettings" style="padding:0 2px;min-height:auto;font-size:12px;" ${state.busy ? "disabled" : ""}>Open Touch ID Settings…</button>
                        </p>`
                     : ""
               }`
            : ""
        }

        ${noticeHtml}
        ${touchIdNoPwHintHtml}

        ${
          showPwForm
            ? `<form id="unlockForm" style="text-align:left;">
                 <div class="field">
                   <div class="pw-wrap">
                     <input id="unlockPw" class="input" type="password" autocomplete="current-password" placeholder="Enter your password" autofocus required />
                     <button type="button" class="pw-toggle" data-toggle-pw="unlockPw">Show</button>
                   </div>
                 </div>
                 ${errHtml}
                 <button type="submit" class="btn btn-primary btn-full" style="min-height:46px;" ${state.busy ? "disabled" : ""}>
                   ${state.busy ? "Unlocking…" : "Unlock"}
                 </button>
               </form>`
            : errHtml
        }

        ${
          !hasTouchId && (hasIcloudKc || hasIcloudSplit)
            ? `<div style="margin-top:14px;padding-top:14px;border-top:1px solid var(--border);text-align:left;">
                 ${
                   hasIcloudKc
                     ? `<button type="button" class="btn btn-gold btn-full" id="btnUnlockIcloudKeychainPrimary" ${state.busy ? "disabled" : ""}>
                          ${svgIcon("icloud", 16)}
                          <span>Unlock with iCloud Backup Key</span>
                        </button>`
                     : `<div style="font-size:12px;color:var(--text-secondary);margin-bottom:6px;">Or unlock with your 2-of-2 Split Backup Key:</div>
                        <form id="splitUnlockFormPrimary" style="display:flex;gap:6px;">
                          <input id="splitCodeInputPrimary" class="input" type="text" autocomplete="off" placeholder="VHRN-K2-…" style="flex:1;font-family:var(--font-mono);font-size:12px;" required />
                          <button type="submit" class="btn btn-gold btn-sm" ${state.busy ? "disabled" : ""}>Unlock</button>
                        </form>`
                 }
               </div>`
            : ""
        }

        <div class="auth-minimal-links">
          ${
            hasTouchId && !showPwForm && hasPassHint
              ? `<button type="button" class="text-link-btn" id="btnShowPwUnlock" ${state.busy ? "disabled" : ""}>Enter password</button><span aria-hidden="true">·</span>`
              : hasTouchId && showPwForm
                ? `<button type="button" class="text-link-btn" id="btnHidePwUnlock" ${state.busy ? "disabled" : ""}>Hide password</button><span aria-hidden="true">·</span>`
                : ""
          }
          <button type="button" class="text-link-btn" id="btnMnemonicRecover" ${state.busy ? "disabled" : ""}>Forgot password?</button>
          <span aria-hidden="true">·</span>
          <button type="button" class="text-link-btn" id="btnToggleAuthRestore" ${state.busy ? "disabled" : ""}>More</button>
        </div>

        ${
          state.openPopover === "auth-restore"
            ? `<div style="margin-top:14px;padding:12px;border-radius:12px;border:1px solid var(--border);background:var(--bg-base);display:flex;flex-direction:column;gap:8px;text-align:left;">
                 ${
                   hasTouchId && !showPwForm && !hasPassHint
                     ? `<button type="button" class="btn btn-sm btn-full" id="btnShowPwUnlock" ${state.busy ? "disabled" : ""}>Enter a Vault Password…</button>`
                     : ""
                 }
                 ${
                   hasIcloudKc
                     ? `<button type="button" class="btn btn-sm btn-full" id="btnUnlockIcloudKeychainLocked" ${state.busy ? "disabled" : ""}>Unlock with iCloud Backup Key</button>`
                     : ""
                 }
                 ${
                   hasIcloudSplit
                     ? `<form id="splitUnlockFormLocked" style="display:flex;gap:6px;">
                          <input id="splitCodeInputLocked" class="input" type="text" autocomplete="off" placeholder="VHRN-K2-…" style="flex:1;font-family:var(--font-mono);font-size:12px;" required />
                          <button type="submit" class="btn btn-gold btn-sm" ${state.busy ? "disabled" : ""}>Unlock</button>
                        </form>`
                     : ""
                 }
                 <button type="button" class="btn btn-sm btn-full" id="btnOpenVault" ${state.busy ? "disabled" : ""}>Open Another Vault…</button>
                 <button type="button" class="btn btn-sm btn-full" id="btnNewVault" ${state.busy ? "disabled" : ""}>Create New Vault…</button>
                 <button type="button" class="btn btn-sm btn-full" id="btnHeirRecoveryLocked" ${state.busy ? "disabled" : ""}>3-of-5 Envelope Recovery…</button>
                 <button type="button" class="btn btn-danger btn-sm btn-full" id="btnDestroyVaultLocked" ${state.busy ? "disabled" : ""}>Destroy This Vault…</button>
               </div>`
            : ""
        }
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

function stopOnboardingPhoneLink({ stopBackend = true } = {}) {
  if (onboardingPhonePollTimer) {
    clearInterval(onboardingPhonePollTimer);
    onboardingPhonePollTimer = null;
  }
  state.onboardingPhoneOffer = null;
  if (stopBackend) {
    invoke("stop_onboarding_phone_link").catch(() => {});
  }
}

async function startOnboardingPhoneLinkSession() {
  stopOnboardingPhoneLink({ stopBackend: true });
  state.onboardingPhoneStatus = "starting";
  state.onboardingPhoneError = "";
  state.onboardingPhoneCompanionName = "";
  render();
  const myEpoch = sessionEpoch;
  try {
    const offer = await invoke("start_onboarding_phone_link");
    if (myEpoch !== sessionEpoch || state.onboardingStep !== "link-phone") {
      invoke("stop_onboarding_phone_link").catch(() => {});
      return;
    }
    state.onboardingPhoneOffer = offer;
    state.onboardingPhoneExpiresAt = Date.now() + Number(offer.expires_in_secs || 180) * 1000;
    state.onboardingPhoneStatus = "waiting";
    render();
    onboardingPhonePollTimer = setInterval(async () => {
      if (myEpoch !== sessionEpoch || state.onboardingStep !== "link-phone") {
        stopOnboardingPhoneLink({ stopBackend: false });
        return;
      }
      const cdEl = document.getElementById("wizPhoneQrCountdown");
      if (cdEl && state.onboardingPhoneExpiresAt > 0) {
        const rem = Math.max(0, Math.ceil((state.onboardingPhoneExpiresAt - Date.now()) / 1000));
        const m = Math.floor(rem / 60);
        const sec = String(rem % 60).padStart(2, "0");
        cdEl.textContent = rem > 0 ? `Waiting for iPhone scan · ${m}:${sec} left` : "QR expired · Click Refresh QR";
      }
      try {
        const res = await invoke("onboarding_phone_link_status");
        if (myEpoch !== sessionEpoch || state.onboardingStep !== "link-phone") {
          stopOnboardingPhoneLink({ stopBackend: false });
          return;
        }
        if (res && res.completed) {
          stopOnboardingPhoneLink({ stopBackend: false });
          if (res.vault_status) state.status = res.vault_status;
          state.onboardingPhoneStatus = "linked";
          state.onboardingPhoneCompanionName = res.companion_name || "Your iPhone";
          render();
        } else if (res && res.error) {
          stopOnboardingPhoneLink({ stopBackend: false });
          state.onboardingPhoneStatus = "error";
          state.onboardingPhoneError = res.error;
          render();
        } else if (res && !res.active && !res.claimed && state.onboardingPhoneStatus === "waiting") {
          stopOnboardingPhoneLink({ stopBackend: false });
          state.onboardingPhoneStatus = "error";
          state.onboardingPhoneError = "This pairing QR expired. Generate a fresh QR code to scan.";
          render();
        }
      } catch (pollErr) {
        stopOnboardingPhoneLink({ stopBackend: false });
        state.onboardingPhoneStatus = "error";
        state.onboardingPhoneError = String(pollErr);
        render();
      }
    }, 1200);
  } catch (err) {
    state.onboardingPhoneStatus = "error";
    state.onboardingPhoneError = String(err);
    render();
  }
}

async function runReconnectPairedPhone({ silent = false } = {}) {
  if (state.reconnectingPhone) return false;
  const wasConnected = Boolean(state.status && state.status.token_dir_connected);
  state.reconnectingPhone = true;
  if (!silent) render();
  try {
    const updated = await invoke("reconnect_paired_phone");
    state.status = updated;
    state.reconnectingPhone = false;
    if (state.activeTab === "chat") {
      await loadChatThreads({ keepActive: true, autoSelectFirst: false });
    } else if (isEditingNotesView()) {
      await loadActiveChamber();
    }
    if (!silent) {
      const pending = updated.pending_pbee_upgrade_count || 0;
      if (pending > 0) {
        showToast(`iPhone linked. ${pending} local item${pending === 1 ? "" : "s"} ready to upgrade to 2-of-2.`, "success", {
          label: "Upgrade Now",
          onClick: () => runUpgradePendingPbee(),
        });
      } else {
        showToast("iPhone linked. Max Security is active.", "success");
      }
    }
    if (!silent || Boolean(updated.token_dir_connected) !== wasConnected) {
      render();
    }
    return true;
  } catch (err) {
    state.reconnectingPhone = false;
    if (!silent) {
      showToast(String(err), "error");
      render();
    }
    return false;
  }
}

async function runUpgradePendingPbee() {
  if (state.upgradingPendingPbee) return;
  state.upgradingPendingPbee = true;
  render();
  try {
    const res = await invoke("upgrade_pending_pbee_records");
    if (res && res.status) state.status = res.status;
    state.upgradingPendingPbee = false;
    const count = (res && res.upgraded_count) || 0;
    if (state.activeTab === "chat") {
      await loadChatThreads({ keepActive: true, autoSelectFirst: false });
    } else if (isEditingNotesView()) {
      await loadActiveChamber();
    }
    showToast(
      count > 0
        ? `Upgraded ${count} local item${count === 1 ? "" : "s"} to two-device 2-of-2 security.`
        : "All eligible items are already sealed 2-of-2 with your iPhone.",
      "success"
    );
    render();
  } catch (err) {
    state.upgradingPendingPbee = false;
    showToast(String(err), "error");
    render();
  }
}

function isIphoneOfflineChoiceError(err) {
  return String(err || "").includes("IPHONE_OFFLINE_CHOICE:");
}

function openIphoneOfflineChoiceModal(onSaveLocalFallback, onRetryAfterReconnect) {
  openModal({
    type: "iphone_offline_choice",
    onSaveLocalFallback,
    onRetryAfterReconnect,
    busy: false,
    error: "",
  });
}

function renderOnboardingWizardStep() {
  if (state.onboardingStep === "link-phone") {
    const offer = state.onboardingPhoneOffer;
    const status = state.onboardingPhoneStatus;
    const companionName = state.onboardingPhoneCompanionName || "Your iPhone";
    if (status === "linked") {
      return `
        <div class="auth-shell">
          <div class="auth-card" style="max-width:600px;">
            <div class="wizard-steps" aria-label="Setup step 2 of 2 complete">
              <div class="wizard-step-pill done"></div>
              <div class="wizard-step-pill done"></div>
            </div>
            <div style="display:inline-flex;align-items:center;gap:8px;padding:6px 12px;border-radius:999px;background:var(--emerald-soft);color:var(--badge-emerald-text);font-size:12.5px;font-weight:600;margin-bottom:12px;">
              ${svgIcon("shield", 14)}
              <span>Max Security Active · iPhone Linked</span>
            </div>
            <h2 class="auth-heading">Your Mac and iPhone hold the keys together.</h2>
            <p class="auth-copy">
              Every new saved AI chat and vault note splits 2-of-2 across your Mac and iPhone, with signed local Wi-Fi verification and single-item protection enabled by default.
            </p>
            <div class="card" style="text-align:left;margin:16px 0;border-color:rgba(180,120,24,0.35);">
              <h3 style="margin:0 0 6px;font-size:14.5px;">Protect against a lost iPhone</h3>
              <p style="margin:0;font-size:13px;color:var(--text-secondary);">
                For maximum hardware isolation, your iPhone keeps its key half strictly on your phone (never uploaded to iCloud). Create your 1-page Backup Key in Settings so losing your phone always leaves you with full recovery.
              </p>
            </div>
            <div style="display:flex;flex-wrap:wrap;gap:10px;justify-content:center;">
              <button type="button" class="btn btn-gold" id="btnWizFinishPhoneLink" style="flex:1;min-height:46px;">
                Start Private Chat
              </button>
              <button type="button" class="btn" id="btnWizLinkedBackupKey" style="min-height:46px;">
                Create 1-Page Backup Key
              </button>
            </div>
          </div>
        </div>
      `;
    }

    const qrBlock =
      status === "starting"
        ? `<div style="padding:36px 16px;text-align:center;color:var(--text-secondary);">Preparing one-time encrypted pairing QR…</div>`
        : status === "error"
          ? `<div style="padding:18px;text-align:center;">
               <div class="auth-error" style="margin-bottom:12px;">${esc(state.onboardingPhoneError || "Could not start local pairing.")}</div>
               <button type="button" class="btn btn-gold btn-sm" id="btnWizRetryPhoneLink">Generate Fresh QR Code</button>
             </div>`
          : offer
            ? `<div style="display:flex;flex-wrap:wrap;gap:18px;align-items:center;text-align:left;">
                 <div style="width:210px;height:210px;padding:10px;background:#ffffff;border-radius:14px;flex-shrink:0;box-shadow:0 4px 18px rgba(0,0,0,0.08);margin:0 auto;">
                   ${offer.qr_svg}
                 </div>
                 <div style="flex:1;min-width:220px;">
                   <ol style="margin:0 0 12px;padding-left:18px;font-size:13.5px;color:var(--text-primary);line-height:1.55;">
                     <li>Open <strong>Vahren</strong> on your iPhone on the same Wi-Fi.</li>
                     <li>Tap <strong>Link With Your Mac (Max Security)</strong> on the welcome screen (or Settings).</li>
                     <li>Scan this QR once. Your vault and two-device key link automatically.</li>
                   </ol>
                   <div class="mono-box" id="wizPhoneQrCountdown" style="margin:0 0 10px;font-size:11.5px;">
                     Waiting for iPhone scan · Single-use code (3:00 left)
                   </div>
                   <div style="display:flex;flex-wrap:wrap;gap:8px;">
                     <button type="button" class="btn btn-sm" id="btnWizRetryPhoneLink">Refresh QR</button>
                     <button type="button" class="btn btn-sm" id="btnWizCopyPhoneLinkUri">Copy Code</button>
                   </div>
                 </div>
               </div>`
            : `<div style="padding:20px;text-align:center;">
                 <button type="button" class="btn btn-gold" id="btnWizRetryPhoneLink">Show iPhone Pairing QR</button>
               </div>`;

    return `
      <div class="auth-shell">
        <div class="auth-card" style="max-width:650px;">
          <div class="wizard-steps" aria-label="Setup step 2 of 2">
            <div class="wizard-step-pill done"></div>
            <div class="wizard-step-pill active"></div>
          </div>

          <h2 class="auth-heading">Link your iPhone for Max Security.</h2>
          <p class="auth-copy">
            Your Mac and iPhone hold the keys together. Scan once so every new saved chat and vault note splits 2-of-2 across both devices, while staying 100% offline.
          </p>

          ${svgVisual("prot-paired", { compact: true })}

          <div class="card" style="margin:14px 0 16px;border-color:rgba(180,120,24,0.35);">
            ${qrBlock}
          </div>

          <div style="display:flex;justify-content:center;">
            <button type="button" class="text-link-btn" id="btnWizSkipPhoneLink" style="font-size:13.5px;">
              Skip for now (use this Mac only)
            </button>
          </div>
        </div>
      </div>
    `;
  }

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
  document.getElementById("btnWizRetryPhoneLink")?.addEventListener("click", () => {
    startOnboardingPhoneLinkSession();
  });

  document.getElementById("btnWizCopyPhoneLinkUri")?.addEventListener("click", () => {
    if (state.onboardingPhoneOffer && navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(state.onboardingPhoneOffer.uri).then(() => {
        showToast("Pairing code copied. Paste it inside Vahren on your iPhone.", "success");
      });
    }
  });

  document.getElementById("btnWizSkipPhoneLink")?.addEventListener("click", async () => {
    stopOnboardingPhoneLink({ stopBackend: true });
    state.onboardingStep = null;
    state.onboardingPhoneStatus = "idle";
    state.activeTab = "chat";
    await loadChatThreads({ keepActive: false, autoSelectFirst: false });
    showToast("Using this Mac only. You can link your iPhone anytime in Settings.", "info");
    render();
    document.getElementById("chatPromptInput")?.focus();
  });

  document.getElementById("btnWizFinishPhoneLink")?.addEventListener("click", async () => {
    stopOnboardingPhoneLink({ stopBackend: false });
    state.onboardingStep = null;
    state.onboardingPhoneStatus = "idle";
    state.activeTab = "chat";
    await loadChatThreads({ keepActive: false, autoSelectFirst: false });
    render();
    document.getElementById("chatPromptInput")?.focus();
  });

  document.getElementById("btnWizLinkedBackupKey")?.addEventListener("click", async () => {
    stopOnboardingPhoneLink({ stopBackend: false });
    state.onboardingStep = null;
    state.onboardingPhoneStatus = "idle";
    state.activeTab = "settings";
    state.settingsPage = "main";
    try {
      state.inlineRecoveryKit = await invoke("generate_recovery_kit_inline");
      state.status = await invoke("vault_status");
    } catch (err) {
      showToast(String(err), "error");
    }
    render();
  });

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
  const j = computeJourney();
  const isProof = state.uiMode === "proof";
  let auraClass = "local";
  const isRemotePresence = s.presence_kind === "remote";
  const phoneActive = isPhoneProtectionActive(s);
  const isMaxSecurityPaired = Boolean(s.default_pbee_split && s.paired_token_dir);
  const pendingUpgradeCount = Number(s.pending_pbee_upgrade_count || 0);
  let auraLabel = isProof ? "Offline · XChaCha20-Poly1305" : "Offline";
  if (phoneActive && s.token_dir_connected) {
    auraClass = "pbee";
    auraLabel = isMaxSecurityPaired
      ? isProof
        ? "Max Security · 2-of-2 PBEE + BLAKE3"
        : "iPhone Linked"
      : isProof
        ? "Home Box Connected · Tier-0 PBEE"
        : isRemotePresence
          ? "Paired Phone Connected"
          : "USB Key Connected";
  } else if (phoneActive && !s.token_dir_connected) {
    auraClass = "local";
    auraLabel = isMaxSecurityPaired
      ? "Mac Local · iPhone Away"
      : isProof
        ? "Mac Local · Presence Offline"
        : isRemotePresence
          ? "Mac Local · Phone Offline"
          : "USB Key Unplugged";
  }
  if (s.icloud_folder_path) {
    const syncTag = state.icloudSyncBusy ? "Syncing…" : "Synced";
    auraLabel = `${auraLabel} · ${syncTag}`;
  }
  const showPhoneBackupGuardrail = Boolean(
    s.mode === "real" &&
      s.default_pbee_split &&
      s.token_dir_connected &&
      !s.has_recovery_kit &&
      !state.dismissedPhoneBackupGuardrail &&
      ((s.pbee_record_count || 0) >= 1 || j.hasAnyContent) &&
      state.activeTab !== "settings"
  );
  const auraPhonePopoverHtml =
    state.openPopover === "aura-phone" && phoneActive && isRemotePresence && !s.token_dir_connected
      ? `<div class="popover-menu down" role="menu" style="left:0;right:auto;min-width:252px;">
           <button type="button" class="popover-item" id="btnReconnectPhoneTop" role="menuitem" ${state.reconnectingPhone ? "disabled" : ""}>
             <span class="popover-item-left">${svgIcon("shield", 15)}<span>${state.reconnectingPhone ? "Reconnecting to iPhone…" : "Reconnect iPhone"}</span></span>
           </button>
           <button type="button" class="popover-item" id="btnSwitchEverydayFromTop" role="menuitem">
             <span class="popover-item-left">${svgIcon("lock", 15)}<span>Everyday Mode (Mac Only)</span></span>
           </button>
           <div class="popover-sep"></div>
           <button type="button" class="popover-item" id="btnOpenPairedSettingsTop" role="menuitem">
             <span class="popover-item-left">${svgIcon("settings", 15)}<span>Paired Phone Settings…</span></span>
           </button>
         </div>`
      : "";
  const optionalLinkChipHtml =
    !s.paired_token_dir && !state.dismissedLinkIphoneChip
      ? `<span class="link-phone-chip">
           <button type="button" class="link-phone-chip-btn" id="btnLinkIphoneTop" title="Optionally link your iPhone for 2-of-2 Max Security">Link iPhone</button>
           <button type="button" class="link-phone-chip-dismiss" id="btnDismissLinkIphoneTop" title="Hide this option (always available in Settings)" aria-label="Hide Link iPhone">${svgIcon("close", 12)}</button>
         </span>`
      : "";

  const navHtml = REAL_TABS.map((t) => {
    const active = state.activeTab === t.id ? "active" : "";
    const label = isProof ? t.proof : t.calm;
    return `<button type="button" class="nav-btn ${active}" data-tab="${t.id}">
      <span class="nav-icon">${svgIcon(t.icon, 16)}</span>
      <span class="nav-btn-label">${esc(label)}</span>
    </button>`;
  }).join("");

  const proofIndicator = isProof
    ? `<button type="button" class="btn btn-sm" id="btnExitProof" style="min-height:32px;border-color:var(--gold);color:var(--badge-gold-text);">Exit Proof</button>`
    : "";

  const settingsActive = state.activeTab === "settings" ? "active" : "";

  return `
    <div class="workspace-shell">
      <aside class="sidebar">
        <div class="sidebar-brand">
          <div class="crest-badge" style="width:28px;height:28px;border-radius:8px;">
            ${svgIcon("shield", 14)}
          </div>
          <h1>Vahren</h1>
        </div>

        ${
          j.showGlobalSearch
            ? `<button type="button" class="nav-btn" id="btnOpenCmdPalette" style="margin-bottom:4px;">
                 <span class="nav-icon">${svgIcon("search", 15)}</span>
                 <span class="nav-btn-label">Search…</span>
                 <span class="nav-tag" style="font-size:10px;">⌘K</span>
               </button>`
            : ""
        }

        ${navHtml}

        <div class="sidebar-footer">
          <button type="button" class="nav-btn ${settingsActive}" data-tab="settings">
            <span class="nav-icon">${svgIcon("settings", 16)}</span>
            <span class="nav-btn-label">Settings</span>
          </button>
          <button type="button" class="nav-btn" id="btnLockSidebar">
            <span class="nav-icon">${svgIcon("lock", 16)}</span>
            <span class="nav-btn-label">Lock</span>
          </button>
        </div>
      </aside>

      <div class="main-col">
        <header class="aura-bar">
          <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;">
            <div class="popover-anchor">
              <button type="button" class="status-chip ${auraClass}" id="auraPill" title="${esc(
                phoneActive
                  ? s.token_dir_connected
                    ? "Click to view Mac-iPhone connection & diagnostics"
                    : "Saving privately on this Mac. Click to reconnect your iPhone or switch to Everyday mode."
                  : "Click to view security & device protection settings"
              )}">
                <span class="status-dot"></span>
                <span>${esc(auraLabel)}</span>
              </button>
              ${auraPhonePopoverHtml}
            </div>
            ${optionalLinkChipHtml}
            ${
              phoneActive && s.token_dir_connected && pendingUpgradeCount > 0
                ? `<button type="button" class="btn btn-gold btn-sm" id="btnUpgradePendingPbeeTop" title="Split these local items 2-of-2 across your Mac and iPhone" style="min-height:30px;padding:0 10px;font-size:12px;" ${state.upgradingPendingPbee ? "disabled" : ""}>${state.upgradingPendingPbee ? "Upgrading…" : `Split ${pendingUpgradeCount} Item${pendingUpgradeCount === 1 ? "" : "s"} 2-of-2`}</button>`
                : ""
            }
          </div>
          <div class="bar-right">
            ${
              state.downloadingModelId
                ? `<span class="nav-tag gold" id="auraDownloadPill" style="font-family:var(--font-mono);font-size:11px;">Downloading: ${esc(fmtDownloadProgress(state.downloadProgress))}</span>`
                : ""
            }
            ${proofIndicator}
            ${renderThemeSwitchHtml()}
          </div>
        </header>

        ${
          showPhoneBackupGuardrail
            ? `<div class="nudge-bar">
                 <span><strong>Max Security Recovery Guardrail:</strong> Your iPhone keeps its key half strictly local (never in iCloud). Save a 1-page Backup Key so losing your iPhone always leaves you with full recovery.</span>
                 <div class="nudge-actions">
                   <button type="button" class="btn btn-gold btn-sm" id="btnBannerBackupKey" style="min-height:34px;">Create Backup Key</button>
                   <button type="button" class="text-link-btn" id="btnDismissPhoneGuardrail" style="min-height:32px;font-size:12.5px;text-decoration:none;">Not now</button>
                 </div>
               </div>`
            : j.showSafetyNudge && state.activeTab !== "settings"
              ? `<div class="nudge-bar">
                   <span><strong>Protect your vault:</strong> your first private entry is saved locally. Add an encrypted backup?</span>
                   <div class="nudge-actions">
                     <button type="button" class="btn btn-gold btn-sm" id="btnNudgeIcloud" style="min-height:34px;" ${state.icloudSyncBusy ? "disabled" : ""}>${state.icloudSyncBusy ? "Setting up…" : "Turn on iCloud Backup"}</button>
                     <button type="button" class="btn btn-sm" id="btnBannerBackupKey" style="min-height:34px;">Backup Key</button>
                     <button type="button" class="text-link-btn" id="btnBannerDismiss" style="min-height:32px;font-size:12.5px;text-decoration:none;">Not now</button>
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
        ? `<span class="nav-tag gold">${isProof ? "Tier-0 PBEE" : isRemotePresence ? "2-of-2" : "USB Key"}</span>`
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

  const isConnected = Boolean(state.status && state.status.token_dir_connected);
  const detachedHtml =
    state.listSubView === "active"
      ? state.detachedPbee
          .map((stub) =>
            isConnected
              ? `
          <button type="button" class="pbee-ready-card ${state.openingRecordId === stub.id ? "opening" : ""}" data-open-pbee-id="${esc(stub.id)}" style="width:100%;text-align:left;cursor:pointer;">
            <strong>${svgIcon("shield", 14)}<span>${isRemotePresence ? "Protected Note · Tap iPhone to Open" : "Protected Note · Click to Open"}</span></strong>
            <div style="font-size:12px;color:var(--text-secondary);margin-bottom:4px;">
              ${state.openingRecordId === stub.id ? "Waiting for you to tap Approve on your iPhone…" : "Split 2-of-2 across Mac & iPhone. Click to unlock."}
            </div>
            <code class="proof-only">S_node: ${esc(stub.node_share_preview_hex)}…</code>
          </button>
        `
              : isRemotePresence
                ? `
          <button type="button" class="detached-card" data-open-pbee-id="${esc(stub.id)}" style="width:100%;text-align:left;cursor:pointer;">
            <strong>${svgIcon("lock", 14)}<span>${isProof ? "Tier-0 Sealed · iPhone Away" : "2-of-2 Note · iPhone Away"}</span></strong>
            <div style="font-size:12px;color:var(--text-secondary);margin-bottom:6px;">
              ${state.openingRecordId === stub.id ? "Reconnecting to your iPhone…" : "Open Vahren on your iPhone on the same Wi-Fi, then click to unlock."}
            </div>
            <code class="proof-only">S_node: ${esc(stub.node_share_preview_hex)}…</code>
          </button>
        `
                : `
          <div class="detached-card">
            <strong>${svgIcon("lock", 14)}<span>${isProof ? "Tier-0 Sealed · Second Half Offline" : "Locked on USB Key"}</span></strong>
            <div style="font-size:12px;color:var(--text-secondary);margin-bottom:6px;">
              Plug in your paired USB drive to view this entry.
            </div>
            <code class="proof-only">S_node: ${esc(stub.node_share_preview_hex)}…</code>
          </div>
        `
          )
          .join("")
      : "";

  return (
    detachedHtml + cardsHtml ||
    `<div class="empty-state">${
      state.listSubView === "trash"
        ? "Trash is empty."
        : "Your first note is waiting on the right."
    }</div>`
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
        <div class="proof-kv"><span>Live PQ Key Exchange</span><code>${esc(state.status.pq_transport_summary || "X-Wing (FIPS 203 ML-KEM-1024 + X25519 + PSK) ready")}</code></div>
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
  const j = computeJourney();

  const heading = isHearth
    ? isProof ? "Inner Hearth" : "Vault"
    : isFamily
      ? isProof ? "Shared Recovery" : "Shared Folder"
      : DECOY_TABS.find((t) => t.id === state.activeTab)?.label || "Notes";

  const pool = inTrash ? state.trashedRecords : state.records;
  const activeRecord = pool.find((r) => r.id === state.selectedId) || null;
  const words = state.draftBody.trim() ? state.draftBody.trim().split(/\s+/).length : 0;
  const hasAnyListItems = isDecoy
    ? state.records.length > 0 || state.trashedRecords.length > 0
    : state.records.length > 0 || state.detachedPbee.length > 0 || state.trashedRecords.length > 0;
  const showListCol = hasAnyListItems && !state.noteListCollapsed;

  const journalStartersHtml =
    !isDecoy && isHearth && !inTrash && state.records.length === 0 && !state.selectedId && !state.draftTitle.trim() && !state.draftBody.trim()
      ? `
        <div style="margin-bottom:20px;">
          ${svgVisual("vault-local", { compact: true })}
          <div class="prompt-chip-row" style="justify-content:flex-start;">
            ${JOURNAL_STARTERS.slice(0, 3).map(
              (st) => `
              <button type="button" class="prompt-chip" data-journal-starter="${st.id}">
                <span>${esc(st.title)}</span>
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
            Start your Shared Folder with a template:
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
              <strong>Personal Letter</strong>
              <span>Words for the people you trust</span>
            </button>
          </div>
        </div>
      `
      : "";

  const pbeeCheckboxHtml =
    !isDecoy && !inTrash && isHearth && state.status.token_dir_connected
      ? `<label class="pbee-toggle" style="min-height:36px;padding:0 10px;">
          <input type="checkbox" id="chkPbee" ${state.draftUsePbee ? "checked" : ""} />
          <span>${isProof ? "Tier-0 PBEE Split" : isRemotePresence ? "Require Paired Phone" : "Require USB Key"}</span>
        </label>`
      : "";

  const reflectBarHtml =
    !isDecoy && !inTrash && isHearth && (state.showVaultReflectBar || state.isStreamingAi)
      ? `<div style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-top:12px;padding:10px 12px;border-radius:12px;border:1px solid var(--border);background:var(--bg-surface);">
           ${
             state.isStreamingAi
               ? `<span style="font-size:13px;color:var(--text-secondary);flex:1;">Reflecting locally on your Mac…</span>
                  <button type="button" class="btn btn-danger btn-sm" id="btnCancelAi" style="min-height:34px;">Stop</button>`
               : `<select id="lensSelect" class="lens-select" style="min-height:34px;flex:1;" aria-label="Reflection style">
                    <option value="quiet_mirror" ${state.aiLens === "quiet_mirror" ? "selected" : ""}>Clear Mirror</option>
                    <option value="clarify_decision" ${state.aiLens === "clarify_decision" ? "selected" : ""}>Untangle a Decision</option>
                    <option value="socratic" ${state.aiLens === "socratic" ? "selected" : ""}>Ask a Deeper Question</option>
                  </select>
                  <button type="button" class="btn btn-primary btn-sm" id="btnReflect" style="min-height:34px;" ${state.busy ? "disabled" : ""}>Reflect</button>
                  <button type="button" class="icon-btn" id="btnCloseReflectBar" aria-label="Close reflection bar">${svgIcon("close", 15)}</button>`
           }
         </div>`
      : "";

  const vaultPlusMenuHtml =
    state.openPopover === "vault-plus"
      ? `<div class="popover-menu" role="menu">
           <button type="button" class="popover-item" id="btnStartVoice" role="menuitem">
             <span class="popover-item-left">${svgIcon("mic", 15)}<span>Record Voice Note</span></span>
           </button>
           <button type="button" class="popover-item" id="btnAttachFile" role="menuitem">
             <span class="popover-item-left">${svgIcon("paperclip", 15)}<span>Attach PDF or Photo…</span></span>
           </button>
           <button type="button" class="popover-item" id="btnToggleVaultDetails" role="menuitem">
             <span class="popover-item-left">${svgIcon("tag", 15)}<span>${state.vaultDetailsOpen ? "Hide Tags & Date" : "Tags & Date"}</span></span>
           </button>
           <button type="button" class="popover-item" data-edmode="${state.editorMode === "preview" ? "write" : "preview"}" role="menuitem">
             <span class="popover-item-left">${svgIcon("eye", 15)}<span>${state.editorMode === "preview" ? "Back to Edit" : "Reading View"}</span></span>
           </button>
         </div>`
      : "";

  const vaultMoreMenuHtml =
    state.openPopover === "vault-more"
      ? `<div class="popover-menu right" role="menu">
           ${
             !isDecoy && isHearth && (state.selectedId || state.draftBody.trim())
               ? `<button type="button" class="popover-item" id="btnOpenReflectBar" role="menuitem">
                    <span class="popover-item-left">${svgIcon("sparkles", 15)}<span>Reflect on Note</span></span>
                  </button>`
               : ""
           }
           ${
             !isDecoy && isHearth && state.records.length >= 2
               ? `<button type="button" class="popover-item" id="btnRefreshMemory" role="menuitem">
                    <span class="popover-item-left">${svgIcon("search", 15)}<span>Find Related Notes</span></span>
                  </button>`
               : ""
           }
           ${
             state.selectedId && !isDecoy && isHearth && j.hasHighSecurity
               ? `<button type="button" class="popover-item" id="btnNoteOpticalQr" role="menuitem">
                    <span class="popover-item-left">${svgIcon("qr", 15)}<span>Send via Camera QR</span></span>
                  </button>`
               : ""
           }
           ${
             state.selectedId && !isDecoy
               ? `<button type="button" class="popover-item" id="btnShareCounsel" role="menuitem">
                    <span class="popover-item-left">${svgIcon("shield", 15)}<span>Share Encrypted Copy…</span></span>
                  </button>`
               : ""
           }
           ${
             state.selectedId
               ? `<div class="popover-sep"></div>
                  <button type="button" class="popover-item danger" id="btnTrashEntry" role="menuitem">
                    <span class="popover-item-left">${svgIcon("trash", 15)}<span>Move to Trash</span></span>
                  </button>`
               : ""
           }
         </div>`
      : "";

  const trashOrActionHtml = inTrash
    ? state.selectedId
      ? `<div class="toolbar-left">
           <button type="button" class="btn btn-primary btn-sm" id="btnRestoreEntry">Restore Note</button>
           <button type="button" class="btn btn-danger btn-sm" id="btnShredEntry">Delete Forever…</button>
         </div>`
      : ""
    : `<div class="toolbar-left">
         <button type="button" class="btn btn-primary btn-sm" id="btnSaveEntry" style="min-height:38px;padding:0 16px;" ${state.busy ? "disabled" : ""}>
           ${state.selectedId ? "Save" : "Save Note"}
         </button>
         ${
           state.recordingVoice
             ? `<button type="button" class="btn btn-danger btn-sm" id="btnStopVoice" style="min-height:38px;">
                  <span class="voice-bar" aria-hidden="true"><span></span><span></span><span></span><span></span><span></span></span>
                  Stop &amp; Save Voice
                </button>`
             : `<div class="popover-anchor">
                  <button type="button" class="icon-btn bordered" id="btnVaultPlusMenu" title="Add voice note, file, or tags" aria-label="Add to note" aria-expanded="${state.openPopover === "vault-plus"}">
                    ${svgIcon("plus", 16)}
                  </button>
                  ${vaultPlusMenuHtml}
                </div>`
         }
         ${pbeeCheckboxHtml}
       </div>
       <div class="toolbar-right">
         <span class="word-count" id="wordCount">${words ? `${words} words` : ""}</span>
         ${
           state.selectedId || (!isDecoy && isHearth && state.draftBody.trim())
             ? `<div class="popover-anchor">
                  <button type="button" class="icon-btn" id="btnVaultMoreMenu" title="More actions" aria-label="More note actions" aria-expanded="${state.openPopover === "vault-more"}">
                    ${svgIcon("more", 16)}
                  </button>
                  ${vaultMoreMenuHtml}
                </div>`
             : ""
         }
       </div>`;

  const attachmentsHtml =
    !inTrash && state.selectedId && state.attachments.length > 0
      ? `<div class="attachments-box">
          <div class="attachments-head">
            <h3>Attachments (${state.attachments.length})</h3>
            <button type="button" class="btn btn-sm" id="btnAttachFileInline" style="min-height:32px;">+ Add</button>
          </div>
          <div class="att-list">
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
                      ? `<button type="button" class="btn btn-sm" style="min-height:32px;" data-play-att="${esc(a.id)}">${playingThis ? "Playing" : "Listen"}</button>`
                      : ""
                  }
                  <button type="button" class="btn btn-sm" style="min-height:32px;" data-download-att="${esc(a.id)}" data-att-name="${esc(a.filename)}">Save Copy…</button>
                  <button type="button" class="btn btn-danger btn-sm" style="min-height:32px;" data-delete-att="${esc(a.id)}">Remove</button>
                </div>
              </div>
            `;
              })
              .join("")}
          </div>
        </div>`
      : "";

  const streamingCardHtml = state.isStreamingAi
    ? `<div class="reflection-list">
        <div class="reflection-card">
          <div class="reflection-top">
            <div class="reflection-meta">Reflecting locally…</div>
          </div>
          <div class="reflection-body" id="streamingBody">${esc(state.streamingText || "Analyzing locally…")}</div>
        </div>
      </div>`
    : "";

  const transientHtml = state.transientGuide
    ? `<div class="reflection-list">
        <div class="reflection-card">
          <div class="reflection-top">
            <div class="reflection-meta">Reflection</div>
            <div style="display:flex;gap:8px;">
              <button type="button" class="btn btn-sm btn-primary" id="btnFollowUpGuide" style="min-height:32px;">Write Follow-Up</button>
              <button type="button" class="btn btn-sm" id="btnDismissGuide" style="min-height:32px;">Dismiss</button>
            </div>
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
                <div class="reflection-meta">${esc(rf.prompt_summary)} · ${esc(fmtDate(rf.created_at))}</div>
                ${
                  !inTrash
                    ? `<button type="button" class="icon-btn" data-del-refl="${idx}" aria-label="Remove reflection">${svgIcon("close", 14)}</button>`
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

  const relatedMemoryHtml =
    !isDecoy && isHearth && !inTrash && state.memoryDrawerOpen && state.relatedMemories && state.relatedMemories.length > 0
      ? `<div class="attachments-box">
           <div class="attachments-head">
             <h3>Related Past Notes</h3>
             <button type="button" class="icon-btn" id="btnCloseMemoryDrawer" aria-label="Close related notes">${svgIcon("close", 14)}</button>
           </div>
           <div style="display:flex;flex-direction:column;gap:8px;">
             ${state.relatedMemories
               .map(
                 (m) => `
               <div class="card" style="padding:10px 12px;margin:0;cursor:pointer;" data-open-memory="${esc(m.record_id)}">
                 <div style="display:flex;justify-content:space-between;gap:8px;">
                   <strong>${esc(m.title)}</strong>
                   <span style="font-size:11.5px;color:var(--text-muted);">${esc(m.created_utc.slice(0, 10))}</span>
                 </div>
                 <div style="font-size:12.5px;color:var(--text-secondary);margin-top:4px;">${esc(m.snippet)}</div>
               </div>`
               )
               .join("")}
           </div>
         </div>`
      : "";

  const showDetailsRow = state.vaultDetailsOpen || Boolean(state.draftTags && state.draftTags.trim());

  const bodySurfaceHtml =
    state.editorMode === "preview"
      ? `<div class="md-preview">${renderSafeMarkdown(state.draftBody)}</div>`
      : `<textarea id="entryBody" class="editor-body" placeholder="Write freely…" ${inTrash ? "readonly" : ""}>${esc(state.draftBody)}</textarea>`;

  const listColHtml = showListCol
    ? `
      <div class="entry-list-col">
        <div class="list-header">
          <div class="list-header-top">
            <h2>${esc(heading)}</h2>
            <div style="display:flex;gap:4px;align-items:center;">
              ${!isDecoy && isHearth && j.hasHighSecurity ? `<button type="button" class="icon-btn" id="btnScanOpticalSidebar" title="Scan QR from another device" aria-label="Scan QR">${svgIcon("qr", 16)}</button>` : ""}
              <button type="button" class="icon-btn bordered" id="btnNewEntry" title="New Note" aria-label="New Note">${svgIcon("plus", 16)}</button>
            </div>
          </div>
          ${
            !isDecoy && isHearth && state.records.length >= 3
              ? `<button type="button" class="btn btn-sm" id="btnWeeklyThread" style="width:100%;min-height:36px;">Weekly Reflection</button>`
              : ""
          }
          ${
            j.showTrashTab
              ? `<div class="sub-tabs" role="tablist">
                   <button type="button" class="sub-tab ${!inTrash ? "active" : ""}" style="min-height:36px;" data-subview="active">Notes (${state.records.length + state.detachedPbee.length})</button>
                   <button type="button" class="sub-tab ${inTrash ? "active" : ""}" style="min-height:36px;" data-subview="trash">Trash (${state.trashedRecords.length})</button>
                 </div>`
              : ""
          }
          ${
            j.showNoteSearch
              ? `<input id="searchInput" class="input" style="min-height:38px;" type="search" placeholder="Search notes or #tags…" value="${esc(state.searchQuery)}" />`
              : ""
          }
        </div>
        <div class="list-scroll" id="entryListScroll">
          ${buildEntryListInnerHtml()}
        </div>
      </div>`
    : "";

  return `
    <div class="journal-split ${showListCol ? "" : "single-col"}">
      ${listColHtml}

      <main class="editor-col">
        <div class="editor-inner">
          <div class="editor-header-row">
            <div style="display:flex;align-items:center;gap:8px;">
              ${
                hasAnyListItems
                  ? `<button type="button" class="icon-btn" id="btnToggleNoteList" title="${state.noteListCollapsed ? "Show note list" : "Hide note list"}" aria-label="Toggle note list">${svgIcon("sidebar", 16)}</button>`
                  : ""
              }
              ${
                isProof
                  ? `<span class="eyebrow">${isHearth ? "INNER HEARTH · INCINERATE ROOT" : "SHARED RECOVERY · 3-OF-5"}</span>`
                  : ""
              }
            </div>
            <div style="display:flex;align-items:center;gap:10px;">
              <span class="save-status ${state.dirty ? "dirty" : state.saveStatusText ? "saved" : ""}" id="saveStatus">${esc(state.saveStatusText)}</span>
              ${
                state.editorMode === "preview"
                  ? `<button type="button" class="btn btn-sm" data-edmode="write" style="min-height:32px;">Edit</button>`
                  : ""
              }
            </div>
          </div>

          ${
            state.openingRecordId
              ? `<div class="pbee-waiting-banner" style="margin-bottom:14px;">
                   <span class="wait-icon">${svgIcon("shield", 18)}</span>
                   <div>
                     <strong>Waiting for your iPhone…</strong>
                     <div style="margin-top:2px;color:var(--text-secondary);">Tap <strong>Approve</strong> on your iPhone to release the second key half and open this note.</div>
                   </div>
                 </div>`
              : ""
          }
          ${journalStartersHtml}
          ${familyStarterHtml}

          <input id="entryTitle" class="editor-title" type="text" placeholder="Title" value="${esc(state.draftTitle)}" ${inTrash ? "readonly" : ""} />

          ${
            showDetailsRow
              ? `<div class="meta-row">
                   <input id="entryDate" class="meta-input" type="date" value="${esc(state.draftDateStr)}" aria-label="Entry date" ${inTrash ? "disabled" : ""} />
                   <input id="entryTags" class="meta-input" type="text" style="flex:1;min-width:160px;" placeholder="#tags (optional)" value="${esc(state.draftTags)}" ${inTrash ? "readonly" : ""} />
                 </div>`
              : ""
          }

          ${bodySurfaceHtml}

          <div class="editor-toolbar">
            ${trashOrActionHtml}
          </div>

          ${reflectBarHtml}
          <div id="proofBoxHost">${renderProofBoxInnerHtml()}</div>
          ${attachmentsHtml}
          ${streamingCardHtml}
          ${transientHtml}
          ${reflectionsHtml}
          ${relatedMemoryHtml}
        </div>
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
      <div class="settings-inner">
        <div class="eyebrow emerald">3-OF-5 SHARED RECOVERY ENVELOPES</div>
        <h2 class="panel-title">How 3-of-5 Envelope Recovery Works</h2>
        <p class="panel-sub">
          Split access to your <strong>Shared Folder</strong> across 5 trusted people or safe places. <strong>1 or 2 envelopes reveal nothing.</strong> Any 3 combined open the Shared Folder without your password, while your private <strong>My Vault</strong> stays completely separate forever.
        </p>
        ${svgVisual("envelopes-3of5", { caption: "Any 3 of your 5 printed envelopes unlock only your Shared Folder." })}

        <div class="card" style="background:var(--bg-elevated);">
          <h3 style="margin-bottom:10px;">3 Simple Steps</h3>
          <ol style="margin:0;padding-left:20px;color:var(--text-secondary);font-size:13.5px;line-height:1.65;">
            <li><strong>Add shared records first:</strong> Put only what loved ones or executors should receive (wills, deeds, account map, instructions) inside the <strong>Notes &amp; Documents</strong> tab above.</li>
            <li><strong>Create &amp; hand out 5 envelopes below:</strong> Print each 1-page envelope sheet (includes a typed <code>VHRN-…</code> Paper Code plus optional digital <code>.vahren-shard</code> file) and give 1 to each person or safe.</li>
            <li><strong>Recover anytime with any 3 of 5:</strong> On any Mac with Vahren, open <strong>3-of-5 Envelope Recovery</strong> (on the Lock screen under <em>More</em>, or click <em>Test Recovery</em> below), enter any 3 Paper Codes or drop 3 files, and export the Shared Folder.</li>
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
      </div>
    </main>
  `;
}

function renderChatThreadListHtml() {
  const highIsolation = Boolean(
    state.status && state.status.mode === "real" && state.status.high_isolation_mode
  );
  const active = state.activeChatThread;
  const q = state.chatSearchQuery.trim().toLowerCase();
  const visibleThreads = q
    ? state.chatThreads.filter(
        (t) =>
          (t.title || "").toLowerCase().includes(q) ||
          (t.preview || "").toLowerCase().includes(q)
      )
    : state.chatThreads;
  const chatInTrash = state.chatListSubView === "trash";
  const chatPool = chatInTrash ? state.chatTrashedThreads : visibleThreads;
  return chatInTrash
    ? chatPool.length > 0
      ? chatPool
          .map(
            (t) => `
          <div class="entry-card" style="cursor:default;">
            <div class="entry-card-title">${esc(t.title || "Private Chat")}</div>
            <div class="entry-card-meta" style="margin-bottom:8px;">
              <span>${esc(fmtDate(t.updated_at))}</span>
            </div>
            <div style="display:flex;gap:6px;">
              <button type="button" class="btn btn-primary btn-sm" style="min-height:30px;padding:0 10px;font-size:12px;" data-chat-restore="${esc(t.id)}">Restore</button>
              <button type="button" class="btn btn-danger btn-sm" style="min-height:30px;padding:0 10px;font-size:12px;" data-chat-shred="${esc(t.id)}">Delete Forever</button>
            </div>
          </div>
        `
          )
          .join("")
      : `<div class="empty-state">Chat Trash is empty.</div>`
    : visibleThreads
        .map((t) => {
          const isActive = active && active.id === t.id ? "active" : "";
          const isOpening = state.openingChatId === t.id;
          const isSealed = Boolean(t.pbee_sealed);
          const preview = isOpening
            ? "Waiting for you to tap Approve on your iPhone…"
            : highIsolation
              ? isSealed
                ? "Tap Approve on iPhone to unlock"
                : "Click to open"
              : isSealed && !t.preview
                ? "Sealed across Mac & iPhone"
                : t.preview || "New conversation";
          const metaDate = t.updated_at > 0 ? fmtDate(t.updated_at) : "Tap iPhone to unlock";
          return `
            <div class="entry-card ${isActive} ${isOpening ? "pbee-ready-card opening" : ""}" data-chat-id="${esc(t.id)}" role="button" tabindex="0">
              <div class="chat-thread-card-head">
                <div class="entry-card-title">${esc(t.title || "Private Chat")}</div>
                <button type="button" class="chat-thread-del" data-chat-del="${esc(t.id)}" title="Move chat to Trash" aria-label="Delete chat">${svgIcon("close", 13)}</button>
              </div>
              <div class="entry-card-preview">${esc(preview)}</div>
              <div class="entry-card-meta">
                <span>${esc(metaDate)}</span>
                ${isSealed ? `<span class="nav-tag gold" style="font-size:10px;padding:1px 6px;">2-of-2</span>` : ""}
              </div>
            </div>
          `;
        })
        .join("");
}

function bindChatThreadCardEvents() {
  document.querySelectorAll("[data-chat-id]").forEach((card) => {
    const openThisChat = async () => {
      const tid = card.getAttribute("data-chat-id");
      if (!tid || state.chatStreaming || state.openingChatId) return;
      const summary = state.chatThreads.find((t) => t.id === tid);
      const isSealed = Boolean(summary && summary.pbee_sealed);
      const isRemote = Boolean(state.status && state.status.presence_kind === "remote");
      if (isSealed && isRemote && state.status && !state.status.token_dir_connected) {
        showToast("Looking for your paired iPhone on Wi-Fi…", "info");
        const ok = await runReconnectPairedPhone({ silent: true });
        if (!ok) {
          showToast(
            "Could not reach your paired iPhone. Open Vahren on your iPhone on the same Wi-Fi, then click this chat again.",
            "error"
          );
          return;
        }
      }
      try {
        state.ephemeralChatMode = false;
        state.ephemeralMessages = [];
        state.ephemeralUseMemory = false;
        state.ephemeralPinnedIds = [];
        if (isSealed) {
          state.activeChatThread = null;
          state.openingChatId = tid;
          render();
        }
        state.activeChatThread = await invoke("open_chat_thread", { threadId: tid });
        state.openingChatId = null;
        skipNextChatScrollRestore = true;
        if (state.attachableNotes.length === 0) {
          state.attachableNotes = await invoke("list_attachable_vault_notes").catch(() => []);
        }
        render();
      } catch (err) {
        state.openingChatId = null;
        showToast(String(err), "error");
        render();
      }
    };
    card.addEventListener("click", (e) => {
      if (e.target.closest("[data-chat-del]")) return;
      openThisChat();
    });
    card.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        if (e.target.closest("[data-chat-del]")) return;
        e.preventDefault();
        openThisChat();
      }
    });
  });

  document.querySelectorAll("[data-chat-del]").forEach((btn) => {
    btn.addEventListener("click", async (e) => {
      e.stopPropagation();
      const tid = btn.getAttribute("data-chat-del");
      if (!tid || state.chatStreaming) return;
      state.openPopover = null;
      const myEpoch = sessionEpoch;
      try {
        await invoke("delete_chat_thread", { threadId: tid, permanent: false });
        if (state.activeChatThread && state.activeChatThread.id === tid) {
          state.activeChatThread = null;
        }
        await loadChatThreads({ keepActive: true, autoSelectFirst: false });
        scheduleIcloudSync();
        render();
        showToast("Chat moved to Trash.", "info", {
          label: "Undo",
          onClick: async () => {
            if (myEpoch !== sessionEpoch || !state.status || !state.status.unlocked) return;
            try {
              await invoke("restore_entry", { chamber: "inner-hearth", recordId: tid });
              state.activeTab = "chat";
              state.chatListSubView = "active";
              await loadChatThreads({ keepActive: false, autoSelectFirst: false });
              state.activeChatThread = await invoke("open_chat_thread", { threadId: tid }).catch(() => null);
              scheduleIcloudSync();
              render();
              showToast("Chat restored.", "success");
            } catch (err2) {
              showToast(String(err2), "error");
            }
          },
        });
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });
}

function updateChatThreadListOnly() {
  const listEl = document.getElementById("chatThreadListScroll");
  if (!listEl) return;
  listEl.innerHTML = renderChatThreadListHtml();
  bindChatThreadCardEvents();
}

function renderChatWorkspace() {
  const highIsolation = Boolean(
    state.status && state.status.mode === "real" && state.status.high_isolation_mode
  );
  const j = computeJourney();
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
  const homeBoxReady = Boolean(state.homeBoxAiStatus && state.homeBoxAiStatus.available);

  let readinessHtml = "";
  if (isDownloading) {
    const dlSpec = lm && lm.models ? lm.models.find((m) => m.id === state.downloadingModelId) : null;
    readinessHtml = `
      <div class="chat-readiness-strip">
        <div style="flex:1;min-width:220px;">
          <strong>Downloading ${esc(dlSpec ? dlSpec.display_name : "local model")}…</strong>
          <div style="display:flex;align-items:center;gap:10px;margin-top:6px;">
            <div class="strength-track" style="flex:1;"><div class="strength-fill" id="dlProgressFill" style="width:${dlProg ? dlProg.pct : 2}%;background:var(--gold);"></div></div>
            <span id="dlProgressLabel" style="font-family:var(--font-mono);font-size:11.5px;">${esc(fmtDownloadProgress(dlProg))}</span>
          </div>
        </div>
        <button type="button" class="btn btn-sm" id="btnCancelModelDlChat" style="min-height:34px;">Pause</button>
      </div>
    `;
  } else if (pausedChatModel && !afAvailable && !localReady) {
    const resumePct = Math.min(
      99,
      Math.round((pausedChatModel.partial_bytes * 100) / Math.max(1, pausedChatModel.approx_bytes))
    );
    readinessHtml = `
      <div class="chat-readiness-strip">
        <div>
          <strong>Paused download (${resumePct}%)</strong> · ${esc(pausedChatModel.display_name)}
        </div>
        <div style="display:flex;gap:8px;">
          <button type="button" class="btn btn-gold btn-sm" id="btnChatDownloadStart" data-model-id="${esc(pausedChatModel.id)}" style="min-height:34px;">Resume</button>
          <button type="button" class="btn btn-danger btn-sm" id="btnChatDiscardPartial" data-model-id="${esc(pausedChatModel.id)}" style="min-height:34px;">Discard</button>
        </div>
      </div>
    `;
  } else if (state.chatTier === "on_device_silicon" && !localReady && installedChatModels.length > 0) {
    const startTarget = installedChatModels[0];
    readinessHtml = `
      <div class="chat-readiness-strip">
        <div><strong>${esc(startTarget.display_name)}</strong> is installed and ready offline.</div>
        <button type="button" class="btn btn-gold btn-sm" id="btnChatStartInstalled" data-model-id="${esc(startTarget.id)}" style="min-height:34px;" ${state.busy ? "disabled" : ""}>
          ${state.busy ? "Starting…" : "Start Model"}
        </button>
      </div>
    `;
  } else if (state.chatTier === "home_box_lan" && !homeBoxReady && j.hasHomeBox) {
    readinessHtml = `
      <div class="chat-readiness-strip">
        <div><strong>Home Server AI</strong> is not connected yet.</div>
        <button type="button" class="btn btn-gold btn-sm" id="btnProbeHomeBoxAi" style="min-height:34px;" ${state.homeBoxProbing ? "disabled" : ""}>
          ${state.homeBoxProbing ? "Checking…" : "Connect"}
        </button>
      </div>
    `;
  }

  const chatInTrash = state.chatListSubView === "trash";
  const showChatTrashTab = state.chatTrashedThreads.length > 0 || chatInTrash;
  const threadListHtml = renderChatThreadListHtml();

  const activePayload = active && active.payload ? active.payload : null;
  const isEphemeral = Boolean(state.ephemeralChatMode);
  const useMem = isEphemeral
    ? Boolean(state.ephemeralUseMemory)
    : activePayload
      ? Boolean(activePayload.use_vault_memory)
      : false;
  const pinnedIds = isEphemeral
    ? Array.isArray(state.ephemeralPinnedIds)
      ? state.ephemeralPinnedIds
      : []
    : activePayload && Array.isArray(activePayload.pinned_record_ids)
      ? activePayload.pinned_record_ids
      : [];

  const activeEngineText =
    state.chatTier === "apple_foundation"
      ? afAvailable
        ? "Built-in Apple AI · Offline"
        : "Offline AI"
      : state.chatTier === "home_box_lan"
        ? homeBoxReady
          ? `Home Server · ${fmtModelLabel(state.homeBoxAiStatus.active_model, "Local AI")}`
          : "Home Server AI"
        : localReady
          ? fmtModelLabel((lm && lm.running_custom_model_name) || ai.active_model, "Local AI")
          : "Setup Needed";

  const hasMultipleEngines =
    (afAvailable ? 1 : 0) + (localReady || installedChatModels.length > 0 ? 1 : 0) + (j.hasHomeBox ? 1 : 0) > 1;

  const messages = isEphemeral
    ? state.ephemeralMessages || []
    : activePayload && Array.isArray(activePayload.messages)
      ? activePayload.messages
      : [];
  const needsFirstModelSetup =
    !afAvailable && !localReady && installedChatModels.length === 0 && !isDownloading && state.chatTier !== "home_box_lan";

  let messagesHtml = "";
  if (state.openingChatId) {
    messagesHtml = `
      <div class="chat-empty-minimal">
        <div class="pbee-waiting-banner" style="max-width:460px;text-align:left;">
          <span class="wait-icon">${svgIcon("shield", 20)}</span>
          <div>
            <strong>Waiting for your iPhone…</strong>
            <div style="margin-top:3px;color:var(--text-secondary);">Tap <strong>Approve</strong> on your iPhone to release the second key half and open this 2-of-2 chat.</div>
          </div>
        </div>
      </div>
    `;
  } else if (messages.length === 0 && !state.chatStreaming) {
    const setupBlock = needsFirstModelSetup
      ? `<div class="chat-setup-card">
           <strong style="display:block;font-size:14.5px;margin-bottom:4px;">Enable Offline AI</strong>
           <p style="margin:0 0 12px;font-size:13px;color:var(--text-secondary);">
             Download one verified model once. After that, every chat runs 100% offline on your Mac.
           </p>
           <div style="display:flex;gap:8px;flex-wrap:wrap;">
             <button type="button" class="btn btn-gold btn-sm" id="btnChatDownloadStart" data-model-id="${esc(starterModel ? starterModel.id : recModelId)}" style="min-height:38px;">
               Download Fast Starter (${esc(starterModel ? fmtBytes(starterModel.approx_bytes) : "1.3 GB")})
             </button>
             ${
               recModel && (!starterModel || recModel.id !== starterModel.id)
                 ? `<button type="button" class="btn btn-sm" id="btnChatDownloadFastStarter" data-model-id="${esc(recModel.id)}" style="min-height:38px;">
                      ${esc(recModel.display_name.split(" (")[0])} (${esc(fmtBytes(recModel.approx_bytes))})
                    </button>`
                 : ""
             }
           </div>
         </div>`
      : "";

    messagesHtml = `
      <div class="chat-empty-minimal">
        ${svgVisual("local-ai", { compact: true })}
        <h2>${isEphemeral ? "Ephemeral chat (memory only)." : "Ask anything privately."}</h2>
        <p>${
          isEphemeral
            ? "Zero writes to your vault or iCloud. Clears completely when burned or locked."
            : "Runs on your hardware. Never leaves your Mac."
        }</p>
        <div class="prompt-chip-row">
          ${CHAT_STARTERS.map(
            (st, idx) => `
            <button type="button" class="prompt-chip" data-chat-starter="${idx}">
              <span>${esc(st.title)}</span>
            </button>
          `
          ).join("")}
        </div>
        ${setupBlock}
      </div>
    `;
  } else {
    messagesHtml = messages
      .map((m) => {
        const isUser = m.role === "user";
        const contentHtml = isUser ? esc(m.content) : renderSafeMarkdown(m.content);
        const cites = Array.isArray(m.citations) ? m.citations : [];
        const citationsHtml =
          cites.length > 0
            ? `<div class="chat-citations-row">
                ${cites
                  .map(
                    (c) => `
                  <button type="button" class="chat-citation-pill" data-jump-note="${esc(c.record_id)}" title="${esc(c.snippet || "")}">
                    <span>${esc(c.title)}</span>
                  </button>
                `
                  )
                  .join("")}
              </div>`
            : "";
        const metaHtml = isUser
          ? ""
          : `<div class="chat-msg-meta">
               <span>${esc(m.model || "Local AI")}${isEphemeral ? " · Memory only" : ""}</span>
               <button type="button" class="text-link-btn" style="min-height:auto;padding:0 4px;font-size:11.5px;text-decoration:none;" data-copy-msg="${esc(m.id)}">Copy</button>
               ${
                 !isEphemeral
                   ? `<button type="button" class="text-link-btn" style="min-height:auto;padding:0 4px;font-size:11.5px;text-decoration:none;" data-promote-msg="${esc(m.id)}">Save to Vault</button>`
                   : ""
               }
             </div>`;
        return `
          <div class="chat-msg-row ${isUser ? "user" : "assistant"}">
            <div class="chat-bubble">${contentHtml}${citationsHtml}</div>
            ${metaHtml}
          </div>
        `;
      })
      .join("");

    if (state.chatStreaming) {
      messagesHtml += `
        <div class="chat-msg-row assistant">
          <div class="chat-bubble" id="chatStreamingBody">
            ${state.chatStreamingText ? renderSafeMarkdown(state.chatStreamingText) : `<span style="color:var(--text-muted);">Thinking locally…</span>`}
          </div>
        </div>
      `;
    }
  }

  const contextChipsHtml =
    pinnedIds.length > 0 || useMem
      ? `<div class="chat-pinned-bar">
           ${
             useMem
               ? `<button type="button" class="chat-citation-pill" id="btnToggleVaultMemoryChip" style="border-color:var(--emerald);color:var(--badge-emerald-text);">
                    ${svgIcon("check", 12)}<span>Vault Memory On</span>
                  </button>`
               : ""
           }
           ${pinnedIds
             .map((pid) => {
               const meta = state.attachableNotes.find((n) => n.id === pid);
               const label = meta ? meta.title : pid.slice(0, 10);
               return `<button type="button" class="chat-citation-pill" data-unpin-note="${esc(pid)}" title="Remove note">${esc(label)} ${svgIcon("close", 11)}</button>`;
             })
             .join("")}
         </div>`
      : "";

  const chatPlusMenuHtml =
    state.openPopover === "chat-plus"
      ? `<div class="popover-menu" role="menu">
           <button type="button" class="popover-item" id="btnChatAttachNotes" role="menuitem">
             <span class="popover-item-left">${svgIcon("paperclip", 15)}<span>Attach Notes to This Chat</span></span>
             ${pinnedIds.length ? `<span class="nav-tag">${pinnedIds.length}</span>` : ""}
           </button>
           <button type="button" class="popover-item" id="btnToggleVaultMemory" role="menuitem">
             <span class="popover-item-left">
               ${svgIcon("sparkles", 15)}
               <span>Vault Memory<small style="display:block;font-size:11px;color:var(--text-muted);font-weight:400;">Auto-reference your notes</small></span>
             </span>
             <span class="nav-tag ${useMem ? "emerald" : ""}">${highIsolation ? "Paused" : useMem ? "On" : "Off"}</span>
           </button>
         </div>`
      : "";

  const chatEngineMenuHtml =
    state.openPopover === "chat-engine"
      ? `<div class="popover-menu down right" role="menu" style="min-width:250px;">
           ${
             afAvailable
               ? `<button type="button" class="popover-item" data-pick-tier="apple_foundation" role="menuitem">
                    <span>Built-in Apple AI<small style="display:block;font-size:11px;color:var(--text-muted);font-weight:400;">0-byte offline on this Mac</small></span>
                    ${state.chatTier === "apple_foundation" ? svgIcon("check", 14) : ""}
                  </button>`
               : ""
           }
           ${
             installedChatModels.length > 0
               ? installedChatModels
                   .map((m) => {
                     const isRunningThis = Boolean(lm && lm.running_model_id === m.id && state.chatTier === "on_device_silicon" && localReady);
                     return `<button type="button" class="popover-item" data-switch-installed-model="${esc(m.id)}" role="menuitem" ${state.busy ? "disabled" : ""}>
                       <span>${esc(m.display_name.split(" (")[0])}<small style="display:block;font-size:11px;color:var(--text-muted);font-weight:400;">${isRunningThis ? "Running on Apple Silicon Metal" : "Installed · Click to run offline"}</small></span>
                       ${isRunningThis ? svgIcon("check", 14) : ""}
                     </button>`;
                   })
                   .join("")
               : ""
           }
           ${
             lm && lm.running_custom_model_name
               ? `<button type="button" class="popover-item" data-pick-tier="on_device_silicon" role="menuitem">
                    <span>${esc(fmtModelLabel(lm.running_custom_model_name, "Custom Model"))}<small style="display:block;font-size:11px;color:var(--text-muted);font-weight:400;">Custom GGUF on Metal</small></span>
                    ${state.chatTier === "on_device_silicon" ? svgIcon("check", 14) : ""}
                  </button>`
               : ""
           }
           ${
             j.hasHomeBox
               ? `<button type="button" class="popover-item" data-pick-tier="home_box_lan" role="menuitem">
                    <span>Home Server AI<small style="display:block;font-size:11px;color:var(--text-muted);font-weight:400;">Private LAN GPU offload</small></span>
                    ${state.chatTier === "home_box_lan" ? svgIcon("check", 14) : ""}
                  </button>`
               : ""
           }
           <div class="popover-sep"></div>
           <button type="button" class="popover-item" id="btnChatManageModels" role="menuitem">
             <span class="popover-item-left">${svgIcon("settings", 14)}<span>Manage Offline Models…</span></span>
           </button>
         </div>`
      : "";

  const chatMoreMenuHtml =
    state.openPopover === "chat-more"
      ? `<div class="popover-menu down right" role="menu">
           <button type="button" class="popover-item" id="btnNewChatFromMenu" role="menuitem">
             <span class="popover-item-left">${svgIcon("plus", 15)}<span>New Chat</span></span>
           </button>
           ${
             hasMultipleEngines
               ? `<div class="popover-sep"></div>
                  ${
                    afAvailable
                      ? `<button type="button" class="popover-item" data-pick-tier="apple_foundation" role="menuitem">
                           <span>Built-in Apple AI</span>
                           ${state.chatTier === "apple_foundation" ? svgIcon("check", 14) : ""}
                         </button>`
                      : ""
                  }
                  ${
                    localReady || installedChatModels.length > 0
                      ? `<button type="button" class="popover-item" data-pick-tier="on_device_silicon" role="menuitem">
                           <span>Local Mac Model</span>
                           ${state.chatTier === "on_device_silicon" ? svgIcon("check", 14) : ""}
                         </button>`
                      : ""
                  }
                  ${
                    j.hasHomeBox
                      ? `<button type="button" class="popover-item" data-pick-tier="home_box_lan" role="menuitem">
                           <span>Home Server AI</span>
                           ${state.chatTier === "home_box_lan" ? svgIcon("check", 14) : ""}
                         </button>`
                      : ""
                  }`
               : ""
           }
           ${
             active && messages.length > 0
               ? `<div class="popover-sep"></div>
                  <button type="button" class="popover-item" id="btnChatSealCounsel" role="menuitem">
                    <span class="popover-item-left">${svgIcon("shield", 15)}<span>Share Encrypted Copy…</span></span>
                  </button>`
               : ""
           }
           ${
             active
               ? `<button type="button" class="popover-item danger" data-chat-del="${esc(active.id)}" role="menuitem">
                    <span class="popover-item-left">${svgIcon("trash", 15)}<span>Move to Trash</span></span>
                  </button>`
               : ""
           }
         </div>`
      : "";

  const showChatTopBar = true;
  const showChatListCol = (j.chatCount > 0 || showChatTrashTab) && !state.chatListCollapsed;

  const ephemeralBannerHtml = isEphemeral
    ? `<div class="ephemeral-banner">
         <span class="ephemeral-banner-left">
           ${svgIcon("flame", 15)}
           <span><strong>Ephemeral Chat (RAM Only):</strong> Nothing is written to your vault database or synced to iCloud.</span>
         </span>
         <div style="display:flex;gap:8px;align-items:center;">
           ${
             (state.ephemeralMessages || []).length > 0
               ? `<button type="button" class="btn btn-danger btn-sm" id="btnBurnEphemeral" style="min-height:30px;padding:0 10px;font-size:12px;">Burn Now</button>`
               : ""
           }
           <button type="button" class="btn btn-sm" id="btnExitEphemeral" style="min-height:30px;padding:0 10px;font-size:12px;">Exit Ephemeral</button>
         </div>
       </div>`
    : "";

  const listColHtml = showChatListCol
    ? `
      <section class="entry-list-col">
        <div class="list-header">
          <div class="list-header-top">
            <h2>Chats</h2>
            <button type="button" class="icon-btn bordered" id="btnNewChatThread" title="New Chat" aria-label="New Chat">${svgIcon("plus", 16)}</button>
          </div>
          ${
            showChatTrashTab
              ? `<div class="sub-tabs" role="tablist">
                   <button type="button" class="sub-tab ${!chatInTrash ? "active" : ""}" style="min-height:36px;" data-chat-subview="active">Chats (${state.chatThreads.length})</button>
                   <button type="button" class="sub-tab ${chatInTrash ? "active" : ""}" style="min-height:36px;" data-chat-subview="trash">Trash (${state.chatTrashedThreads.length})</button>
                 </div>`
              : ""
          }
          ${
            !chatInTrash && (j.chatCount >= 4 || Boolean(state.chatSearchQuery))
              ? `<input id="chatSearchInput" class="input" style="min-height:38px;" type="search" value="${esc(state.chatSearchQuery)}" placeholder="Search chats…" />`
              : ""
          }
        </div>
        <div class="list-scroll" id="chatThreadListScroll">
          ${threadListHtml}
        </div>
      </section>`
    : "";

  return `
    <div class="chat-workspace ${showChatListCol ? "" : "single-col"}">
      ${listColHtml}

      <main class="chat-stage">
        ${
          showChatTopBar
            ? `<div class="chat-toolbar">
                 <div class="chat-toolbar-left">
                   ${
                     j.chatCount > 0
                       ? `<button type="button" class="icon-btn" id="btnToggleChatList" title="${state.chatListCollapsed ? "Show chats" : "Hide chats"}" aria-label="Toggle chats list">${svgIcon("sidebar", 16)}</button>`
                       : ""
                   }
                   ${
                     isEphemeral
                       ? `<span style="font-family:var(--font-serif);font-size:17px;font-weight:600;padding-left:4px;">Ephemeral Chat</span>`
                       : active
                         ? `<input id="chatThreadTitle" class="chat-title-input" type="text" value="${esc(active.title || "Private Chat")}" placeholder="Chat title…" />`
                         : `<span style="font-family:var(--font-serif);font-size:17px;font-weight:600;padding-left:4px;">Private Chat</span>`
                   }
                 </div>
                 <div class="chat-toolbar-controls">
                   <button type="button" class="ephemeral-toggle ${isEphemeral ? "active" : ""}" id="btnToggleEphemeral" title="Zero-disk RAM-only chat (never saved or synced)" aria-pressed="${isEphemeral}">
                     ${svgIcon("flame", 13)}
                     <span>${isEphemeral ? "Ephemeral On" : "Ephemeral"}</span>
                   </button>
                   <div class="popover-anchor">
                     <button type="button" class="chat-engine-btn" id="btnChatEnginePicker" title="Switch offline AI model" aria-expanded="${state.openPopover === "chat-engine"}">
                       <span>${esc(activeEngineText)}</span>
                       <span style="opacity:0.65;font-size:10px;">▾</span>
                     </button>
                     ${chatEngineMenuHtml}
                   </div>
                   <div class="popover-anchor">
                     <button type="button" class="icon-btn" id="btnChatMoreMenu" title="Chat options" aria-label="Chat options" aria-expanded="${state.openPopover === "chat-more"}">
                       ${svgIcon("more", 16)}
                     </button>
                     ${chatMoreMenuHtml}
                   </div>
                 </div>
               </div>`
            : ""
        }

        ${ephemeralBannerHtml}
        ${readinessHtml}

        <div class="chat-messages" id="chatMessagesScroll">
          ${messagesHtml}
        </div>

        <div class="chat-composer-wrap">
          ${contextChipsHtml}
          <form id="chatComposerForm" class="chat-composer-shell">
            ${
              j.vaultAiUnlocked
                ? `<div class="popover-anchor">
                     <button type="button" class="icon-btn" id="btnChatPlusMenu" title="Attach note or turn on Vault Memory" aria-label="Add vault context" aria-expanded="${state.openPopover === "chat-plus"}">
                       ${svgIcon("plus", 17)}
                     </button>
                     ${chatPlusMenuHtml}
                   </div>`
                : ""
            }
            <textarea id="chatPromptInput" rows="1" placeholder="Ask anything privately…" ${state.chatStreaming ? "disabled" : ""}>${esc(state.chatPromptDraft)}</textarea>
            ${
              state.chatStreaming
                ? `<button type="button" class="send-circle-btn stop" id="btnChatStop" title="Stop generating" aria-label="Stop generating">${svgIcon("stop", 14)}</button>`
                : `<button type="submit" class="send-circle-btn" id="btnChatSend" title="Send message" aria-label="Send message">${svgIcon("arrow-up", 17)}</button>`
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
  const createNewChatAction = async (allowLocalFallback = false) => {
    state.openPopover = null;
    state.ephemeralChatMode = false;
    state.ephemeralMessages = [];
    state.ephemeralUseMemory = false;
    state.ephemeralPinnedIds = [];
    state.chatListSubView = "active";
    try {
      const created = await invoke("create_chat_thread", {
        title: "New Private Chat",
        modelHint: null,
        useVaultMemory: false,
        allowLocalFallback,
      });
      state.activeChatThread = created;
      state.chatPromptDraft = "";
      skipNextChatScrollRestore = true;
      state.status = await invoke("vault_status").catch(() => state.status);
      await loadChatThreads({ keepActive: true, autoSelectFirst: false });
      render();
      document.getElementById("chatPromptInput")?.focus();
    } catch (err) {
      if (!allowLocalFallback && isIphoneOfflineChoiceError(err)) {
        openIphoneOfflineChoiceModal(
          () => createNewChatAction(true),
          () => createNewChatAction(false)
        );
      } else {
        showToast(String(err), "error");
      }
    }
  };
  document.getElementById("btnNewChatThread")?.addEventListener("click", () => createNewChatAction(true));
  document.getElementById("btnNewChatFromMenu")?.addEventListener("click", () => createNewChatAction(true));

  document.getElementById("btnToggleEphemeral")?.addEventListener("click", () => {
    if (state.chatStreaming) return;
    state.openPopover = null;
    if (state.ephemeralChatMode) {
      const hadMsgs = state.ephemeralMessages.length > 0;
      state.ephemeralChatMode = false;
      state.ephemeralMessages = [];
      state.ephemeralUseMemory = false;
      state.ephemeralPinnedIds = [];
      if (hadMsgs) {
        showToast("Exited Ephemeral Chat and cleared RAM buffer.", "info");
      }
    } else {
      state.ephemeralChatMode = true;
      state.ephemeralMessages = [];
      state.ephemeralUseMemory = false;
      state.ephemeralPinnedIds = [];
      skipNextChatScrollRestore = true;
    }
    render();
    document.getElementById("chatPromptInput")?.focus();
  });

  document.getElementById("btnBurnEphemeral")?.addEventListener("click", () => {
    if (state.chatStreaming) return;
    state.ephemeralMessages = [];
    state.chatPromptDraft = "";
    render();
    showToast("Ephemeral chat burned from RAM. Zero disk traces written.", "info");
    document.getElementById("chatPromptInput")?.focus();
  });

  document.getElementById("btnExitEphemeral")?.addEventListener("click", () => {
    if (state.chatStreaming) return;
    const hadMsgs = state.ephemeralMessages.length > 0;
    state.ephemeralChatMode = false;
    state.ephemeralMessages = [];
    state.ephemeralUseMemory = false;
    state.ephemeralPinnedIds = [];
    render();
    if (hadMsgs) {
      showToast("Exited Ephemeral Chat and cleared RAM buffer.", "info");
    }
  });

  document.querySelectorAll("[data-chat-subview]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.chatListSubView = btn.getAttribute("data-chat-subview") === "trash" ? "trash" : "active";
      render();
    });
  });

  document.querySelectorAll("[data-chat-restore]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const tid = btn.getAttribute("data-chat-restore");
      if (!tid || state.chatStreaming) return;
      try {
        await invoke("restore_entry", { chamber: "inner-hearth", recordId: tid });
        await loadChatThreads({ keepActive: false, autoSelectFirst: false });
        state.activeChatThread = await invoke("open_chat_thread", { threadId: tid }).catch(() => null);
        if (state.chatTrashedThreads.length === 0) state.chatListSubView = "active";
        scheduleIcloudSync();
        showToast("Chat restored.", "success");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  document.querySelectorAll("[data-chat-shred]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const tid = btn.getAttribute("data-chat-shred");
      if (!tid || state.chatStreaming) return;
      try {
        await invoke("delete_chat_thread", { threadId: tid, permanent: true });
        await loadChatThreads({ keepActive: true, autoSelectFirst: false });
        if (state.chatTrashedThreads.length === 0) state.chatListSubView = "active";
        scheduleIcloudSync();
        showToast("Chat permanently deleted.", "info");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  document.getElementById("btnToggleChatList")?.addEventListener("click", () => {
    state.chatListCollapsed = !state.chatListCollapsed;
    state.openPopover = null;
    render();
  });

  document.getElementById("btnChatPlusMenu")?.addEventListener("click", (e) => {
    e.stopPropagation();
    state.openPopover = state.openPopover === "chat-plus" ? null : "chat-plus";
    render();
  });

  document.getElementById("btnChatEnginePicker")?.addEventListener("click", (e) => {
    e.stopPropagation();
    state.openPopover = state.openPopover === "chat-engine" ? null : "chat-engine";
    render();
  });

  document.getElementById("btnChatManageModels")?.addEventListener("click", () => {
    state.openPopover = null;
    state.activeTab = "settings";
    state.settingsPage = "ai-models";
    render();
  });

  document.querySelectorAll("[data-switch-installed-model]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const modelId = btn.getAttribute("data-switch-installed-model");
      if (!modelId) return;
      state.openPopover = null;
      const alreadyRunning = Boolean(
        state.localModels &&
          state.localModels.running_model_id === modelId &&
          state.aiStatus &&
          state.aiStatus.available
      );
      if (alreadyRunning) {
        state.chatTier = "on_device_silicon";
        state.chatTierManual = true;
        render();
        return;
      }
      state.busy = true;
      render();
      try {
        showToast("Starting local model on Apple Silicon Metal…", "info");
        state.localModels = await invoke("start_managed_local_ai", { modelId });
        state.aiStatus = await invoke("probe_local_ai");
        state.chatTier = "on_device_silicon";
        state.chatTierManual = true;
        const spec = state.localModels?.models?.find((m) => m.id === modelId);
        showToast(`${spec ? spec.display_name.split(" (")[0] : "Local model"} ready offline.`, "success");
      } catch (err) {
        showToast(String(err), "error");
      } finally {
        state.busy = false;
        render();
      }
    });
  });

  document.getElementById("btnChatMoreMenu")?.addEventListener("click", (e) => {
    e.stopPropagation();
    state.openPopover = state.openPopover === "chat-more" ? null : "chat-more";
    render();
  });

  document.querySelectorAll("[data-pick-tier]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      state.chatTier = btn.getAttribute("data-pick-tier");
      state.chatTierManual = true;
      state.openPopover = null;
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
  });

  document.getElementById("chatSearchInput")?.addEventListener("input", (e) => {
    state.chatSearchQuery = e.target.value;
    updateChatThreadListOnly();
  });

  bindChatThreadCardEvents();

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
          ? `Home Box GPU ready (${fmtModelLabel(state.homeBoxAiStatus.active_model, "local model")}).`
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
          ? `Connected to ${fmtModelLabel(state.aiStatus.active_model, "local AI")}.`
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

  const toggleVaultMemAction = async (allowLocalFallback = false) => {
    state.openPopover = null;
    if (state.ephemeralChatMode) {
      state.ephemeralUseMemory = !state.ephemeralUseMemory;
      render();
      return;
    }
    try {
      if (!state.activeChatThread) {
        state.activeChatThread = await invoke("create_chat_thread", {
          title: "New Private Chat",
          modelHint: null,
          useVaultMemory: true,
          allowLocalFallback,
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
      state.status = await invoke("vault_status").catch(() => state.status);
      await loadChatThreads({ keepActive: true, autoSelectFirst: false });
      render();
    } catch (err) {
      if (!allowLocalFallback && isIphoneOfflineChoiceError(err)) {
        openIphoneOfflineChoiceModal(
          () => toggleVaultMemAction(true),
          () => toggleVaultMemAction(false)
        );
      } else {
        showToast(String(err), "error");
      }
    }
  };
  document.getElementById("btnToggleVaultMemory")?.addEventListener("click", () => toggleVaultMemAction(true));
  document.getElementById("btnToggleVaultMemoryChip")?.addEventListener("click", () => toggleVaultMemAction(true));

  const openChatAttachNotesAction = async (allowLocalFallback = false) => {
    state.openPopover = null;
    try {
      if (state.ephemeralChatMode) {
        state.attachableNotes = await invoke("list_attachable_vault_notes");
        openModal({
          type: "chat_pin_notes",
          selectedIds: [...(state.ephemeralPinnedIds || [])],
        });
        return;
      }
      if (!state.activeChatThread) {
        state.activeChatThread = await invoke("create_chat_thread", {
          title: "New Private Chat",
          modelHint: null,
          useVaultMemory: false,
          allowLocalFallback,
        });
      }
      state.attachableNotes = await invoke("list_attachable_vault_notes");
      openModal({
        type: "chat_pin_notes",
        selectedIds: [...(state.activeChatThread.payload?.pinned_record_ids || [])],
      });
    } catch (err) {
      if (!allowLocalFallback && isIphoneOfflineChoiceError(err)) {
        openIphoneOfflineChoiceModal(
          () => openChatAttachNotesAction(true),
          () => openChatAttachNotesAction(false)
        );
      } else {
        showToast(String(err), "error");
      }
    }
  };
  document.getElementById("btnChatAttachNotes")?.addEventListener("click", () => openChatAttachNotesAction(true));

  document.querySelectorAll("[data-unpin-note]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const pid = btn.getAttribute("data-unpin-note");
      if (state.ephemeralChatMode) {
        state.ephemeralPinnedIds = (state.ephemeralPinnedIds || []).filter((id) => id !== pid);
        render();
        return;
      }
      if (!state.activeChatThread) return;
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
      const sourceList = state.ephemeralChatMode
        ? state.ephemeralMessages || []
        : state.activeChatThread?.payload?.messages || [];
      const msg = sourceList.find((m) => m.id === mid);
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
        state.attachableNotes = await invoke("list_attachable_vault_notes").catch(() => state.attachableNotes);
        scheduleIcloudSync();
        showToast(`Saved "${rec.title}" to Vault. You can now attach notes in Chat.`, "success");
        render();
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  });

  document.getElementById("btnChatStop")?.addEventListener("click", () => {
    invoke("cancel_local_ai").catch(() => {});
  });

  const promptInput = document.getElementById("chatPromptInput");
  if (promptInput) {
    let resizeRaf = null;
    let lastComposerH = "";
    const syncComposerHeight = () => {
      promptInput.style.height = "auto";
      const nextH = `${Math.min(180, Math.max(36, promptInput.scrollHeight))}px`;
      if (nextH !== lastComposerH || promptInput.style.height !== nextH) {
        promptInput.style.height = nextH;
        lastComposerH = nextH;
      }
    };
    syncComposerHeight();
    promptInput.addEventListener("input", (e) => {
      state.chatPromptDraft = e.target.value;
      if (resizeRaf === null) {
        resizeRaf = requestAnimationFrame(() => {
          resizeRaf = null;
          syncComposerHeight();
        });
      }
    });
    promptInput.addEventListener("keydown", (e) => {
      if (e.key === "Enter" && !e.shiftKey) {
        e.preventDefault();
        document.getElementById("chatComposerForm")?.requestSubmit();
      }
    });
  }

  document.getElementById("chatComposerForm")?.addEventListener("submit", async (e) => {
    e.preventDefault();
    if (state.chatStreaming) return;
    const text = (state.chatPromptDraft || "").trim();
    if (!text) return;

    const homeBoxUrl =
      state.chatTier === "home_box_lan"
        ? (state.syncConfig && state.syncConfig.relay_url) || state.syncRelayDraft || null
        : null;

    if (state.ephemeralChatMode) {
      const priorHistory = (state.ephemeralMessages || []).map((m) => ({
        role: m.role,
        content: m.content,
      }));
      const nowSec = Math.floor(Date.now() / 1000);
      state.ephemeralMessages = [
        ...(state.ephemeralMessages || []),
        {
          id: `eph-u-${Date.now()}`,
          role: "user",
          content: text,
          created_at: nowSec,
          citations: [],
        },
      ];
      state.chatPromptDraft = "";
      state.chatStreaming = true;
      state.chatStreamingText = "";
      skipNextChatScrollRestore = true;
      render();
      try {
        const res = await invoke("send_ephemeral_chat_streaming", {
          prompt: text,
          history: priorHistory,
          useVaultMemory: Boolean(state.ephemeralUseMemory),
          pinnedRecordIds: state.ephemeralPinnedIds || [],
          inferenceTier: state.chatTier,
          homeBoxUrl,
          preferredModel: state.status?.preferred_ai_model || null,
        });
        const streamedFallback = state.chatStreamingText || "";
        state.chatStreaming = false;
        state.chatStreamingText = "";
        const replyText =
          typeof res?.reply === "string"
            ? res.reply
            : typeof res?.assistant_content === "string"
              ? res.assistant_content
              : streamedFallback;
        const modelLabel = res?.model || res?.model_name || "Local AI";
        if (state.ephemeralChatMode) {
          state.ephemeralMessages = [
            ...(state.ephemeralMessages || []),
            {
              id: `eph-a-${Date.now()}`,
              role: "assistant",
              content: replyText,
              model: modelLabel,
              created_at: Math.floor(Date.now() / 1000),
              citations: res?.citations || [],
            },
          ];
        }
        render();
        document.getElementById("chatPromptInput")?.focus();
      } catch (err) {
        state.chatStreaming = false;
        state.chatStreamingText = "";
        showToast(String(err), "error");
        render();
      }
      return;
    }

    const runSavedChatSend = async (allowLocalFallback) => {
      try {
        if (!state.activeChatThread) {
          state.activeChatThread = await invoke("create_chat_thread", {
            title: "New Private Chat",
            modelHint: null,
            useVaultMemory: false,
            allowLocalFallback,
          });
        }
        const threadId = state.activeChatThread.id;
        const useVaultMemory = Boolean(state.activeChatThread.payload?.use_vault_memory);
        const pinnedRecordIds = state.activeChatThread.payload?.pinned_record_ids || [];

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
        skipNextChatScrollRestore = true;
        render();

        const res = await invoke("send_chat_message_streaming", {
          threadId,
          prompt: text,
          useVaultMemory,
          pinnedRecordIds,
          inferenceTier: state.chatTier,
          homeBoxUrl,
          preferredModel: state.status?.preferred_ai_model || null,
          allowLocalFallback,
        });
        state.chatStreaming = false;
        state.chatStreamingText = "";
        state.activeChatThread = res.thread;
        state.status = await invoke("vault_status").catch(() => state.status);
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
        if (!allowLocalFallback && isIphoneOfflineChoiceError(err)) {
          state.chatPromptDraft = text;
          render();
          openIphoneOfflineChoiceModal(
            () => runSavedChatSend(true),
            () => runSavedChatSend(false)
          );
          return;
        }
        showToast(String(err), "error");
        render();
      }
    };
    await runSavedChatSend(true);
  });
}

function renderSettingsPanel() {
  const s = state.status;
  const tid = state.touchId || {};
  const ai = state.aiStatus;
  const lm = state.localModels;
  const isProof = state.uiMode === "proof";
  const page = state.settingsPage || "main";

  const inlineKitHtml = state.inlineRecoveryKit
    ? `<div class="print-backup-sheet" style="margin-top:14px;padding:16px;border:1px solid var(--border-strong);border-radius:12px;background:var(--bg-base);">
         <div class="no-print">${svgVisual("backup-paper-key", { compact: true })}</div>
         <h4 style="margin:0 0 6px;font-family:var(--font-serif);">Vahren: Personal Backup Key (24 Words)</h4>
         <p style="margin:0 0 10px;font-size:12.5px;color:var(--text-secondary);">Print this sheet, place it in a fireproof safe or lockbox, and keep it private.</p>
         ${renderBackupWordsGridHtml(state.inlineRecoveryKit.words)}
         <div class="no-print" style="display:flex;gap:10px;flex-wrap:wrap;margin-top:10px;">
           <button type="button" class="btn btn-gold btn-sm" id="btnPrintInlineKit">Print Backup Key</button>
           <button type="button" class="btn btn-sm" id="btnHideInlineKit">Hide Words</button>
         </div>
       </div>`
    : "";

  const backHeader = (title, sub) => `
    <button type="button" class="settings-back-btn" data-settings-page="main">
      ${svgIcon("chevron-left", 16)}
      <span>Settings</span>
    </button>
    <h2 class="panel-title" style="font-size:24px;">${esc(title)}</h2>
    ${sub ? `<p class="panel-sub" style="margin-bottom:20px;">${esc(sub)}</p>` : `<div style="height:14px;"></div>`}
  `;

  if (page === "backup-more") {
    return `
      <main class="panel-scroll">
        <div class="settings-inner">
          ${backHeader("More Backup & Sync Options", "Choose a two-part backup key that Apple cannot see, pick a different sync folder, or save a manual backup file.")}

          <div class="card">
            <h3>Cloud Backup Key &amp; Sync Folder</h3>
            ${svgVisual("split-2of2", { caption: "Two-Part Key keeps one half in iCloud Drive and one half with you; neither half works alone." })}
            <p style="font-size:12.5px;color:var(--text-secondary);margin-top:0;">
              <strong>Which should I use?</strong> Standard iCloud Backup lets you restore in 1 click on a new Mac using iCloud Keychain. Switch to <strong>Two-Part Backup Key</strong> if you want extra separation where Apple never holds your full key.
            </p>
            ${
              s.icloud_folder_path
                ? `<div class="mono-box">
                     Folder: <strong>${esc(s.icloud_folder_path === "icloud://Vahren" ? "iCloud Drive / Vahren" : s.icloud_folder_path)}</strong>
                     ${s.icloud_last_sync_utc ? `<br/>Last Synced: ${esc(fmtLocalTimestamp(s.icloud_last_sync_utc))}` : ""}
                     ${s.cloud_backup_key_fingerprint ? `<br/>Vault ID: <code>${esc(s.cloud_backup_key_fingerprint)}</code>` : ""}
                   </div>
                   <div style="display:flex;flex-wrap:wrap;gap:8px;margin-bottom:14px;">
                     <button type="button" class="btn btn-primary btn-sm" id="btnRevealIcloudCard">Open Backup Info Card</button>
                     <button type="button" class="btn btn-sm" id="btnRevealIcloudFolder">Show in Finder</button>
                     <button type="button" class="btn btn-sm" id="btnEnableIcloudCustom" ${state.icloudSyncBusy ? "disabled" : ""}>Change Folder…</button>
                     <button type="button" class="btn btn-danger btn-sm" id="btnDisableIcloudSync" ${state.icloudSyncBusy ? "disabled" : ""}>Turn Off Sync</button>
                   </div>
                   <div style="padding-top:12px;border-top:1px solid var(--border);display:flex;flex-wrap:wrap;gap:8px;">
                     ${
                       s.cloud_backup_key_mode === "split_2_of_2_zero_apple"
                         ? `<button type="button" class="btn btn-sm" id="btnSetupIcloudSplit" ${state.icloudSyncBusy ? "disabled" : ""}>Create New Two-Part Code…</button>
                            <button type="button" class="btn btn-sm" id="btnSetupIcloudKeychain" ${state.icloudSyncBusy ? "disabled" : ""}>Switch to 1-Click iCloud Keychain</button>`
                         : `<button type="button" class="btn btn-sm" id="btnSetupIcloudSplit" ${state.icloudSyncBusy ? "disabled" : ""}>Switch to Two-Part Backup Key…</button>
                            <button type="button" class="btn btn-sm" id="btnOpenIcloudSettings">iCloud Keychain Settings…</button>`
                     }
                     ${s.cloud_backup_key_mode ? `<button type="button" class="btn btn-danger btn-sm" id="btnRevokeIcloudKey" ${state.icloudSyncBusy ? "disabled" : ""}>Remove Cloud Key</button>` : ""}
                   </div>`
                : `<p>Use a Two-Part Backup Key in iCloud Drive, or sync through Dropbox, Google Drive, or a folder on an external drive.</p>
                   <div style="display:flex;flex-wrap:wrap;gap:8px;">
                     <button type="button" class="btn btn-gold btn-sm" id="btnSetupIcloudSplit" ${state.icloudSyncBusy ? "disabled" : ""}>Set Up Two-Part Backup Key…</button>
                     <button type="button" class="btn btn-sm" id="btnEnableIcloudCustom" ${state.icloudSyncBusy || (!s.has_passphrase && !s.has_recovery_kit && !s.cloud_backup_key_mode) ? "disabled" : ""}>Choose Custom Folder…</button>
                   </div>`
            }
          </div>

          <div class="card">
            <h3>Automatic Local Folder Backup (No Cloud)</h3>
            <p style="font-size:12.5px;color:var(--text-secondary);margin-top:0;">
              Automatically writes an encrypted rolling backup (latest 5 timestamped copies plus <code>Vahren-Latest.vahren-vault</code>) to any local folder, USB drive, Syncthing folder, or home NAS whenever you save or lock. Zero cloud accounts required.
            </p>
            ${
              s.local_backup_dir
                ? `<div class="mono-box">
                     Folder: <strong>${esc(s.local_backup_dir)}</strong><br/>
                     <span id="localBackupTimeLabel">${s.local_backup_last_utc ? `Last backed up ${esc(fmtLocalTimestamp(s.local_backup_last_utc))}` : "Active: backs up automatically on save and lock"}</span>
                   </div>
                   <div style="display:flex;flex-wrap:wrap;gap:8px;">
                     <button type="button" class="btn btn-gold btn-sm" id="btnRunLocalBackupNow" ${state.localBackupBusy ? "disabled" : ""}>${state.localBackupBusy ? "Backing up…" : "Back Up Now"}</button>
                     <button type="button" class="btn btn-sm" id="btnSetLocalBackupDir" ${state.localBackupBusy ? "disabled" : ""}>Change Folder…</button>
                     <button type="button" class="btn btn-sm" id="btnRevealLocalBackupDir">Show Folder</button>
                     <button type="button" class="btn btn-danger btn-sm" id="btnClearLocalBackupDir" ${state.localBackupBusy ? "disabled" : ""}>Turn Off</button>
                   </div>`
                : `<button type="button" class="btn btn-gold btn-sm" id="btnSetLocalBackupDir" ${state.localBackupBusy ? "disabled" : ""}>${state.localBackupBusy ? "Setting up…" : "Choose Local / External Backup Folder…"}</button>`
            }
          </div>

          <div class="card">
            <h3>Manual Backup &amp; Paper Copy</h3>
            ${svgVisual("backup-paper-key", { compact: true })}
            <p>Save a standalone encrypted vault file to a USB drive, or save a printable 24-word recovery sheet.</p>
            <div style="display:flex;flex-wrap:wrap;gap:8px;">
              <button type="button" class="btn btn-gold btn-sm" id="btnBackupVault">Save Encrypted Backup File…</button>
              <button type="button" class="btn btn-sm" id="btnGenRecoveryKit">Save Printable 24-Word Key…</button>
              <button type="button" class="btn btn-sm" id="btnExportMd">Export Readable Notes…</button>
            </div>
          </div>
        </div>
      </main>
    `;
  }

  if (page === "ai-models") {
    const modelPickerHtml =
      ai && ai.models && ai.models.length > 0
        ? `<div class="field" style="margin-top:12px;">
            <label for="aiModelSelect">Active Local Model</label>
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

    return `
      <main class="panel-scroll">
        <div class="settings-inner">
          ${backHeader("Offline AI Models", "Download a verified model once, and every chat runs privately right on your Mac with zero internet needed.")}

          <div class="card">
            <h3>Recommended Offline Models</h3>
            ${svgVisual("local-ai", { caption: "Downloaded once and verified, then every prompt stays inside your Mac." })}
            ${
              lm && lm.models
                ? `<div style="display:flex;flex-direction:column;gap:10px;">
                    ${lm.models
                      .map((m) => {
                        const isDownloading = state.downloadingModelId === m.id;
                        const isRunning = lm.running_model_id === m.id;
                        const prog = isDownloading && state.downloadProgress ? state.downloadProgress : null;
                        const isChat = m.kind === "chat_llm";
                        let actionHtml = "";
                        if (isDownloading) {
                          actionHtml = `
                            <div style="display:flex;align-items:center;gap:10px;width:100%;margin-top:8px;">
                              <div class="strength-track" style="flex:1;"><div class="strength-fill" id="dlProgressFill" style="width:${prog ? prog.pct : 2}%;background:var(--gold);"></div></div>
                              <span id="dlProgressLabel" style="font-family:var(--font-mono);font-size:11.5px;">${esc(fmtDownloadProgress(prog))}</span>
                              <button type="button" class="btn btn-sm" id="btnCancelModelDl" style="min-height:32px;">Pause</button>
                            </div>`;
                        } else if (m.installed) {
                          actionHtml = `
                            <div style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-top:8px;">
                              ${
                                isChat
                                  ? isRunning
                                    ? `<span class="nav-tag emerald">Running</span>
                                       <button type="button" class="btn btn-sm" id="btnStopManagedAi" style="min-height:32px;">Stop</button>`
                                    : `<button type="button" class="btn btn-gold btn-sm" data-start-model="${esc(m.id)}" style="min-height:32px;">Use Model</button>`
                                  : `<span class="nav-tag emerald">Ready for Voice</span>`
                              }
                              <span style="font-size:11.5px;color:var(--text-muted);">${esc(fmtBytes(m.disk_bytes))}</span>
                              <button type="button" class="btn btn-danger btn-sm" data-delete-model="${esc(m.id)}" style="min-height:32px;">Remove</button>
                            </div>`;
                        } else if ((m.partial_bytes || 0) > 0) {
                          const pctSaved = Math.min(99, Math.round((m.partial_bytes * 100) / Math.max(1, m.approx_bytes)));
                          actionHtml = `
                            <div style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-top:8px;">
                              <button type="button" class="btn btn-gold btn-sm" data-download-model="${esc(m.id)}" style="min-height:32px;" ${state.downloadingModelId ? "disabled" : ""}>
                                Resume (${pctSaved}%)
                              </button>
                              <button type="button" class="btn btn-danger btn-sm" data-discard-partial="${esc(m.id)}" style="min-height:32px;">Discard</button>
                            </div>`;
                        } else {
                          actionHtml = `
                            <div style="margin-top:8px;">
                              <button type="button" class="btn btn-primary btn-sm" data-download-model="${esc(m.id)}" style="min-height:32px;" ${state.downloadingModelId ? "disabled" : ""}>
                                Download (${esc(fmtBytes(m.approx_bytes))})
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
                          </div>`;
                      })
                      .join("")}
                  </div>`
                : `<p>Checking local models…</p>`
            }
          </div>

          <div class="card">
            <details ${Array.isArray(state.scannedLocalGgufs) || (lm && lm.running_custom_model_name) ? "open" : ""}>
              <summary style="cursor:pointer;font-family:var(--font-serif);font-size:17px;font-weight:600;color:var(--text-primary);">
                Power Users: Bring Your Own Model File (.gguf / Ollama)
              </summary>
              <p style="margin-top:10px;">Already have AI model files downloaded on your Mac (from LM Studio, Ollama, or Hugging Face)? You can load them here offline without downloading again.</p>
              <div style="display:flex;flex-wrap:wrap;gap:8px;">
                <button type="button" class="btn btn-gold btn-sm" id="btnSettingsLoadCustomGguf" ${state.busy ? "disabled" : ""}>
                  ${state.busy ? "Loading…" : "Choose .gguf Model File…"}
                </button>
                <button type="button" class="btn btn-sm" id="btnScanLocalGgufs" ${state.scanningLocalGgufs ? "disabled" : ""}>
                  ${state.scanningLocalGgufs ? "Scanning…" : "Scan Models on This Mac"}
                </button>
                <button type="button" class="btn btn-sm" id="btnProbeAi">Detect Ollama / LM Studio</button>
                ${lm && lm.running_custom_model_name ? `<button type="button" class="btn btn-sm" id="btnStopCustomGguf">Stop Custom Model</button>` : ""}
              </div>
              ${
                Array.isArray(state.scannedLocalGgufs)
                  ? state.scannedLocalGgufs.length === 0
                    ? `<div style="font-size:12px;color:var(--text-muted);margin-top:10px;">No existing model files found in LM Studio, Hugging Face cache, or Downloads.</div>`
                    : `<div style="display:flex;flex-direction:column;gap:6px;margin-top:10px;">
                        ${state.scannedLocalGgufs
                          .map(
                            (item) => `
                          <div style="display:flex;align-items:center;justify-content:space-between;gap:8px;padding:8px 10px;border-radius:8px;border:1px solid var(--border);background:var(--bg-base);">
                            <div style="min-width:0;flex:1;">
                              <div style="font-size:12.5px;font-weight:600;color:var(--text-primary);overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(item.display_name)}</div>
                              <div style="font-size:11px;color:var(--text-muted);">${esc(item.source_label)} · ${esc(fmtBytes(item.size_bytes))}</div>
                            </div>
                            <button type="button" class="btn btn-primary btn-sm" style="min-height:32px;" data-start-scanned-gguf="${esc(item.token)}" ${state.busy ? "disabled" : ""}>Load</button>
                          </div>`
                          )
                          .join("")}
                      </div>`
                  : ""
              }
              ${modelPickerHtml}
            </details>
          </div>
        </div>
      </main>
    `;
  }

  if (page === "advanced") {
    const pulseHtml = state.pulse
      ? `<div class="pulse-grid">
           <div class="pulse-stat"><strong>${state.pulse.hearth_entries}</strong><span>Notes</span></div>
           <div class="pulse-stat"><strong>${state.pulse.family_entries}</strong><span>Shared Notes</span></div>
           <div class="pulse-stat"><strong>${state.pulse.total_attachments}</strong><span>Saved Files</span></div>
           <div class="pulse-stat"><strong>${state.pulse.distinct_active_days_30d}</strong><span>Active Days (30d)</span></div>
         </div>
         <button type="button" class="btn btn-sm" id="btnCopyPulse">Copy Anonymous Summary</button>`
      : `<button type="button" class="btn btn-sm" id="btnLoadPulse">Show Local Stats</button>`;

    const level = state.protectionTab || (s.high_isolation_mode ? "paired" : "everyday");

    return `
      <main class="panel-scroll">
        <div class="settings-inner">
          ${backHeader("Advanced & Extra Security", "Everything here is optional. Use these tools to import past chats, pair a second device, connect a private home server, or set up a Travel Decoy.")}

          <div class="card">
            <h3>Import &amp; Export</h3>
            <p>Bring past chats or notes privately onto your Mac, or save a readable copy anytime.</p>
            <div style="display:flex;flex-wrap:wrap;gap:8px;">
              <button type="button" class="btn btn-sm" id="btnImportChatGpt">Import ChatGPT Export…</button>
              <button type="button" class="btn btn-sm" id="btnImportClaude">Import Claude Export…</button>
              <button type="button" class="btn btn-sm" id="btnImportMd">Import Markdown / Obsidian…</button>
              <button type="button" class="btn btn-sm" id="btnImportVahren">Import Vahren Backup…</button>
              <button type="button" class="btn btn-sm" id="btnExportMd">Export Readable Notes…</button>
              <button type="button" class="btn btn-sm" id="btnExportJson">Export Raw Data…</button>
            </div>
          </div>

          <div class="card" id="pairedPhoneCard">
            <h3>Extra Device Protection (Optional)</h3>
            <p style="font-size:12.5px;color:var(--text-secondary);margin-top:0;"><strong>Do I need this?</strong> Most people stay on <strong>Everyday</strong>. Pick Paired Phone or Offline Phone only if you want your iPhone to physically approve opening each note.</p>
            <div class="mode-switch" role="group" aria-label="Protection level" style="margin-bottom:12px;display:inline-flex;">
              <button type="button" class="mode-btn" data-prot-level="everyday" aria-pressed="${level === "everyday"}">Everyday</button>
              <button type="button" class="mode-btn" data-prot-level="paired" aria-pressed="${level === "paired"}">Paired Phone</button>
              <button type="button" class="mode-btn" data-prot-level="offline" aria-pressed="${level === "offline"}">Offline Phone</button>
            </div>
            ${svgVisual(level === "paired" ? "prot-paired" : level === "offline" ? "prot-offline" : "prot-everyday")}
            ${
              level === "paired"
                ? `<p style="margin:0 0 10px;">Opens <strong>1 note at a time</strong> and asks your paired iPhone for <strong>1 physical tap</strong> per protected note.</p>
                   <div class="mono-box" style="margin-bottom:10px;">
                     Status: <strong>${s.paired_token_dir ? (s.token_dir_connected ? `Connected (${esc(s.paired_token_dir)})` : `Disconnected (${esc(s.paired_token_dir)})`) : "Not paired yet"}</strong>${
                       s.paired_token_dir && s.presence_kind === "remote"
                         ? `<br/>Key Exchange: <code>${esc(s.pq_transport_summary || "X-Wing (FIPS 203 ML-KEM-1024 + X25519 + PSK)")}</code>`
                         : ""
                     }
                   </div>
                   <div style="display:flex;flex-wrap:wrap;gap:8px;margin-bottom:10px;">
                     ${
                       s.paired_token_dir && s.token_dir_connected
                         ? `<button type="button" class="btn btn-gold btn-sm" id="btnTestPhonePing" ${state.busy ? "disabled" : ""}>Test Connection</button>
                            <button type="button" class="btn btn-sm" id="btnStartOnboardingPhoneLinkSettings" ${state.busy ? "disabled" : ""}>Re-Link iPhone (QR)</button>`
                         : `<button type="button" class="btn btn-gold btn-sm" id="btnStartOnboardingPhoneLinkSettings" ${state.busy ? "disabled" : ""}>Link iPhone with 1-Scan QR (Max Security)</button>
                            <button type="button" class="btn btn-sm" id="btnScanCompanionsTop" ${state.scanningCompanions || state.busy ? "disabled" : ""}>${state.scanningCompanions ? "Looking for iPhone…" : "Find Nearby iPhone"}</button>`
                     }
                     ${s.paired_token_dir && s.presence_kind === "remote" && !s.token_dir_connected ? `<button type="button" class="btn btn-sm" id="btnReconnectPhoneSettings" ${state.reconnectingPhone ? "disabled" : ""}>${state.reconnectingPhone ? "Reconnecting…" : "Reconnect iPhone"}</button>` : ""}
                     ${s.paired_token_dir && s.token_dir_connected && (s.pending_pbee_upgrade_count || 0) > 0 ? `<button type="button" class="btn btn-gold btn-sm" id="btnUpgradePendingPbeeSettings" ${state.upgradingPendingPbee ? "disabled" : ""}>Split ${s.pending_pbee_upgrade_count} Item${s.pending_pbee_upgrade_count === 1 ? "" : "s"} 2-of-2</button>` : ""}
                     ${s.paired_token_dir ? `<button type="button" class="btn btn-danger btn-sm" id="btnDetachTokenTop">Unpair</button>` : ""}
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
                         ? `<div style="font-size:12.5px;color:var(--text-muted);margin-bottom:8px;">No iPhone found on this Wi-Fi. Open Vahren on your iPhone -> Mac Key -> Activate, then scan again.</div>`
                         : ""
                   }
                   <label style="display:flex;align-items:center;gap:8px;margin:10px 0 4px;font-size:12.5px;color:var(--text-secondary);cursor:pointer;">
                     <input type="checkbox" id="chkClearOnBlur" ${state.clearOnBlur ? "checked" : ""} />
                     <span>Hide open note or chat automatically when switching to another Mac app</span>
                   </label>
                   <details style="margin-top:8px;">
                     <summary style="cursor:pointer;font-size:12.5px;color:var(--text-secondary);font-weight:500;">Manual IP, USB Folder, or Home Box Address</summary>
                     <div style="margin-top:10px;display:flex;flex-direction:column;gap:8px;">
                       <div style="display:flex;flex-wrap:wrap;gap:8px;">
                         ${s.paired_token_dir && s.token_dir_connected ? `<button type="button" class="btn btn-sm" id="btnScanCompanionsTop" ${state.scanningCompanions || state.busy ? "disabled" : ""}>${state.scanningCompanions ? "Looking for iPhone…" : "Scan Local Wi-Fi"}</button>` : ""}
                         <button type="button" class="btn btn-sm" id="btnPairToken">Pair USB Folder…</button>
                       </div>
                       <form id="remotePresenceForm" style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;">
                         <input id="remotePresenceUrl" class="input" type="url" placeholder="http://192.168.1.50:18770 (Manual address)" value="${esc(s.presence_kind === "remote" ? s.paired_token_dir : "")}" style="flex:1;min-width:200px;" required />
                         <button type="submit" class="btn btn-sm" ${state.busy ? "disabled" : ""}>Connect Address</button>
                       </form>
                     </div>
                   </details>
                   <div style="margin-top:12px;padding-top:10px;border-top:1px solid var(--border-subtle);">
                     <div style="display:flex;flex-wrap:wrap;align-items:center;justify-content:space-between;gap:8px;">
                       <button type="button" class="btn btn-sm" id="btnToggleDiagnosticsPanel">${state.showDiagnosticsPanel ? "Hide Connection Diagnostics" : "Connection Diagnostics (Zero-Plaintext)"}</button>
                       ${
                         state.showDiagnosticsPanel
                           ? `<div style="display:flex;gap:6px;">
                                <button type="button" class="btn btn-sm" id="btnRefreshDiagnostics">Refresh</button>
                                <button type="button" class="btn btn-gold btn-sm" id="btnCopyDiagnostics">Copy Safe Diagnostics</button>
                                <button type="button" class="btn btn-sm" id="btnClearDiagnostics">Clear</button>
                              </div>`
                           : ""
                       }
                     </div>
                     ${
                       state.showDiagnosticsPanel
                         ? `<div class="mono-box" style="margin-top:8px;max-height:190px;overflow:auto;font-size:11.5px;white-space:pre-wrap;line-height:1.45;">${esc(
                             state.diagnosticsReport || "Click Refresh to inspect zero-plaintext Mac-iPhone LAN events."
                           )}</div>`
                         : ""
                     }
                   </div>`
                : level === "offline"
                  ? `<p style="margin:0 0 12px;">Move notes back and forth with a spare Airplane-Mode iPhone strictly through your camera, with zero Wi-Fi or cables.</p>
                     <div style="display:flex;flex-wrap:wrap;gap:8px;">
                       <button type="button" class="btn btn-gold btn-sm" id="btnScanOpticalProtection">Scan from Offline Phone</button>
                       <button type="button" class="btn btn-sm" id="btnGoCameraTransfer">Move Whole Vault via Camera</button>
                     </div>`
                  : `<p style="margin:0 0 12px;">Strong local encryption with 1-second Touch ID unlock. Upgrade anytime to split new chats and notes 2-of-2 with your iPhone.</p>
                     <button type="button" class="btn btn-gold btn-sm" id="btnStartOnboardingPhoneLinkSettings" ${state.busy ? "disabled" : ""}>Link iPhone with 1-Scan QR (Max Security)</button>`
            }
          </div>

          <div class="card">
            <h3>Move Vault to Another Device</h3>
            <p style="font-size:12.5px;color:var(--text-secondary);margin-top:0;"><strong>Do I need this?</strong> Use this to copy your vault straight to an iPhone over your home Wi-Fi or camera without using iCloud.</p>
            <div style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;justify-content:space-between;margin-bottom:12px;">
              <div class="mode-switch" role="group" aria-label="Transfer method">
                <button type="button" class="mode-btn" data-move-mode="wifi" aria-pressed="${state.moveVaultMode !== "camera"}">Same Wi-Fi</button>
                <button type="button" class="mode-btn" data-move-mode="camera" aria-pressed="${state.moveVaultMode === "camera"}">Camera Only</button>
              </div>
              <button type="button" class="btn btn-sm" id="btnScanOpticalSettings">Scan QR</button>
            </div>
            ${svgVisual(state.moveVaultMode === "camera" ? "prot-offline" : "move-wifi")}
            ${
              state.moveVaultMode === "camera"
                ? state.airgapStream
                  ? `<div style="display:flex;flex-wrap:wrap;gap:16px;align-items:center;">
                       <div id="airgapQrHost" style="width:230px;height:230px;padding:12px;background:#ffffff;border-radius:14px;flex-shrink:0;">
                         ${state.airgapStream.svg_frames[state.airgapFrameIdx % state.airgapStream.svg_frames.length]}
                       </div>
                       <div style="flex:1;min-width:200px;">
                         <div class="mono-box" style="margin-bottom:10px;font-size:12px;">
                           <span id="airgapFrameCounter">Part ${(state.airgapFrameIdx % Math.max(1, state.airgapStream.part_count)) + 1} of ${state.airgapStream.part_count}</span>
                         </div>
                         <div style="display:flex;flex-wrap:wrap;gap:8px;">
                           <button type="button" class="btn btn-sm" id="btnAirgapPause">${state.airgapPaused ? "Resume" : "Pause"}</button>
                           <button type="button" class="btn btn-sm" id="btnAirgapSpeed">${state.airgapFps === 2 ? "Faster" : "Slower"}</button>
                           <button type="button" class="btn btn-danger btn-sm" id="btnAirgapStop">Stop</button>
                         </div>
                       </div>
                     </div>`
                  : `<form id="airgapQrForm" style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;">
                       <input id="airgapPassInput" class="input" type="password" minlength="8" placeholder="One-time password (8+ characters)" style="flex:1;min-width:220px;" required />
                       <button type="submit" class="btn btn-gold btn-sm" ${state.airgapBusy ? "disabled" : ""}>${state.airgapBusy ? "Preparing…" : "Show Camera QR"}</button>
                     </form>`
                : state.transferOffer
                  ? `<div style="display:flex;flex-wrap:wrap;gap:16px;align-items:center;">
                       <div style="width:200px;height:200px;padding:10px;background:#ffffff;border-radius:14px;flex-shrink:0;">${state.transferOffer.qr_svg}</div>
                       <div style="flex:1;min-width:200px;">
                         <div class="mono-box" style="margin-bottom:10px;font-size:11.5px;">Single-use code (2 min) · ${state.transferOffer.entry_count} notes</div>
                         <div style="display:flex;flex-wrap:wrap;gap:8px;">
                           <button type="button" class="btn btn-sm" id="btnCopyTransferUri">Copy Code</button>
                           <button type="button" class="btn btn-danger btn-sm" id="btnStopTransfer">Stop</button>
                         </div>
                       </div>
                     </div>`
                  : `<button type="button" class="btn btn-gold btn-sm" id="btnStartTransfer" ${state.busy ? "disabled" : ""}>Show Wi-Fi QR for iPhone</button>`
            }
          </div>

          <div class="card">
            <h3>Private Home Server (Optional)</h3>
            ${svgVisual("home-box")}
            <p>Have a spare Mac, desktop PC, or Raspberry Pi at home? You can optionally connect it on your home Wi-Fi to sync your devices without iCloud, or let that desktop's faster graphics chip run larger private AI models for this Mac.</p>
            <p style="font-size:12.5px;color:var(--text-muted);margin-top:-4px;"><strong>Most people can skip this.</strong> Your Mac already runs Private AI locally and syncs with iCloud Drive in Settings.</p>
            <div style="display:flex;flex-wrap:wrap;gap:8px;margin-bottom:10px;">
              <input id="syncRelayUrlInput" class="input" type="text" style="flex:1;min-width:220px;"
                     placeholder="e.g. http://192.168.1.50:18770 (Your home server address)"
                     value="${esc(state.syncRelayDraft || (state.syncConfig && state.syncConfig.relay_url) || "")}" />
              <button type="button" class="btn btn-sm" id="btnProbeRelay" ${state.syncBusy ? "disabled" : ""}>Test Connection</button>
            </div>
            ${state.syncHealth ? `<div class="mono-box" style="margin-bottom:10px;">Connected: <strong>${esc(state.syncHealth.service)} v${esc(state.syncHealth.version)}</strong></div>` : ""}
            <div style="display:flex;flex-wrap:wrap;gap:8px;">
              <button type="button" class="btn btn-primary btn-sm" id="btnRunLiveSync" ${state.syncBusy ? "disabled" : ""}>Sync Now</button>
              <button type="button" class="btn btn-sm" id="btnUploadBackupRelay" ${state.syncBusy ? "disabled" : ""}>Upload Encrypted Backup</button>
            </div>
          </div>

          <div class="card">
            <h3>Travel Decoy &amp; 3-of-5 Family Envelopes</h3>
            <div class="feature-visual-pair">
              ${svgVisual("travel-decoy", { caption: "One file, two separate passwords" })}
              ${svgVisual("envelopes-3of5", { caption: "Any 3 sealed envelopes unlock Shared Folder" })}
            </div>
            <p>Set a second decoy password that opens a separate everyday notebook when traveling, or create 5 printable paper envelopes so any 3 trusted people can unlock a Shared Folder.</p>
            ${
              s.has_passphrase
                ? `<form id="decoyConfigForm" style="margin-bottom:14px;">
                     <div class="field">
                       <label for="cfgRealPw">Main password</label>
                       <input id="cfgRealPw" class="input" type="password" required />
                     </div>
                     <div class="field">
                       <label for="cfgOldDecoyPw">Existing decoy password (optional)</label>
                       <input id="cfgOldDecoyPw" class="input" type="password" />
                     </div>
                     <div class="field">
                       <label for="cfgDecoyPw">New Travel Decoy password</label>
                       <input id="cfgDecoyPw" class="input" type="password" required />
                     </div>
                     <div style="display:flex;flex-wrap:wrap;gap:8px;">
                       <button type="submit" class="btn btn-gold btn-sm" ${state.busy ? "disabled" : ""}>Save Travel Decoy</button>
                       <button type="button" class="btn btn-sm" id="btnOpenSharedRecovery">Open 3-of-5 Shared Folder…</button>
                     </div>
                   </form>`
                : `<div class="mono-box" style="margin-bottom:10px;">
                     Travel Decoy needs a main Backup Password so both passwords unlock their separate spaces cleanly.
                   </div>
                   <div style="display:flex;flex-wrap:wrap;gap:8px;">
                     <button type="button" class="btn btn-gold btn-sm" id="btnJumpAddPasswordDecoy">Add Backup Password First</button>
                     <button type="button" class="btn btn-sm" id="btnOpenSharedRecovery">Open 3-of-5 Shared Folder…</button>
                   </div>`
            }
          </div>

          <div class="card">
            <h3>Refresh Vault Encryption, Proof Mode &amp; Files</h3>
            ${svgVisual("rekey-shred", { caption: "Rotates your encryption key and cleans up old deleted space on disk." })}
            <p style="font-size:12.5px;color:var(--text-secondary);margin-top:0;"><strong>Do I need this?</strong> Use <strong>Refresh Vault Encryption</strong> after permanently deleting sensitive notes, or turn on <strong>Proof Mode (⌘I)</strong> to inspect live encrypted bytes on disk.</p>
            <div class="mono-box">
              Vault File: ${esc(s.db_path)}<br/>
              Encryption: ${esc(s.kdf_summary)}<br/>
              Transit Key Exchange: ${esc(s.pq_transport_summary || "X-Wing (FIPS 203 ML-KEM-1024 + X25519 + PSK)")}
            </div>
            <div style="display:flex;flex-wrap:wrap;gap:8px;margin-bottom:14px;">
              <button type="button" class="btn btn-sm" id="btnToggleProofMode">${isProof ? "Turn Off Proof Mode" : "Turn On Proof Mode (⌘I)"}</button>
              <button type="button" class="btn btn-sm" id="btnShowCounselPqCard">My PQ Public Key Card…</button>
              <button type="button" class="btn btn-sm" id="btnOpenCounselPqPacket">Open PQ Counsel Packet…</button>
              <button type="button" class="btn btn-sm" id="btnOpenVault">Switch Vault File…</button>
              <button type="button" class="btn btn-sm" id="btnNewVault">Create New Vault…</button>
              <button type="button" class="btn btn-danger btn-sm" id="btnConstitutionalLockdown">Emergency Lockdown (⌘⇧L)</button>
            </div>
            ${
              s.has_passphrase
                ? `<form id="rekeyVaultForm" style="display:flex;flex-wrap:wrap;gap:8px;align-items:center;margin-bottom:14px;">
                     <input id="rekeyCurPw" class="input" type="password" placeholder="Current password to refresh encryption" style="flex:1;min-width:220px;" required />
                     <button type="submit" class="btn btn-danger btn-sm" ${state.busy ? "disabled" : ""}>Refresh Vault Encryption</button>
                   </form>`
                : `<div style="margin-bottom:14px;display:flex;flex-wrap:wrap;gap:8px;align-items:center;">
                     <span style="font-size:12.5px;color:var(--text-muted);">Add a Backup Password first to refresh vault encryption.</span>
                     <button type="button" class="btn btn-sm" id="btnJumpAddPasswordRekey">Add Backup Password</button>
                   </div>`
            }
            ${pulseHtml}
          </div>

          <div class="card" style="border-color:rgba(244,63,94,0.35);">
            <h3 style="color:var(--badge-rose-text);">Destroy This Vault</h3>
            <p>Permanently erases all encryption keys, removes Touch ID access, deletes your local vault file, and resets Vahren to a clean start.</p>
            <button type="button" class="btn btn-danger btn-sm" id="btnDestroyVaultSettings">Destroy Vault Permanently…</button>
          </div>
        </div>
      </main>
    `;
  }

  // Main Essentials Settings View (4 crisp cards + 1 Advanced drill-down row)
  const afAvailable = Boolean(lm && lm.apple_foundation_available);
  const recModelId = (lm && lm.recommended_model_id) || "qwen3-4b-q4";
  const recModel = lm && lm.models ? lm.models.find((m) => m.id === recModelId) : null;
  const installedChatModels = (lm && lm.models ? lm.models : []).filter((m) => m.kind === "chat_llm" && m.installed);
  const activeAiSummary =
    ai && ai.available
      ? `Running locally: ${fmtModelLabel((lm && lm.running_custom_model_name) || ai.active_model, "Local Mac AI")}`
      : afAvailable
        ? "Built-in Apple AI (Ready offline)"
        : "Not downloaded yet";

  return `
    <main class="panel-scroll">
      <div class="settings-inner">
        <h2 class="panel-title">Settings</h2>
        <p class="panel-sub">Your vault lives privately on this Mac, never tracked and never uploaded without your permission.</p>

        <div class="card">
          <h3>Appearance &amp; Lock</h3>
          <div class="settings-inline-row">
            <div>
              <strong>Theme</strong>
              <small>Paper Light or Obsidian Dark</small>
            </div>
            <div class="mode-switch" role="group" aria-label="Appearance">
              <button type="button" class="mode-btn" data-theme-val="paper" aria-pressed="${state.theme === "paper"}">Paper</button>
              <button type="button" class="mode-btn" data-theme-val="dark" aria-pressed="${state.theme === "dark"}">Dark</button>
            </div>
          </div>

          <div class="settings-inline-row">
            <div>
              <strong>Auto-Lock</strong>
              <small>Lock vault after inactivity</small>
            </div>
            <select id="idleLockSelect" class="select" style="width:auto;min-width:168px;min-height:36px;padding:6px 32px 6px 12px;">
              <option value="5" ${s.idle_lock_minutes === 5 ? "selected" : ""}>5 minutes</option>
              <option value="15" ${s.idle_lock_minutes === 15 ? "selected" : ""}>15 minutes</option>
              <option value="30" ${s.idle_lock_minutes === 30 ? "selected" : ""}>30 minutes</option>
              <option value="0" ${s.idle_lock_minutes === 0 ? "selected" : ""}>Manual only</option>
            </select>
          </div>

          <div class="settings-inline-row">
            <div>
              <strong>Touch ID Unlock</strong>
              <small>${
                tid.enabled && tid.enrolled
                  ? "Active on this Mac (1-second unlock)"
                  : tid.enabled && tid.locked_out
                    ? "Temporarily locked after too many attempts (unlock once with your Mac password)"
                    : tid.enabled && tid.supported && !tid.enrolled
                      ? "Touch ID is not set up on this Mac yet (uses your Mac password for now)"
                      : "Unlock with your fingerprint in 1 second"
              }</small>
            </div>
            <div style="display:flex;gap:8px;align-items:center;">
              ${
                tid.supported && !tid.enrolled && !tid.locked_out
                  ? `<button type="button" class="btn btn-sm" id="btnOpenTouchIdSettings">Touch ID Settings…</button>`
                  : ""
              }
              ${
                tid.entitled && (tid.enrolled || tid.user_presence)
                  ? tid.enabled
                    ? `<button type="button" class="btn btn-sm" id="btnDisableTouchId">Turn Off</button>`
                    : s.has_passphrase
                      ? `<button type="button" class="btn btn-primary btn-sm" id="btnShowTouchIdPwForm">Turn On</button>`
                      : `<button type="button" class="btn btn-gold btn-sm" id="btnEnableTouchIdUnlocked">Turn On</button>`
                  : `<span class="nav-tag">Unavailable</span>`
              }
            </div>
          </div>

          ${
            !tid.enabled && s.has_passphrase && state.showTouchIdEnableForm
              ? `<form id="enableTouchIdForm" style="display:flex;gap:8px;align-items:center;padding:8px 0 12px;">
                   <input id="touchIdPw" class="input" type="password" placeholder="Enter your password once to turn on Touch ID" style="flex:1;min-height:38px;" required />
                   <button type="submit" class="btn btn-primary btn-sm" style="min-height:38px;">Turn On</button>
                 </form>`
              : ""
          }

          <div class="settings-inline-row">
            <div>
              <strong>${s.has_passphrase ? "Password" : "Backup Password"}</strong>
              <small>${s.has_passphrase ? "Change your vault password" : "Add an optional backup password alongside Touch ID"}</small>
            </div>
            <button type="button" class="btn btn-sm" id="btnTogglePwSettingsForm">
              ${state.showPasswordFormInSettings ? "Cancel" : s.has_passphrase ? "Change" : "Add Password"}
            </button>
          </div>

          ${
            state.showPasswordFormInSettings
              ? s.has_passphrase
                ? `<form id="changePwForm" style="padding-top:10px;">
                     <div class="field"><label for="chgCurPw">Current password</label><input id="chgCurPw" class="input" type="password" required /></div>
                     <div class="field"><label for="chgNewPw">New password (6+ characters)</label><input id="chgNewPw" class="input" type="password" required /></div>
                     <button type="submit" class="btn btn-primary btn-sm" ${state.busy ? "disabled" : ""}>Update Password</button>
                   </form>`
                : `<form id="setInitialPwForm" style="padding-top:10px;">
                     <div class="field"><label for="initBackupPw">Backup password (6+ characters)</label><input id="initBackupPw" class="input" type="password" autocomplete="off" placeholder="Try 3 or 4 words" required /></div>
                     <div class="field"><label for="initBackupPwConfirm">Repeat backup password</label><input id="initBackupPwConfirm" class="input" type="password" autocomplete="off" required /></div>
                     <button type="submit" class="btn btn-gold btn-sm" ${state.busy ? "disabled" : ""}>Save Backup Password</button>
                   </form>`
              : ""
          }
        </div>

        <div class="card">
          <h3>Backup &amp; Sync</h3>
          ${svgVisual("icloud-e2ee")}
          <div class="settings-inline-row">
            <div>
              <strong>iCloud Drive Encrypted Sync ${s.icloud_folder_path ? `<span class="nav-tag emerald" style="margin-left:6px;">Active</span>` : ""}</strong>
              <small id="icloudSyncTimeLabel">${s.icloud_folder_path ? (s.icloud_last_sync_utc ? `Last synced ${fmtLocalTimestamp(s.icloud_last_sync_utc)}` : "Encrypted Mac & iPhone sync active") : "Sync encrypted chats & notes across your Mac and iPhone"}</small>
            </div>
            ${
              s.icloud_folder_path
                ? `<button type="button" class="btn btn-gold btn-sm" id="btnSyncIcloudNow" ${state.icloudSyncBusy ? "disabled" : ""}>${state.icloudSyncBusy ? "Syncing…" : "Sync Now"}</button>`
                : `<button type="button" class="btn btn-gold btn-sm" id="btnEnableIcloudDefault" ${state.icloudSyncBusy ? "disabled" : ""}>${state.icloudSyncBusy ? "Setting up…" : "Turn On"}</button>`
            }
          </div>

          <div class="settings-inline-row">
            <div>
              <strong>1-Page Backup Key ${s.has_recovery_kit ? `<span class="nav-tag emerald" style="margin-left:6px;">Saved</span>` : ""}</strong>
              <small>24 recovery words printed on paper so you never get locked out</small>
            </div>
            <button type="button" class="btn btn-sm" id="btnShowInlineKit">${s.has_recovery_kit ? "View / Print" : "Create Key"}</button>
          </div>
          ${inlineKitHtml}

          <div class="settings-inline-row">
            <div>
              <strong>More backup options</strong>
              <small>Automatic local/USB folder backup (no cloud), Two-Part Key, custom sync folder, manual backup file</small>
            </div>
            <button type="button" class="btn btn-sm" data-settings-page="backup-more">Open ${svgIcon("chevron-right", 14)}</button>
          </div>
        </div>

        <div class="card">
          <h3>Private AI</h3>
          ${svgVisual("local-ai")}
          <div class="settings-inline-row">
            <div>
              <strong>Active Engine</strong>
              <small>${esc(activeAiSummary)}</small>
            </div>
            ${
              state.downloadingModelId
                ? `<button type="button" class="btn btn-sm" id="btnCancelModelDl">Pause Download</button>`
                : ai && ai.available
                  ? `<button type="button" class="btn btn-sm" id="btnStopManagedAi">Stop</button>`
                  : installedChatModels.length > 0
                    ? `<button type="button" class="btn btn-gold btn-sm" data-start-model="${esc(installedChatModels[0].id)}">Start Model</button>`
                    : `<button type="button" class="btn btn-gold btn-sm" data-download-model="${esc(recModelId)}">Download (${esc(recModel ? fmtBytes(recModel.approx_bytes) : "2.5 GB")})</button>`
            }
          </div>

          <div class="settings-inline-row">
            <div>
              <strong>Offline AI Models</strong>
              <small>Choose model size, offline voice transcription, or bring your own</small>
            </div>
            <button type="button" class="btn btn-sm" data-settings-page="ai-models">Manage ${svgIcon("chevron-right", 14)}</button>
          </div>
        </div>

        <div class="card">
          <h3>Privacy &amp; Updates</h3>
          <div class="settings-inline-row">
            <div>
              <strong>Automatic Security Updates</strong>
              <small>Cryptographically verified updates, zero tracking or analytics</small>
            </div>
            ${
              state.updater && state.updater.available
                ? `<div style="display:flex;align-items:center;gap:10px;">
                     <input type="checkbox" id="chkAutoCriticalUpdates" aria-label="Automatic security updates" ${state.updater.automatic_checks && state.updater.automatic_downloads ? "checked" : ""} />
                     <button type="button" class="btn btn-sm" id="btnCheckUpdatesNow">Check Now</button>
                   </div>`
                : `<span class="nav-tag">Signed App Only</span>`
            }
          </div>

          <div class="settings-inline-row">
            <div>
              <strong>How Your Privacy Works</strong>
              <small>60-second plain-English guide to how Vahren keeps your data private</small>
            </div>
            <button type="button" class="btn btn-sm" id="btnPrivacyGuideSettings">Read Guide</button>
          </div>
        </div>

        <button type="button" class="settings-nav-row" data-settings-page="advanced">
          <div>
            <strong>Advanced &amp; Extra Security</strong>
            <span>Imports, Paired Phone, Offline Phone, Private Home Server, Travel Decoy, 3-of-5 Envelopes &amp; Vault Files</span>
          </div>
          ${svgIcon("chevron-right", 18)}
        </button>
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
            isReal && state.status && state.status.high_isolation_mode && (state.status.pbee_record_count || 0) > 0
              ? `<p style="margin:10px 0 0;font-size:12px;color:var(--text-muted);">
                   2-of-2 split notes stay sealed from bulk search until opened one at a time with your iPhone.
                 </p>`
              : ""
          }
          ${
            isReal
              ? `<div class="modal-actions">
                   <button type="button" class="btn btn-sm" id="cmdNewEntry">New Note</button>
                   <button type="button" class="btn btn-sm" id="cmdWeekly">Weekly Reflection</button>
                   <button type="button" class="btn btn-sm" id="cmdBackup">Back Up Everything…</button>
                   <button type="button" class="btn btn-sm" id="cmdLock">Lock Vault</button>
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
      lockNow("Vault locked.", false);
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
          ${svgVisual("backup-paper-key", { compact: true })}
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
          ${svgVisual("split-2of2")}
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
              <button type="submit" class="btn btn-danger" id="btnConfirmDestroyVault" disabled>
                ${state.busy ? "Shredding & erasing…" : "Destroy Vault Permanently"}
              </button>
            </div>
          </form>
        </div>
      </div>
    `;
    const destroyInp = document.getElementById("destroyConfirmInput");
    const destroyBtn = document.getElementById("btnConfirmDestroyVault");
    destroyInp?.addEventListener("input", () => {
      if (destroyBtn) destroyBtn.disabled = state.busy || destroyInp.value.trim() !== "DELETE";
    });
    destroyInp?.focus();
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
        scrubAllSensitiveUiState();
        state.busy = false;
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
          ${svgVisual("envelopes-3of5", { compact: true })}
          <p style="color:var(--text-secondary);font-size:13.5px;margin-top:0;">
            <strong>How to use this:</strong> Any <strong>3 of your 5 printed envelopes</strong> unlock only your <strong>Shared Recovery Folder</strong> without your password. Choose each <code>.vahren-shard</code> file or type the printed <code>VHRN-…</code> Paper Code below. Haven't created envelopes yet? Unlock Vahren and open <em>Settings &rarr; Advanced &amp; High-Security &rarr; Open 3-of-5 Shared Folder</em>.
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
            Note: Single-note deletion removes the entry from your vault database right away. To also refresh your encryption key and clean up old disk space, run <strong>Refresh Vault Encryption</strong> in <em>Settings &rarr; Advanced &amp; Extra Security</em>.
          </p>
          <div class="modal-actions">
            <button type="button" class="btn btn-danger" id="btnConfirmShred" ${state.busy ? "disabled" : ""}>${state.busy ? "Deleting…" : "Delete Forever"}</button>
            <button type="button" class="btn" id="btnCancelShred">Keep in Trash</button>
          </div>
        </div>
      </div>
    `;
    document.getElementById("btnCancelShred")?.addEventListener("click", closeModal);
    document.getElementById("btnConfirmShred")?.addEventListener("click", async () => {
      if (state.busy || !state.modal) return;
      const id = state.modal.id;
      state.busy = true;
      closeModal();
      if (autoSaveTimer) {
        clearTimeout(autoSaveTimer);
        autoSaveTimer = null;
      }
      state.dirty = false;
      try {
        await invoke("permanently_shred_entry", { chamber: state.activeTab, recordId: id });
        state.selectedId = null;
        await loadActiveChamber();
        if (state.listSubView === "trash" && state.trashedRecords.length === 0) {
          state.listSubView = "active";
          await loadActiveChamber();
        }
        scheduleIcloudSync();
        showToast("Note permanently deleted.", "info");
      } catch (err) {
        showToast(String(err), "error");
      } finally {
        state.busy = false;
        render();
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
              <label for="counselMode">Encryption Mode</label>
              <select id="counselMode" class="select">
                <option value="passphrase">One-Time Passphrase (VHRNCNS1 · Argon2id + XChaCha20)</option>
                <option value="pq_card">Recipient PQ Public Key Card (VHRNCNS2 · ML-KEM-1024 + X25519 · No Passphrase)</option>
              </select>
            </div>
            <div class="field">
              <label for="counselNote">Optional Cover Note</label>
              <input id="counselNote" class="input" type="text" placeholder="e.g., Prepared at your request under our engagement letter" />
            </div>
            <div class="field" id="counselPassField">
              <label for="counselPass">One-Time Handoff Passphrase (min 8 chars, share by phone or in person)</label>
              <input id="counselPass" class="input" type="password" minlength="8" required />
            </div>
            <div class="field" id="counselPqCardField" style="display:none;">
              <label for="counselPqCardInput">Recipient PQ Public Key Card (starts with vahren-pk1:...)</label>
              <textarea id="counselPqCardInput" class="input" rows="3" placeholder="vahren-pk1:..." style="font-family:var(--font-mono);font-size:11.5px;"></textarea>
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
    document.getElementById("counselMode")?.addEventListener("change", (ev) => {
      const pq = ev.target.value === "pq_card";
      const passField = document.getElementById("counselPassField");
      const pqField = document.getElementById("counselPqCardField");
      const passInput = document.getElementById("counselPass");
      const pqInput = document.getElementById("counselPqCardInput");
      if (passField) passField.style.display = pq ? "none" : "";
      if (pqField) pqField.style.display = pq ? "" : "none";
      if (passInput) passInput.required = !pq;
      if (pqInput) pqInput.required = pq;
    });
    document.getElementById("counselExportForm")?.addEventListener("submit", async (e) => {
      e.preventDefault();
      const role = document.getElementById("counselRole").value;
      const mode = document.getElementById("counselMode")?.value || "passphrase";
      const note = document.getElementById("counselNote").value;
      const pass = document.getElementById("counselPass")?.value || "";
      const pqCard = document.getElementById("counselPqCardInput")?.value || "";
      const recId = state.modal.id;
      closeModal();
      try {
        const res =
          mode === "pq_card"
            ? await invoke("export_counsel_handoff_pq_dialog", {
                chamber: state.modal.chamber || state.activeTab,
                recordIds: [recId],
                recipientRole: role,
                senderNote: note,
                recipientPublicKeyCard: pqCard,
              })
            : await invoke("export_counsel_handoff_dialog", {
                chamber: state.modal.chamber || state.activeTab,
                recordIds: [recId],
                recipientRole: role,
                senderNote: note,
                handoffPassphrase: pass,
              });
        if (res) {
          showToast(
            `${mode === "pq_card" ? "Post-quantum VHRNCNS2" : "Encrypted"} counsel packet saved (BLAKE3: ${res.packet_digest_hex.slice(0, 14)}…).`,
            "success"
          );
        }
      } catch (err) {
        showToast(String(err), "error");
      }
    });
  } else if (state.modal.type === "counsel_pq_card") {
    const card = state.modal.card;
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:580px;">
          <div class="modal-head">
            <h2 id="modalTitle">Post-Quantum Public Key Card</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Close</button>
          </div>
          <p style="font-size:13px;color:var(--text-secondary);margin-top:0;">
            Share this public key card with anyone sending you a <code>.vahren-counsel</code> packet. They can seal files directly to your vault using <strong>${esc(card.algorithm)}</strong> with zero shared passphrase. Your private key stays encrypted inside this vault.
          </p>
          <div class="mono-box" style="margin-bottom:10px;">
            Safety Fingerprint (BLAKE3): <strong>${esc(card.fingerprint_hex)}</strong>
          </div>
          <textarea id="counselPqCardDisplay" class="input" rows="4" readonly style="font-family:var(--font-mono);font-size:11px;margin-bottom:12px;">${esc(card.public_key_card)}</textarea>
          <div class="modal-actions">
            <button type="button" class="btn btn-primary" id="btnCopyPqPublicCard">Copy Public Key Card</button>
            <button type="button" class="btn" id="btnClosePqCardModal">Done</button>
          </div>
        </div>
      </div>
    `;
    document.getElementById("btnClosePqCardModal")?.addEventListener("click", closeModal);
    document.getElementById("btnCopyPqPublicCard")?.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(card.public_key_card);
        showToast("Copied post-quantum Public Key Card.", "success");
      } catch {
        const ta = document.getElementById("counselPqCardDisplay");
        ta?.select();
        showToast("Selected Public Key Card; press ⌘C to copy.", "info");
      }
    });
  } else if (state.modal.type === "chat_pin_notes") {
    const selected = new Set(state.modal.selectedIds || []);
    const items = state.attachableNotes || [];
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:560px;">
          <div class="modal-head">
            <h2 id="modalTitle">Attach Notes to This Chat</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Cancel</button>
          </div>
          <p style="font-size:13px;color:var(--text-secondary);margin-top:0;">
            Selected notes and PDFs are read privately in temporary memory during this chat only. Nothing is uploaded or saved to any search index.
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
      if (state.ephemeralChatMode) {
        state.ephemeralPinnedIds = [];
        closeModal();
        render();
        return;
      }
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
      const checked = Array.from(document.querySelectorAll("[data-pin-checkbox]:checked")).map((el) =>
        el.getAttribute("data-pin-checkbox")
      );
      if (state.ephemeralChatMode) {
        state.ephemeralPinnedIds = checked;
        closeModal();
        render();
        return;
      }
      if (!state.activeChatThread) return;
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
            ${svgVisual("local-ai")}
            <div class="card" style="margin:0;padding:14px 16px;">
              <strong style="display:block;margin-bottom:4px;">1. No Company Holds Your Key</strong>
              <p style="margin:0;font-size:13px;color:var(--text-secondary);">
                Your chats and notes live encrypted right on this Mac with zero cloud account and zero company servers. Even if you turn on optional iCloud Drive sync, your data is scrambled on your Mac first so Apple never sees it.
              </p>
            </div>

            <div class="card" style="margin:0;padding:14px 16px;">
              <strong style="display:block;margin-bottom:4px;">2. Touch ID vs. Password vs. Emergency Lockdown</strong>
              <p style="margin:0;font-size:13px;color:var(--text-secondary);">
                Daily unlock takes 1 second with Touch ID (your Mac holds a hardware-protected key, never your raw password). Traveling? Press <strong>⌘⇧L</strong> for <strong>Emergency Lockdown</strong> to remove Touch ID right away so only your memorized password can open Vahren.
              </p>
            </div>

            <div class="card" style="margin:0;padding:14px 16px;">
              <strong style="display:block;margin-bottom:4px;">3. Two-Device Protection &amp; Travel Decoy</strong>
              ${svgVisual("prot-paired")}
              <p style="margin:0;font-size:13px;color:var(--text-secondary);">
                Your Mac alone already uses strong 256-bit post-quantum encryption. For an extra physical wall, pair your iPhone or a USB drive so chosen notes require a tap on your phone to open. Traveling? Set a <strong>Travel Decoy</strong> password that opens a realistic everyday notebook with no sign your real vault exists.
              </p>
            </div>

            <div class="card" style="margin:0;padding:14px 16px;">
              <strong style="display:block;margin-bottom:4px;">4. Honest Limits (What No Software Can Do)</strong>
              <p style="margin:0;font-size:13px;color:var(--text-secondary);">
                Add a Backup Password and print your 1-page Backup Key (no company can email you a reset link), turn on iCloud Drive backup or save an encrypted copy off your Mac in case of hardware loss, keep macOS updated, and remember software protects local privacy; only a licensed attorney or clinician creates legal privilege.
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
  } else if (state.modal.type === "iphone_offline_choice") {
    const m = state.modal;
    root.innerHTML = `
      <div class="modal-backdrop" id="modalBackdrop" role="dialog" aria-modal="true" aria-labelledby="modalTitle">
        <div class="modal-box" id="modalBox" style="max-width:500px;">
          <div class="modal-head">
            <h2 id="modalTitle">Your paired iPhone is away</h2>
            <button type="button" class="btn btn-sm" id="btnCloseModal">Cancel</button>
          </div>
          <p style="color:var(--text-secondary);font-size:13.5px;margin-top:0;">
            Max Security splits new saved chats and notes 2-of-2 with your iPhone. Open Vahren on your iPhone on the same Wi-Fi to reconnect, or save this item locally on your Mac and upgrade it to 2-of-2 once your iPhone is back.
          </p>
          ${m.error ? `<div class="auth-error" style="margin-bottom:10px;">${esc(m.error)}</div>` : ""}
          <div style="display:flex;flex-direction:column;gap:8px;margin-top:14px;">
            <button type="button" class="btn btn-gold btn-full" id="btnModalReconnectAndRetry" ${m.busy ? "disabled" : ""}>
              ${m.busy ? "Reconnecting to iPhone…" : "Reconnect iPhone & Retry"}
            </button>
            <button type="button" class="btn btn-full" id="btnModalSaveLocalLater" ${m.busy ? "disabled" : ""}>
              Save Locally on Mac &amp; Upgrade Later
            </button>
          </div>
        </div>
      </div>
    `;
    document.getElementById("btnModalReconnectAndRetry")?.addEventListener("click", async () => {
      if (!state.modal || state.modal.type !== "iphone_offline_choice") return;
      const retryFn = state.modal.onRetryAfterReconnect;
      state.modal.busy = true;
      state.modal.error = "";
      renderModal();
      const ok = await runReconnectPairedPhone({ silent: true });
      if (ok) {
        closeModal();
        showToast("iPhone reconnected. Continuing with 2-of-2 Max Security.", "success");
        if (typeof retryFn === "function") await retryFn();
      } else if (state.modal && state.modal.type === "iphone_offline_choice") {
        state.modal.busy = false;
        state.modal.error = "Still could not reach your iPhone on local Wi-Fi. Open Vahren on your iPhone or save locally for now.";
        renderModal();
      }
    });
    document.getElementById("btnModalSaveLocalLater")?.addEventListener("click", async () => {
      if (!state.modal || state.modal.type !== "iphone_offline_choice") return;
      const fallbackFn = state.modal.onSaveLocalFallback;
      closeModal();
      if (typeof fallbackFn === "function") await fallbackFn();
    });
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
    const modalBox = document.getElementById("modalBox");
    const alreadyFocusedInside = Boolean(modalBox && document.activeElement && modalBox.contains(document.activeElement));
    if (!alreadyFocusedInside) {
      const firstBtn =
        document.querySelector("#modalBox .btn-gold, #modalBox .btn-primary") ||
        document.querySelector("#modalBox button");
      if (firstBtn) firstBtn.focus();
    }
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
    state.authNotice = "";
    state.openPopover = null;
    state.busy = true;
    render();
    try {
      const res = await invoke("touchid_unlock");
      state.busy = false;
      const outcome = res && res.outcome ? res.outcome : "unlocked";
      if (outcome === "unlocked") {
        sessionEpoch += 1;
        state.showPasswordUnlock = false;
        state.authError = "";
        state.authNotice = "";
        lastActivityMs = Date.now();
        await refreshStatusAndView();
      } else if (outcome === "cancelled") {
        render();
      } else if (outcome === "fallback_to_password") {
        state.showPasswordUnlock = true;
        if (res.has_passphrase_hint === false) {
          state.authNotice =
            "You haven't set a vault password yet. Click Unlock with Touch ID above, or add a Backup Password anytime in Settings.";
        }
        render();
        document.getElementById("unlockPw")?.focus();
      } else if (outcome === "biometry_lockout" || outcome === "auth_failed") {
        state.authNotice = res.message || "Touch ID did not match. Try again or enter your password.";
        if (res.has_passphrase_hint) {
          state.showPasswordUnlock = true;
        }
        state.touchId = await invoke("touchid_status").catch(() => state.touchId);
        render();
        if (state.showPasswordUnlock) document.getElementById("unlockPw")?.focus();
      } else {
        render();
      }
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      state.touchId = await invoke("touchid_status").catch(() => state.touchId);
      render();
    }
  });

  document.getElementById("btnCreateWithTouchId")?.addEventListener("click", async () => {
    state.authError = "";
    state.authNotice = "";
    state.busy = true;
    state.openPopover = null;
    render();
    try {
      const res = await invoke("create_sanctuary_with_touchid");
      state.busy = false;
      const outcome = res && res.outcome ? res.outcome : "created";
      if (outcome === "created") {
        sessionEpoch += 1;
        state.onboardingPassphrase = null;
        state.onboardingKit = null;
        state.onboardingStep = null;
        state.onboardingPhoneStatus = "idle";
        state.onboardingPhoneError = "";
        state.onboardingPhoneOffer = null;
        state.activeTab = "chat";
        lastActivityMs = Date.now();
        await refreshStatusAndView();
        document.getElementById("chatPromptInput")?.focus();
      } else if (outcome === "cancelled") {
        render();
      } else if (outcome === "fallback_to_password") {
        state.onboardingUsePassword = true;
        render();
        document.getElementById("realPw")?.focus();
      } else {
        render();
      }
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  });

  document.getElementById("btnToggleAuthRestore")?.addEventListener("click", () => {
    state.openPopover = state.openPopover === "auth-restore" ? null : "auth-restore";
    render();
  });

  document.getElementById("btnShowPwUnlock")?.addEventListener("click", () => {
    state.authError = "";
    state.authNotice = "";
    state.openPopover = null;
    state.showPasswordUnlock = true;
    render();
    document.getElementById("unlockPw")?.focus();
  });

  document.getElementById("btnHidePwUnlock")?.addEventListener("click", () => {
    state.authError = "";
    state.authNotice = "";
    state.showPasswordUnlock = false;
    render();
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
    state.authNotice = "";
    state.onboardingUsePassword = true;
    render();
  });

  document.getElementById("btnSwitchToTouchIdCreate")?.addEventListener("click", () => {
    state.authError = "";
    state.authNotice = "";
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
      let touchIdFailedMsg = "";
      if (wantTouchId) {
        try {
          state.touchId = await invoke("touchid_enable", { passphrase: realPw });
        } catch (tidErr) {
          touchIdFailedMsg = String(tidErr);
        }
      }
      state.busy = false;
      state.openPopover = null;
      state.onboardingPassphrase = null;
      state.onboardingKit = null;
      state.onboardingStep = null;
      state.onboardingPhoneStatus = "idle";
      state.onboardingPhoneError = "";
      state.onboardingPhoneOffer = null;
      state.activeTab = "chat";
      lastActivityMs = Date.now();
      await refreshStatusAndView();
      document.getElementById("chatPromptInput")?.focus();
      if (touchIdFailedMsg) {
        showToast("Vault created. Touch ID was not enabled yet; turn it on anytime in Settings.", "info");
      }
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
    state.authNotice = "";
    state.openPopover = null;
    state.busy = true;
    render();
    try {
      await invoke("unlock_sanctuary", { passphrase: pw });
      sessionEpoch += 1;
      state.busy = false;
      state.showPasswordUnlock = false;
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
  document.getElementById("btnRecheckIcloudAuth")?.addEventListener("click", async () => {
    state.authError = "";
    state.busy = true;
    render();
    try {
      state.icloudProbe = await invoke("icloud_drive_probe");
      state.busy = false;
      render();
      if (state.icloudProbe?.backup_key_evicted || state.icloudProbe?.snapshot_evicted) {
        showToast("iCloud Drive is still downloading your encrypted Backup Key. Check again in a few seconds.", "info");
      }
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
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
  const unlockIcloudKcHandler = async () => {
    state.authError = "";
    state.openPopover = null;
    state.busy = true;
    render();
    try {
      await invoke("unlock_with_icloud_backup_key", { personalHalfCode: null });
      state.busy = false;
      state.showPasswordUnlock = false;
      lastActivityMs = Date.now();
      await refreshStatusAndView();
      showToast("Unlocked with your iCloud Backup Key.", "success");
    } catch (err) {
      state.busy = false;
      state.authError = String(err);
      render();
    }
  };
  document.getElementById("btnUnlockIcloudKeychainLocked")?.addEventListener("click", unlockIcloudKcHandler);
  document.getElementById("btnUnlockIcloudKeychainPrimary")?.addEventListener("click", unlockIcloudKcHandler);

  const bindSplitUnlockForm = (formId, inputId) => {
    document.getElementById(formId)?.addEventListener("submit", async (e) => {
      e.preventDefault();
      const code = (document.getElementById(inputId)?.value || "").trim();
      if (!code) return;
      state.authError = "";
      state.openPopover = null;
      state.busy = true;
      render();
      try {
        await invoke("unlock_with_icloud_backup_key", { personalHalfCode: code });
        state.busy = false;
        state.showPasswordUnlock = false;
        lastActivityMs = Date.now();
        await refreshStatusAndView();
        showToast("Unlocked with your 2-of-2 Split Backup Key.", "success");
      } catch (err) {
        state.busy = false;
        state.authError = String(err);
        render();
      }
    });
  };
  bindSplitUnlockForm("splitUnlockFormLocked", "splitCodeInputLocked");
  bindSplitUnlockForm("splitUnlockFormPrimary", "splitCodeInputPrimary");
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

  document.getElementById("btnReconnectPhoneTop")?.addEventListener("click", () => {
    state.openPopover = null;
    runReconnectPairedPhone();
  });
  document.getElementById("btnSwitchEverydayFromTop")?.addEventListener("click", async () => {
    state.openPopover = null;
    try {
      state.status = await invoke("set_high_isolation_mode", { enabled: false });
      state.protectionTab = "everyday";
      showToast("Switched to Everyday mode (Mac only). Re-enable Paired Phone anytime in Settings.", "success");
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnOpenPairedSettingsTop")?.addEventListener("click", () => {
    state.openPopover = null;
    state.activeTab = "settings";
    state.settingsPage = "advanced";
    state.protectionTab = "paired";
    render();
    requestAnimationFrame(() => {
      document.getElementById("pairedPhoneCard")?.scrollIntoView({ behavior: "instant", block: "start" });
    });
  });
  document.getElementById("btnLinkIphoneTop")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.openPopover = null;
    state.onboardingStep = "link-phone";
    state.onboardingPhoneStatus = "idle";
    state.onboardingPhoneError = "";
    state.onboardingPhoneOffer = null;
    await startOnboardingPhoneLinkSession();
  });
  document.getElementById("btnDismissLinkIphoneTop")?.addEventListener("click", () => {
    state.dismissedLinkIphoneChip = true;
    saveBoolPref("vahren_dismissed_link_iphone_chip", true);
    render();
  });
  document.getElementById("chkClearOnBlur")?.addEventListener("change", (e) => {
    state.clearOnBlur = Boolean(e.target.checked);
    saveBoolPref("vahren_clear_on_blur", state.clearOnBlur);
  });
  document.getElementById("btnReconnectPhoneSettings")?.addEventListener("click", () => runReconnectPairedPhone());
  document.getElementById("auraPill")?.addEventListener("click", async (e) => {
    const s = state.status;
    if (!s || s.mode !== "real") return;
    if (isPhoneProtectionActive(s) && s.presence_kind === "remote" && !s.token_dir_connected) {
      e.stopPropagation();
      state.openPopover = state.openPopover === "aura-phone" ? null : "aura-phone";
      render();
      return;
    }
    state.openPopover = null;
    state.activeTab = "settings";
    state.settingsPage = "advanced";
    state.protectionTab = isPhoneProtectionActive(s) ? "paired" : "everyday";
    render();
    requestAnimationFrame(() => {
      document.getElementById("pairedPhoneCard")?.scrollIntoView({ behavior: "instant", block: "start" });
    });
  });

  document.getElementById("btnTestPhonePing")?.addEventListener("click", async () => {
    const started = performance.now();
    try {
      const fresh = await invoke("vault_status", { forceProbe: true });
      const elapsed = Math.max(1, Math.round(performance.now() - started));
      state.status = fresh;
      if (fresh.token_dir_connected) {
        showToast(`iPhone responded in ${elapsed} ms. Signed local link verified.`, "success");
      } else {
        showToast("iPhone did not answer. Open Vahren on your iPhone on the same Wi-Fi, then click Reconnect.", "error");
      }
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  const refreshDiagnosticsPanel = async () => {
    try {
      const [events, report] = await invoke("get_connection_diagnostics");
      state.diagnosticsEvents = events || [];
      state.diagnosticsReport = report || "";
      render();
    } catch (err) {
      showToast(String(err), "error");
    }
  };
  document.getElementById("btnToggleDiagnosticsPanel")?.addEventListener("click", async () => {
    state.showDiagnosticsPanel = !state.showDiagnosticsPanel;
    if (state.showDiagnosticsPanel) {
      await refreshDiagnosticsPanel();
    } else {
      render();
    }
  });
  document.getElementById("btnRefreshDiagnostics")?.addEventListener("click", refreshDiagnosticsPanel);
  document.getElementById("btnCopyDiagnostics")?.addEventListener("click", async () => {
    try {
      const [, report] = await invoke("get_connection_diagnostics");
      state.diagnosticsReport = report || "";
      await navigator.clipboard.writeText(state.diagnosticsReport);
      showToast("Copied zero-plaintext connection diagnostics.", "success");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnClearDiagnostics")?.addEventListener("click", async () => {
    try {
      await invoke("clear_connection_diagnostics");
      await refreshDiagnosticsPanel();
      showToast("Cleared connection diagnostics.", "info");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnUpgradePendingPbeeTop")?.addEventListener("click", () => runUpgradePendingPbee());
  document.getElementById("btnUpgradePendingPbeeSettings")?.addEventListener("click", () => runUpgradePendingPbee());
  document.getElementById("btnDismissPhoneGuardrail")?.addEventListener("click", () => {
    state.dismissedPhoneBackupGuardrail = true;
    saveBoolPref("vahren_dismissed_phone_backup_guardrail", true);
    render();
  });
  document.getElementById("btnStartOnboardingPhoneLinkSettings")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.onboardingStep = "link-phone";
    state.onboardingPhoneStatus = "idle";
    state.onboardingPhoneError = "";
    state.onboardingPhoneOffer = null;
    await startOnboardingPhoneLinkSession();
  });

  document.getElementById("btnNudgeIcloud")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.icloudSyncBusy = true;
    render();
    try {
      const [status, report] = await invoke("enable_icloud_sync_default");
      state.status = status;
      state.icloudLastReport = report;
      state.icloudSyncBusy = false;
      await refreshIcloudProbe();
      showToast("iCloud Drive encrypted backup is active.", "success");
      render();
    } catch (err) {
      state.icloudSyncBusy = false;
      showToast(String(err), "error");
      render();
    }
  });

  document.getElementById("btnBannerBackupKey")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.activeTab = "settings";
    state.settingsPage = "main";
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

  document.getElementById("btnBannerDismiss")?.addEventListener("click", () => {
    state.dismissedBackupBanner = true;
    saveBoolPref("vahren_dismissed_safety_nudge", true);
    render();
  });

  document.querySelectorAll("[data-settings-page]").forEach((btn) => {
    btn.addEventListener("click", () => {
      state.settingsPage = btn.getAttribute("data-settings-page") || "main";
      state.openPopover = null;
      render();
    });
  });

  const jumpToAddPassword = () => {
    state.settingsPage = "main";
    state.showPasswordFormInSettings = true;
    render();
    document.getElementById("initBackupPw")?.focus();
  };
  document.getElementById("btnJumpAddPasswordDecoy")?.addEventListener("click", jumpToAddPassword);
  document.getElementById("btnJumpAddPasswordRekey")?.addEventListener("click", jumpToAddPassword);

  document.getElementById("btnTogglePwSettingsForm")?.addEventListener("click", () => {
    state.showPasswordFormInSettings = !state.showPasswordFormInSettings;
    render();
  });

  document.getElementById("btnShowTouchIdPwForm")?.addEventListener("click", () => {
    state.showTouchIdEnableForm = !state.showTouchIdEnableForm;
    render();
  });

  document.getElementById("btnOpenTouchIdSettings")?.addEventListener("click", async () => {
    try {
      await invoke("open_touchid_settings");
    } catch (err) {
      showToast(String(err), "error");
    }
  });

  document.getElementById("btnToggleNoteList")?.addEventListener("click", () => {
    state.noteListCollapsed = !state.noteListCollapsed;
    state.openPopover = null;
    render();
  });

  document.getElementById("btnVaultPlusMenu")?.addEventListener("click", (e) => {
    e.stopPropagation();
    state.openPopover = state.openPopover === "vault-plus" ? null : "vault-plus";
    render();
  });

  document.getElementById("btnVaultMoreMenu")?.addEventListener("click", (e) => {
    e.stopPropagation();
    state.openPopover = state.openPopover === "vault-more" ? null : "vault-more";
    render();
  });

  document.getElementById("btnToggleVaultDetails")?.addEventListener("click", () => {
    state.vaultDetailsOpen = !state.vaultDetailsOpen;
    state.openPopover = null;
    render();
  });

  document.getElementById("btnOpenReflectBar")?.addEventListener("click", () => {
    state.showVaultReflectBar = true;
    state.openPopover = null;
    render();
  });

  document.getElementById("btnCloseReflectBar")?.addEventListener("click", () => {
    state.showVaultReflectBar = false;
    render();
  });

  document.getElementById("btnCloseMemoryDrawer")?.addEventListener("click", () => {
    state.memoryDrawerOpen = false;
    render();
  });

  document.querySelectorAll("[data-tab]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const targetTab = btn.getAttribute("data-tab");
      if (!targetTab) return;
      const mySeq = ++tabSwitchSeq;
      const myEpoch = sessionEpoch;
      if (state.dirty) {
        await flushSaveSilent();
      }
      if (mySeq !== tabSwitchSeq || myEpoch !== sessionEpoch) return;
      state.activeTab = targetTab;
      state.openPopover = null;
      if (state.activeTab === "settings") state.settingsPage = "main";
      if (state.activeTab === "family-estate") state.familySubTab = "notes";
      state.listSubView = "active";
      state.selectedId = null;
      state.searchQuery = "";
      state.transientGuide = null;

      // Render immediately (0 ms tab switch), then refresh tab data in parallel in the background.
      render();

      if (targetTab === "chat") {
        await Promise.allSettled([
          loadChatThreads({ keepActive: true, autoSelectFirst: true }),
          invoke("probe_local_ai").then((r) => { state.aiStatus = r; }),
          invoke("local_models_status").then((r) => { state.localModels = r; }),
          invoke("list_attachable_vault_notes").then((r) => { state.attachableNotes = r || []; }),
        ]);
        syncDefaultChatTier();
      } else if (isJournalTab(targetTab)) {
        await loadActiveChamber();
      } else if (targetTab === "settings") {
        const beforeSnap = JSON.stringify([
          state.touchId,
          state.aiStatus,
          state.localModels,
          state.updater,
          state.icloudProbe,
        ]);
        await Promise.allSettled([
          invoke("touchid_status").then((r) => { state.touchId = r; }),
          invoke("probe_local_ai").then((r) => { state.aiStatus = r; }),
          invoke("local_models_status").then((r) => { state.localModels = r; }),
          invoke("updater_status").then((r) => { state.updater = r; }),
          refreshIcloudProbe(),
        ]);
        const afterSnap = JSON.stringify([
          state.touchId,
          state.aiStatus,
          state.localModels,
          state.updater,
          state.icloudProbe,
        ]);
        if (beforeSnap === afterSnap) return;
      }
      if (mySeq === tabSwitchSeq && myEpoch === sessionEpoch && state.activeTab === targetTab) {
        render();
      }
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
  document.getElementById("btnShowCounselPqCard")?.addEventListener("click", async () => {
    try {
      const card = await invoke("get_or_create_counsel_pq_identity");
      openModal({ type: "counsel_pq_card", card });
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnOpenCounselPqPacket")?.addEventListener("click", async () => {
    try {
      const report = await invoke("open_counsel_handoff_pq_dialog");
      if (report) {
        showToast(
          `Opened PQ counsel packet (${report.entry_count} note${report.entry_count === 1 ? "" : "s"}, ${report.attachment_count} file${report.attachment_count === 1 ? "" : "s"}) to ${report.output_html_path}.`,
          "success"
        );
      }
    } catch (err) {
      showToast(String(err), "error");
    }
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

  // Attachments & offline audio playback (auto-saves draft if attaching to a brand-new note)
  const attachFileAction = async () => {
    state.openPopover = null;
    if (!state.selectedId) {
      if (!state.draftTitle.trim()) state.draftTitle = `Note ${fmtShortDay()}`;
      await saveActiveEntry();
    } else {
      await flushSaveSilent();
    }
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
  };
  document.getElementById("btnAttachFile")?.addEventListener("click", attachFileAction);
  document.getElementById("btnAttachFileInline")?.addEventListener("click", attachFileAction);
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
          ? `Connected privately to ${fmtModelLabel(state.aiStatus.active_model, "local AI")}.`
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
    state.settingsPage = "main";
    state.showPasswordFormInSettings = true;
    render();
    const inp = document.getElementById("initBackupPw");
    inp?.focus();
    inp?.scrollIntoView({ behavior: "smooth", block: "center" });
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

  // Automatic Local Folder Backup (Zero Cloud)
  document.getElementById("btnSetLocalBackupDir")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.localBackupBusy = true;
    render();
    try {
      const res = await invoke("set_local_backup_dir_dialog");
      state.localBackupBusy = false;
      if (res) {
        const [status, report] = res;
        state.status = status;
        showToast(
          `Automatic local backup active (${fmtBytes(report.bytes || 0)} written to ${report.folder_path}).`,
          "success"
        );
      }
      render();
    } catch (err) {
      state.localBackupBusy = false;
      showToast(String(err), "error");
      render();
    }
  });
  document.getElementById("btnRunLocalBackupNow")?.addEventListener("click", async () => {
    await flushSaveSilent();
    state.localBackupBusy = true;
    render();
    try {
      const [status, report] = await invoke("run_local_backup_now");
      state.status = status;
      state.localBackupBusy = false;
      showToast(
        `Encrypted backup written (${fmtBytes(report.bytes || 0)}, ${report.kept_snapshots} rolling snapshot${report.kept_snapshots === 1 ? "" : "s"}).`,
        "success"
      );
      render();
    } catch (err) {
      state.localBackupBusy = false;
      showToast(String(err), "error");
      render();
    }
  });
  document.getElementById("btnRevealLocalBackupDir")?.addEventListener("click", async () => {
    try {
      await invoke("reveal_local_backup_dir");
    } catch (err) {
      showToast(String(err), "error");
    }
  });
  document.getElementById("btnClearLocalBackupDir")?.addEventListener("click", async () => {
    try {
      state.status = await invoke("clear_local_backup_dir");
      showToast("Automatic local folder backup turned off (existing snapshots were kept).", "info");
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
      state.showPasswordFormInSettings = false;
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
    const summary = `Vahren v0.15 Local Summary (Zero Content): journal=${state.pulse.hearth_entries}, family=${state.pulse.family_entries}, files=${state.pulse.total_attachments}, active_days_30d=${state.pulse.distinct_active_days_30d}, backup_key=${state.pulse.has_recovery_kit}`;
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
    showToast("Add a title or write a note before saving.", "error");
    return;
  }
  if (autoSaveTimer) {
    clearTimeout(autoSaveTimer);
    autoSaveTimer = null;
  }
  if (saveInFlightPromise) {
    await saveInFlightPromise;
  }
  const myEpoch = sessionEpoch;
  const myRev = draftRevision;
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
    if (myEpoch !== sessionEpoch || !state.status || !state.status.unlocked) {
      state.busy = false;
      return;
    }
    state.selectedId = saved.id;
    if (draftRevision === myRev) state.dirty = false;
    state.busy = false;
    await loadActiveChamber();
    state.status = await invoke("vault_status");
    scheduleIcloudSync();
    showToast(
      saved.pbee_sealed ? "Saved with two-device protection." : "Saved privately.",
      "success"
    );
    render();
  } catch (err) {
    if (isIphoneOfflineChoiceError(err) && state.draftUsePbee) {
      try {
        state.draftUsePbee = false;
        const saved = await invoke("save_entry", {
          chamber: state.activeTab,
          existingId: state.selectedId,
          title: state.draftTitle,
          body: state.draftBody,
          usePbee: false,
          tags: parseTagsInput(state.draftTags),
          createdAtOverride: dateInputToEpoch(state.draftDateStr),
        });
        state.selectedId = saved.id;
        if (draftRevision === myRev) state.dirty = false;
        state.busy = false;
        await loadActiveChamber();
        state.status = await invoke("vault_status").catch(() => state.status);
        scheduleIcloudSync();
        showToast("Saved privately on this Mac. Split 2-of-2 anytime once your iPhone reconnects.", "info");
        render();
        return;
      } catch (err2) {
        state.busy = false;
        showToast(String(err2), "error");
        render();
        return;
      }
    }
    state.busy = false;
    showToast(String(err), "error");
    render();
  }
}

async function trashActiveEntry() {
  if (!state.selectedId) return;
  const id = state.selectedId;
  const chamber = state.activeTab;
  const myEpoch = sessionEpoch;
  state.openPopover = null;
  if (autoSaveTimer) {
    clearTimeout(autoSaveTimer);
    autoSaveTimer = null;
  }
  await flushSaveSilent();
  state.dirty = false;
  try {
    await invoke("trash_entry", { chamber, recordId: id });
    state.selectedId = null;
    await loadActiveChamber();
    scheduleIcloudSync();
    render();
    showToast("Moved to Trash.", "info", {
      label: "Undo",
      onClick: async () => {
        if (myEpoch !== sessionEpoch || !state.status || !state.status.unlocked) return;
        try {
          await invoke("restore_entry", { chamber, recordId: id });
          state.activeTab = chamber;
          state.listSubView = "active";
          state.selectedId = null;
          await loadActiveChamber();
          await openRecordOnDemand(id, false);
          scheduleIcloudSync();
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
  sessionEpoch += 1;
  if (autoSaveTimer) {
    clearTimeout(autoSaveTimer);
    autoSaveTimer = null;
  }
  if (icloudSyncTimer) {
    clearTimeout(icloudSyncTimer);
    icloudSyncTimer = null;
  }
  if (localBackupTimer) {
    clearTimeout(localBackupTimer);
    localBackupTimer = null;
  }
  const toastRoot = document.getElementById("toast-root");
  if (toastRoot) toastRoot.innerHTML = "";
  state.icloudSyncBusy = false;
  state.icloudLastReport = null;
  state.localBackupBusy = false;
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

  stopOnboardingPhoneLink({ stopBackend: true });
  state.onboardingStep = null;
  state.onboardingUsePassword = false;
  state.onboardingPassphrase = null;
  state.onboardingKit = null;
  state.onboardingPhoneOffer = null;
  state.onboardingPhoneStatus = "idle";
  state.onboardingPhoneError = "";
  state.onboardingPhoneCompanionName = "";
  state.reconnectingPhone = false;
  state.upgradingPendingPbee = false;
  state.notifiedMacLocalQueueThisSession = false;
  state.inlineRecoveryKit = null;
  state.showPasswordUnlock = false;
  state.showTouchIdEnableForm = false;
  state.showPasswordFormInSettings = false;
  state.openPopover = null;
  state.settingsPage = "main";
  state.activeTab = "chat";
  state.listSubView = "active";
  state.chatListSubView = "active";
  state.busy = false;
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
  state.ephemeralChatMode = false;
  state.ephemeralMessages = [];
  state.ephemeralUseMemory = false;
  state.ephemeralPinnedIds = [];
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
  state.authNotice = "";
  state.openingRecordId = null;
  state.openingChatId = null;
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
      if (state.status && state.status.unlocked && state.status.mode === "real" && state.status.local_backup_dir) {
        await invoke("run_local_backup_now").catch(() => {});
      }
      if (state.status && state.status.unlocked && state.status.mode === "real" && state.status.icloud_folder_path) {
        await invoke("sync_icloud_now", { writeSnapshot: true }).catch(() => {});
      }
    }
    const lockedStatus = await invoke("lock_sanctuary", { constitutionalLockdown });
    scrubAllSensitiveUiState();
    state.status = lockedStatus;
    state.touchId = await invoke("touchid_status").catch(() => state.touchId);
    await refreshIcloudProbe();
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

let presencePollInFlight = false;

setInterval(async () => {
  if (!state.status || !state.status.unlocked) return;
  const mins = state.status.idle_lock_minutes;
  if (mins > 0 && Date.now() - lastActivityMs >= mins * 60_000) {
    await lockNow(`Locked automatically after ${mins} minutes of inactivity.`, false);
    return;
  }
  if (document.visibilityState === "hidden" || presencePollInFlight) return;
  presencePollInFlight = true;
  try {
    icloudPollTicks += 1;
    if (
      isPhoneProtectionActive(state.status) &&
      icloudPollTicks % 5 === 0 &&
      !state.openingRecordId &&
      !state.openingChatId
    ) {
      try {
        const fresh = await invoke("vault_status", { forceProbe: true });
        if (fresh.token_dir_connected !== state.status.token_dir_connected) {
          state.status = fresh;
          if (state.activeTab === "chat" && !state.chatStreaming) {
            await loadChatThreads({ keepActive: true, autoSelectFirst: false });
          } else if (isEditingNotesView()) {
            await loadActiveChamber();
          }
          render();
          const pending = Number(fresh.pending_pbee_upgrade_count || 0);
          if (fresh.token_dir_connected && pending > 0) {
            showToast(
              `iPhone connected. ${pending} local item${pending === 1 ? "" : "s"} ready to upgrade to 2-of-2.`,
              "success",
              {
                label: "Upgrade Now",
                onClick: () => runUpgradePendingPbee(),
              }
            );
          } else {
            showToast(
              fresh.token_dir_connected
                ? fresh.default_pbee_split
                  ? "Max Security active: paired iPhone connected."
                  : fresh.presence_kind === "remote"
                    ? "Home Box / Companion presence connected."
                    : "USB folder connected."
                : fresh.default_pbee_split
                  ? "iPhone away: new items save privately on this Mac until your iPhone returns."
                  : fresh.presence_kind === "remote"
                    ? "Home Box / Companion offline: split notes sealed."
                    : "USB folder unplugged: split notes sealed.",
              fresh.token_dir_connected ? "success" : "info"
            );
          }
        } else if (
          !fresh.token_dir_connected &&
          fresh.presence_kind === "remote" &&
          !state.reconnectingPhone &&
          document.visibilityState === "visible" &&
          icloudPollTicks % 20 === 0
        ) {
          // Silently heal IP/port drift via Bonjour while disconnected (every ~60s).
          runReconnectPairedPhone({ silent: true }).catch(() => {});
        }
      } catch {}
    }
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
  } finally {
    presencePollInFlight = false;
  }
}, 3000);

document.addEventListener("visibilitychange", () => {
  if (
    document.visibilityState === "hidden" &&
    state.clearOnBlur &&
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
    if (!state.chatStreaming) {
      state.activeChatThread = null;
      invoke("clear_chat_leases").catch(() => {});
    }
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
    state.clearOnBlur &&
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
    if (!state.chatStreaming) {
      state.activeChatThread = null;
      invoke("clear_chat_leases").catch(() => {});
    }
    render();
  }
});

// Keyboard shortcuts: ⌘K (Search), ⌘I (Proof Mode), ⌘⇧L (Emergency Lockdown + Touch ID purge), ⌘S (Save), ⌘N (New), Escape
document.addEventListener("keydown", (e) => {
  if (!state.modal && state.openPopover && e.key === "Escape") {
    e.preventDefault();
    state.openPopover = null;
    render();
    return;
  }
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
        refreshDiskProof().then(() => {
          render();
          document.getElementById("proofBoxHost")?.scrollIntoView({ behavior: "smooth", block: "nearest" });
        });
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

document.addEventListener("click", (e) => {
  if (!state.openPopover) return;
  if (state.openPopover === "auth-restore") return;
  if (!e.target.closest(".popover-anchor")) {
    state.openPopover = null;
    render();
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
  if (state.status && !state.status.unlocked && !state.busy) {
    invoke("touchid_status")
      .then((tid) => {
        if (
          !state.touchId ||
          state.touchId.enrolled !== tid.enrolled ||
          state.touchId.locked_out !== tid.locked_out ||
          state.touchId.user_presence !== tid.user_presence ||
          state.touchId.entitled !== tid.entitled ||
          state.touchId.enabled !== tid.enabled ||
          state.touchId.has_passphrase_hint !== tid.has_passphrase_hint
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
