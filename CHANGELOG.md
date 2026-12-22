# Changelog

All notable releases of Vahren (macOS desktop, standalone CLI, self-hosted Home Box `vahren-node`, Linux desktop, and native SwiftUI iOS app) are documented here.

## [v0.17.1] (macOS Build 25) - 2026-12-21
### Fixed & Improved
- **Eliminated macOS UI Lag & 30s Paired-Offline Stalls (`vahren-vault` + `main.rs` + `app.js`):** Guarded remote PBEE slot shredding in `store.rs::upsert_record` so Tier-1 saves never wait on a 30-second remote `DELETE` timeout when a paired iPhone is sleeping (20 consecutive saves dropped from 30s/save to 8ms total), switched `list_attachable_vault_notes` to `list_records_for_ui` so boot and Chat tab loads never bulk-fetch PBEE shares, moved 20+ vault/disk/subprocess/Keychain Tauri commands off the macOS main thread onto `spawn_blocking`, moved presence probes and Bonjour reconnect strictly outside `state.vault.lock()` with bounded fail-fast timeouts (`450ms / 600ms`) and a 6-second cached burst check, and added re-entrancy + hidden-tab guards on the 3-second polling interval.
- **Bundled Metal `llama-server` (`b13385`) Model Loading & Clean Model Labels (`main.rs` + `app.js`):** Replaced invalid `--ngl` with `--gpu-layers 99`, switched deprecated `--no-webui` to `--no-ui`, waited for HTTP `200` on `/health` while Metal VRAM loads, drained `stderr` cleanly to surface real startup diagnostics, passed `--alias` with the clean model display name, and added `fmtModelLabel()` so raw `.gguf` filesystem paths never appear in the UI.
- **Ephemeral Chat Persistence (`app.js`):** Fixed response field mapping (`res.reply` / `res.model`) after streaming completes so Ephemeral Chat replies from Apple On-Device Model and local Metal models stay visible in RAM instead of displaying `"Nothing written yet."`.
- **Typing Focus Stability & Zero-Reflow Input (`app.js` + `main.rs`):** Stopped silent background iPhone reconnects from calling full-page `render()` when connectivity is unchanged, preserved active input focus and caret selection across `render()`, updated `#chatSearchInput` in place without destroying the input, coalesced `#chatPromptInput` height resizing inside `requestAnimationFrame`, and deduplicated `sync_window_title` AppKit calls.

## [v0.17.0] (macOS Build 24) / [v1.10.0] (iOS Build 13) - 2026-12-21
### Added
- **Live Post-Quantum Key Exchange (`X-Wing`: NIST FIPS 203 `ML-KEM-1024 + X25519 + PSK`):** Activated real cross-language post-quantum key agreement using RustCrypto `fips203::ml_kem_1024` on macOS/Home Box and native Apple `CryptoKit.MLKEM1024` (`@available(iOS 26.0, macOS 26.0, *)`) + pure-Swift NIST FIPS 202 `SHA3-256` on iOS 26+, with transparent negotiated `X25519 + PSK` fallback strictly on iOS 18-25 devices (100% pure Swift, zero third-party Swift packages, zero RSA crates).
- **Phase 1: PQ Forward-Secret QR Pairing & Vault Transfer (`vahren://pair-max` & `vahren://transfer`):** Upgraded local Wi-Fi QR pairing and transfers to negotiate ephemeral `X-Wing` (`ML-KEM-1024 + X25519 + transfer_key PSK`) forward secrecy (`VAHREN-LIVE-TRANSFER-PQ-v2`) with backward-compatible v1 fallback for older peers.
- **Phase 2: Live PQ Encrypted LAN Channel for Home Box GPU AI & Mac Key Presence (`GET /v1/pq/key`, `POST /v1/pq/handshake`):** Added rotating ephemeral `ML-KEM-1024 + X25519` keys, bounded 15-minute volatile sessions with strict monotonic `X-Vahren-PQ-Seq` anti-replay checks, lock-time RAM scrubbing, per-token encrypted NDJSON streaming on `POST /v1/ai/chat`, encrypted `PUT`/`GET /v1/pbee/{slot_hex}` presence payloads (bound to `pairing_auth_key` as `PhysicalPsk` alongside mutual keyed-BLAKE3 auth), and strict `--require-pq` / `VAHREN_NODE_REQUIRE_PQ=1` enforcement on `vahren-node`.
- **Phase 3: Post-Quantum Public-Key Counsel Handoffs (`VHRNCNS2`) & Live Proof Surfacing:** Added vault-encrypted `CounselPqIdentity` (`vahren-pk1:...` Public Key Card + 16-hex BLAKE3 safety fingerprint, preserved across Re-Key & Compact) and passphrase-free `VHRNCNS2` `*.vahren-counsel` export/open flows. Surfaced live negotiated key exchange status cleanly in Mac Proof Mode (`⌘I`), Paired Phone / Advanced Settings, iOS `Linked Mac Details`, and `/security/`.

## [v0.16.1] (macOS Build 23) / [v1.9.1] (iOS Build 12) - 2026-12-21
### Added & Fixed
- **Mutual Keyed-BLAKE3 LAN Response Verification (`X-Vahren-Pair-Resp`) & 33 UX Polish Passes:** Added mutual pairing response MACs across macOS and iOS, live Mac-iPhone heartbeat with desk wake lock and 25-second approval countdown haptics, iOS Application Support path and locked re-link slot preservation fixes, 2-of-2 PBEE preservation when promoting AI chat replies to notes, and evicted iCloud Drive Backup Key detection.

## [v0.16.0] (macOS Build 22) / [v1.9.0] (iOS Build 11) - 2026-12-20
### Added
- **1-Scan Mac + iPhone Max Security Onboarding & 2-of-2 Split AI Chats:** Shipped `vahren://pair-max` unified onboarding, 32-byte keyed-BLAKE3 LAN authentication (`X-Vahren-Pair-Auth`), deterministic Bonjour DHCP auto-reconnect (`Vahren-<shortId>`), and 2-of-2 PBEE splitting extended to saved Private AI Chats with offline local-queue upgrades.

## [v0.15.0] (macOS Build 21) / [v1.8.0] (iOS Build 10) - 2026-12-18
### Added
- **True RAM-Only Ephemeral Chat (macOS & iOS):** Added a 1-click **Ephemeral** mode inside Private Chat (`prepare_ephemeral_chat_turn` / `send_ephemeral_chat_streaming` in Rust + `EphemeralChatView` / `sendEphemeralMessage` in Swift). Conversations stay strictly in volatile RAM, write zero rows to SQLite, emit zero iCloud sync frames, support read-only Vault RAG citations on demand, clear immediately on **Burn Now**, and auto-wipe on Lock or Assume-Spyware focus loss.
- **Immutable Hugging Face Commit-SHA Pinning (`local_models.rs`):** Replaced all mutable `/resolve/main/` URLs across all 7 curated open-weight models (`Qwen3 1.7B/4B/8B/14B`, `Qwen 2.5 1.5B`, `Llama 3.2 3B`, `Whisper Tiny`) with verified immutable 40-character Hugging Face git commit SHA URLs paired with compiled-in SHA-256 digests and an automated unit test (`curated_models_pin_immutable_commit_shas_and_valid_sha256`).
- **Automatic Local Folder Backup (Zero Cloud, macOS):** Added optional rolling local/USB/Syncthing/NAS auto-backup (`set_local_backup_dir`, `run_local_auto_backup`, `clear_local_backup_dir`) writing `0o600` encrypted `VACUUM INTO` snapshots (latest 5 timestamped copies plus `Vahren-Latest.vahren-vault`) on debounced save and lock, strictly blocked in Travel Decoy mode.
- **Linux Desktop CI & iOS `LocalMLXEngineProtocol` Seam:** Added a `linux-desktop` Tauri v2 Clippy (`-D warnings`) and test job to `.github/workflows/ci.yml` + Linux bundle metadata in `tauri.conf.json`, and added a zero-dependency `LocalMLXEngineProtocol` + `LocalMLXModelDescriptor` seam on iOS ready for future offline MLX Swift weights.
- **Dedicated `/security/` Transparency Page, Sovereign Positioning & Real App Visuals:** Published `https://vahren.rall.digital/security/` (separating active 256-bit `XChaCha20-Poly1305` symmetric vault encryption from `vahren-core` NIST Category 5 asymmetric protocol modules, exact 4-row outbound network disclosure, explicit non-goals, honest competitor comparison, and 60-second verification), created `site/og-card.png` and real `v0.15.0` Paper Light & Obsidian Dark app screenshots, archived legacy `01`-`06` blueprint chapters into `docs/blueprint/` with target-state banners, and authored the master specification `docs/SOVEREIGN-LAUNCH-AND-ROADMAP.md`.

### Fixed
- **User Chat Bubble Leading Whitespace (`vahren-app/ui/app.js`):** Removed template indentation inside `.chat-bubble` (`white-space: pre-wrap`) so user chat messages align flush inside both Paper Light and Obsidian Dark bubbles.

## [v0.14.3] (macOS) - 2026-12-17
### Fixed
- **Touch ID Fallback & Cancel Behavior (`vahren-macos-keychain` + `main.rs` + `app.js`):** Replaced the red `"Switched to vault password."` error with structured `TouchIdUnlockOutcome` / `TouchIdCreateOutcome` states. Clicking `Use Password` inside the macOS Touch ID prompt now opens and focuses the password input cleanly with zero error, cancelling Touch ID returns silently, Touch ID-only vaults hide the misleading `"Use Passphrase"` fallback button in the native macOS sheet (and display a clear guidance note if a user opens the password form), and `LAErrorBiometryLockout` is detected accurately instead of reporting `0` fingerprints enrolled.
- **Remembered Window Size & Default Screen-Fill Zoom (`main.rs` + `tauri.conf.json`):** Persisted logical-point window bounds (`x`, `y`, `width`, `height`, `maximized`) and dark-theme boot preference to `window-state.json` (debounced 400ms + synchronous flush on close/quit), defaulting on first launch or disconnected external monitors to filling the usable macOS screen work area cleanly before `win.show()` (zero white/black startup flash).
- **UI, Scroll & State Race Fixes:** Fixed Chat thread list scrolling (`.entry-list-scroll` -> `.list-scroll`), added Chat Trash view + Undo toast on chat deletion, split `render()` scroll preservation by pane so clicking notes or chats keeps `.list-scroll` and `.sidebar` pinned and chat streaming never yanks `.chat-messages` back up, reordered `lockNow()` to invoke `lock_sanctuary` before wiping UI state (preventing an empty unlocked UI if Lockdown rejects a passwordless vault), serialized `flushSaveSilent()` with epoch/revision guards without clobbering background iCloud sync state, fixed Paper Light primary/gold/danger button hover contrast, removed the 880px Settings column cap so the Settings scrollbar hugs the right window edge, and refreshed Touch ID status on window focus on the lock screen too.

### Improved
- **Everyday Plain-English Copy & 14 WCAG-AA Feature Visuals:** Rewrote intimidating developer/crypto jargon across Settings and modals (`Home Box Sync & LAN GPU` -> `Private Home Server (Optional)` with clear everyday explanation, `Re-Key & Compact` -> `Refresh Vault Encryption`, `Markdown Preview` -> `Reading View`, `Seal for Counsel...` -> `Share Encrypted Copy...`, collapsed `.gguf`/Ollama tools under a power-user disclosure, local-timezone sync timestamps, and 1-sentence `"Do I need this?"` guidance on optional Advanced cards). Upgraded all 11 inline vector diagrams to WCAG AA contrast in Paper Light, fixed SVG text clipping and 3-of-5 envelope bracket geometry, and added 3 new visuals (`vault-local`, `backup-paper-key`, `touchid-seal`).

## [v0.14.2] (macOS) - 2026-12-17
### Fixed
- **Settings Scroll Reset Eliminated:** Added view-keyed scroll snapshot preservation inside `render()` for `.panel-scroll`, `.list-scroll`, `.editor-col`, `.chat-messages`, and `.sidebar-nav`, and changed background iCloud Drive sync ticks in Settings to update `#icloudSyncTimeLabel` in place so scrolling never jumps back to the top.
- **Permanent Note & Chat Deletion Sync Tombstones (`vahren-vault` + `vahren-sync`):** Persisted encrypted `shredded_record_ids` tombstones inside `RealVaultConfig` on permanent deletion, propagated causal `SoftDelete` frames for trashed and permanently shredded entries across both iCloud Drive folder sync and Home Box relay sync, cleared pending autosave timers on trash/shred, and triggered immediate sync after permanent deletion so shredded notes and chats never reappear.
- **Login, Lock & Recovery Polish + Full Auth Test Suite:** Reset all auth/popover/subpage UI flags on lock and destroy, refreshed iCloud Backup Key availability immediately on lock, surfaced iCloud Backup Key unlock directly on the lock screen when Touch ID is off, auto-purged stale Touch ID wraps on snapshot restore or Re-Key mismatch, added clear Backup Password prompts for passwordless vaults on Travel Decoy and Re-Key, and added the `auth_methods_e2e` suite plus permanent-delete sync regression tests.

### Added
- **Inline Feature Visuals (`svgVisual`):** Added 11 adaptive Paper Light / Obsidian Dark vector architecture diagrams inside the Mac app covering Private On-Device AI, iCloud Drive E2EE Sync, 2-of-2 Zero-Apple Split Keys, Everyday / Paired Phone / Offline Phone Protection Levels, Same Wi-Fi & Camera-Only Transfers, Home Box LAN GPU, Travel Decoy, 3-of-5 Recovery Envelopes, and Re-Key Crypto-Shredding.

## [v0.14.1] (macOS) - 2026-12-17
### Fixed
- **Native macOS Window Titlebar Theme Sync:** Replaced the hardcoded black `#0a0b0d` window background in `tauri.conf.json` with Paper Light (`#faf8f5` + `theme: Light`) and added a native `set_window_theme` command (`NSApp` appearance + `NSWindow` background) that switches the native macOS titlebar seamlessly between Paper Light and Obsidian Dark.
- **Native Touch ID Prompt Priority & Auto-Upgrade (`vahren-macos-keychain`):** Updated `vahren_dpkc_read_kek` and `evaluate_owner_presence` to explicitly evaluate `LAPolicyDeviceOwnerAuthenticationWithBiometrics` first whenever Touch ID is enrolled (presenting the native Touch ID sheet instead of defaulting to Mac password, with zero double-prompting) and automatically upgrading prior `.userPresence` Data Protection Keychain items to strict `.biometryCurrentSet` with rollback protection. Added a clear status note and 1-click **Open Touch ID Settings...** shortcut whenever macOS reports `0` enrolled Touch ID fingerprints to apps.

## [v0.14.0] (macOS) / 1.7.0 Build 9 (iOS TestFlight) - 2026-12-17

- **Ultra-Simplified UX/UI Polish & Strict 5-Stage Progressive Onboarding (macOS + iOS):**
  - **1-Tap Zero-Wall Launch:** Removed the 3-step onboarding wizard and empty-vault backup walls on macOS and collapsed iOS first launch to a single crest, editorial serif title, and `Continue with Face ID / Touch ID` button (dropping straight into primary Private Chat in under 2 seconds).
  - **Strict Milestone Unlocks (`computeJourney` + `OnboardingJourney`):** Empty middle columns collapse automatically on Day 1, iOS defaults to 3 clean tabs (`Chat`, `Vault`, `Settings`, revealing `Mac Key` only when Paired Phone mode is enabled), the 1-line encrypted Backup nudge appears only after saving a first chat or note, and Vault-aware AI controls (`Attach Note / PDF` and `Vault Memory`) unlock cleanly inside a `+` composer menu once a first Vault note exists.
  - **Refined Editorial Paper & Obsidian Dark Polish:** Upgraded both macOS (`styles.css` + unified `1.75px` stroke `svgIcon` set) and iOS (`SanctuaryTheme` adaptive alabaster `#FAF8F5` / obsidian `#0E0F11` tokens + borderless editorial `EntryEditorView`) with borderless assistant prose, generous reading measures, and consistent icon geometry.
  - **2-Level Drill-Down Settings:** Replaced the 14-card settings scroll with 4 clean essential groups (`Appearance & Lock`, `Backup & Sync`, `Private AI`, `Privacy & Updates`) plus a dedicated `Advanced & High-Security` sub-view (`AdvancedSettingsView` on iOS) keeping 100% of power and high-security features intact without cluttering everyday use.

## [v0.13.0] (macOS) - 2026-12-17
### Added
- **Instant 0-Byte On-Device AI on macOS 26+ (`vahren-apple-ai`):** Bundled an Apple-notarized, weak-linked Swift helper (`FoundationModels.framework`, targeting macOS 13+ so macOS 13 to 15 degrade cleanly) explicitly bound to on-device `SystemLanguageModel.default` (never Private Cloud Compute). macOS 26+ Apple Silicon Macs now open directly into working 100% offline Private Chat in 0 seconds with 0 bytes downloaded while optionally upgrading to larger `Qwen 3` GGUFs in the background.
- **8-Way Parallel Resumable Range Downloader & Single-Pass SHA-256 Verification (`local_models.rs`):** Upgraded model downloads from single-stream non-resumable `curl` to 8 parallel atomic 32 MiB HTTP/2 Range workers (measured **3.5x faster** on Hugging Face CloudFront, 87.5 MB/s vs 25.2 MB/s) with live `MB/s` speed, ETA, Pause/Resume chunk preservation, Discard Partial, and single-pass streaming assembly + SHA-256 pin verification (eliminating the frozen 99% verification stall).
- **Faster First-Run Model Sizing & Opt-In Local GGUF Scanner:** Added SHA-256-pinned **Qwen 3 1.7B Fast Starter (1.28 GB)**, tuned first-run recommendations (`Qwen 3 4B` 2.5 GB on <=16 GB Macs, `Qwen 3 8B` 5.0 GB on 24 GB+ Macs instead of forcing 9.0 GB on first click), made model downloads non-blocking with a live top aura progress pill across tabs, and added an opt-in read-only **Scan Existing Models on This Mac** button (LM Studio, Hugging Face cache, Downloads) backed by server-side opaque tokens.

## [v0.12.1] (macOS) - 2026-12-16
### Added
- **Bring Your Own Model (`Load Custom .gguf File...`) on macOS:** Added a native macOS file picker (`load_custom_gguf_dialog`, strictly gated behind unlocked Real mode with zero JS path injection) plus `verify_custom_gguf_file` (`GGUF` binary magic header + 16 MiB minimum size check) directly inside both the **Private Chat** bar and **Settings -> Private On-Device AI**. Users can now load any local `.gguf` file on their Mac (fine-tuned, coding, domain-specific, or community-modified/abliterated) straight onto Vahren's bundled Apple-notarized Metal `llama-server` (`127.0.0.1:18434`, 16K/32K context, `--ngl 99`, 100% offline, zero Ollama required) while Vahren's curated 1-click list remains strictly official upstream SHA-256-pinned weights.

## [v0.12.0] (macOS) / 1.6.0 Build 8 (iOS TestFlight) - 2026-12-16
### Added
- **Private Encrypted AI Chat as Primary Experience (`VHRNCHAT1`, macOS + iOS):**
  - Elevated **Private Chat** to Tab 1 / default landing workspace after unlock on both macOS and iOS (with **My Vault** directly beside it, while Travel Decoy stays strictly decoy-only with zero sign of Private Chat).
  - Stored multi-turn AI conversations inside Vahren's existing 512-byte padded `XChaCha20-Poly1305` `records` table (`VHRNCHAT1` codec, `chat-...` IDs, tag `__vahren_chat__`), automatically inheriting forensic uniformity, Assume-Spyware 1-thread-in-RAM isolation & blur-clearing, Re-Key crypto-shredding, `.vahren-counsel` attorney/clinician transcript exports, and zero-migration Mac <-> iPhone E2EE `.vframe` sync with deterministic message-union merge (zero conflict copies when Mac and iPhone append turns offline).
  - **Bundled Apple-Notarized Metal `llama-server` on macOS (`b13385`):** Shipped pinned official Apple Silicon `llama-server` + signed `libggml`/`libllama`/`libmtmd` dylibs directly inside `Vahren.app` (zero Homebrew or terminal dependency), dynamic `--ctx-size` (`16384` / `32768`) + `--ngl 99` Metal GPU offload, RAM-tiered `Qwen3` 4B / 8B / 14B open-weight recommendations, and **upstream-pinned SHA-256 verification** on every downloaded model before launch.
  - **Volatile In-RAM Vault & PDF RAG:** Pure-Rust in-RAM PDF text extraction (`flate2` `/FlateDecode` + raw streams, zero temp files, zero plaintext disk index), explicit **Attach Note / PDF** pinning, opt-in BM25 **Vault Memory** (paused automatically in Assume-Spyware Mode), clickable source citations, and 1-click **Save to Vault** promotion.
  - **Unlimited Offline ChatGPT & Claude Importers:** Lifted the 200-conversation cap and added deduplicated offline import of both ChatGPT `conversations.json` (walking `current_node -> parent`) and Anthropic Claude `conversations.json` directly into resumable encrypted `VHRNCHAT1` threads.
  - **Home Box LAN GPU Streaming Offload (`vahren-node` / `vahren-relay`):** Added `GET /v1/ai/models` and zero-log NDJSON streaming `POST /v1/ai/chat` proxying strictly to Home Box's `127.0.0.1` loopback LLM so both Mac and iPhone can offload larger local models over LAN/Tailscale with zero plaintext persistence.
  - **Native iOS Private Chat (`1.6.0`, Build `8`):** Built SwiftUI `PrivateChatView` + `PrivateChatDetailView` with strictly on-device Apple **Foundation Models** (`iOS 26+` `SystemLanguageModel.default`, works even in Offline Phone Mode), Home Box LAN GPU streaming client, volatile in-RAM Vault Memory + pinned notes sheet, Save-to-Vault promotion, 28 Swift tests, and a live **Rust (Mac) <-> Swift (iPhone)** concurrent `VHRNCHAT1` chat merge interop test.
  - Published primary-source research dossier [research/private-llm-conversations-and-competitor-landscape.md](./research/private-llm-conversations-and-competitor-landscape.md).

### Fixed
- Coalesced background iCloud Drive sync tasks (`backgroundICloudSyncTask`) in `SanctuaryStore.swift` so explicit `syncICloudDriveNow(silent: false)` cleanly awaits any in-flight background save sync instead of returning early.

## [v0.11.0] (macOS) / 1.5.0 Build 7 (iOS TestFlight) - 2026-12-16
### Added
- **Seamless Shared Mac <-> iPhone iCloud Drive E2EE Sync (`iCloud.digital.rall.vahren`):**
  - Enabled Apple's native shared Ubiquity Container (`iCloud.digital.rall.vahren`, publicly visible in Finder & the iOS Files app as `iCloud Drive / Vahren` via `NSUbiquitousContainers`) across BOTH the Apple-notarized macOS Developer ID build and the native SwiftUI iOS App Store/TestFlight build.
  - **macOS (`v0.11.0`, build `13`):** Resolves the shared Ubiquity Container natively via `URLForUbiquityContainerIdentifier` in `vahren-macos-keychain`, automatically and non-destructively migrates any prior `v0.9.0`/`v0.10.0` `com~apple~CloudDocs/Vahren` folder, and supports 1-click bootstrapping of a fresh Mac directly from an iPhone-created iCloud vault (`initialize_from_verified_roots`, without requiring a prior SQLite snapshot).
  - **iOS (`1.5.0`, Build `7`):** Built byte-for-byte Rust wire-compatible `CloudBackupKeyService.swift` (`VHRNICBK1` Mode A Apple iCloud Keychain E2EE sharing `digital.rall.vahren.icloud.backup.kek.v1` + Mode B Zero-Apple 2-of-2 Split `VHRN-K2-...`) and `ICloudDriveFolderSync.swift` (4 KiB-padded `XChaCha20-Poly1305` per-device hash-chained `.vframe` streams + deterministic causal-frontier merge across both My Vault and Shared Folder).
  - Added 1-tap **Restore & Unlock with iCloud Keychain** / **2-of-2 Split** cards on the iOS Welcome & Lock screens, an **iCloud Drive & Mac Sync** Settings card, automatic background sync on unlock/save/delete/foreground return, and strict structural bans in Travel Decoy and Offline Phone modes.
  - Added a live bidirectional **Rust (Mac) <-> Swift (iPhone)** cross-language interop test proving zero-conflict convergence and byte-for-byte `compute_delta_rev_hash` & `VHRNICBK1` compatibility.

### Fixed
- Aligned `CloudBackupKeyMode::Split2Of2ZeroApple` `serde` wire serialization explicitly to `"split_2_of_2_zero_apple"` (with backward-compatible alias `"split2_of2_zero_apple"` on both Rust and Swift) so 2-of-2 Split Backup Keys roundtrip cleanly across Mac UI, Rust core, and Swift iOS.

## [v0.10.0] (macOS) - 2026-12-15
### Added
- **Confidence-Inspiring iCloud Drive Backup Key & Offline Trust Card (`vahren-sync::backup_key`, `vahren-macos-keychain`):**
  - Writes a visible, clickable offline Trust & Recovery Card (`Vahren-Backup-Key.html`, strict `default-src 'none'` CSP, zero plaintext secrets, live Vault Fingerprint + Last Verified Sync UTC + honest protection badge + 3-step recovery walkthrough) alongside an encrypted `VHRNICBK1` Backup Key envelope (`Vahren-Backup-Key.vahren-key`) right inside `iCloud Drive / Vahren/`.
  - **Hybrid Security Model (Independent of Slot 0 Password & Slot 2 Printed 24-Word Key):**
    - **1-Click Default (`Apple iCloud Keychain E2EE`):** Seals `Vahren-Backup-Key.vahren-key` under a random 256-bit wrapping key stored strictly inside Apple's end-to-end encrypted iCloud Keychain (`kSecAttrSynchronizable = YES` + `kSecUseDataProtectionKeychain = YES` inside `DMB6NPW4DS.digital.rall.vahren`, gated by `LAContext` owner presence), unblocking 1-click iCloud backup for Touch-ID-only vaults and 1-click **Restore & Unlock with iCloud Keychain** on Mac #2.
    - **Optional 1-Click Upgrade (`Zero-Apple-Trust 2-of-2 Split Key`):** Purges Apple iCloud Keychain completely and combines a 256-bit Cloud Half in `iCloud Drive / Vahren/` with a typo-checked 160-bit Crockford Base32 Personal Half (`VHRN-K2-...`) saved in Apple Passwords, 1Password, or a printed wallet card.
  - Added 1-click local Touch ID enrollment (`touchid_enable_from_unlocked`) after restoring a Touch-ID-only vault on Mac #2, Lock Screen iCloud Backup Key unlock, Re-Key revocation cleanup, and 4 new cryptographic/Trust Card unit tests.

## [v0.9.0] (macOS) - 2026-12-15
### Added
- **Opt-In iCloud Drive Encrypted Backup & Multi-Mac Sync (`vahren-sync::folder`):**
  - Keeps live SQLite WAL strictly local (`~/Library/Application Support/digital.rall.Vahren/vault.db`, eliminating cloud WAL corruption) and mirrors atomic `VACUUM INTO` encrypted snapshots (`vahren-vault-snapshot.db`), immutable 4 KiB-padded `XChaCha20-Poly1305` hash-chained per-device frames (`frames/<stream>/<opaque_peer>/*.vframe`), and encrypted attachment blobs (`attachments/<stream>/*.vatt`) into `iCloud Drive / Vahren` or any user-chosen folder (Dropbox, Google Drive, Syncthing, NAS, external drive).
  - Uses per-machine local `machine.salt` device IDs and deterministic causal-frontier CRDT merging so concurrent offline edits across multiple Macs never collide, never create iCloud conflict copies, propagate Trash/Restore cleanly, and never silently drop writing.
  - Structurally excludes Travel Decoy (`DecoySyncForbidden`, zero visibility when unlocked in Decoy mode) and excludes Two-Half Presence (`PBEE`) notes from Tier-1 sync frames.
  - Enforces a safety check requiring a Backup Password or 24-word Backup Key before enabling iCloud Drive sync on Touch-ID-only vaults (since Touch ID KEKs are hardware-bound to one Mac).
  - Auto-detects an existing `iCloud Drive / Vahren` encrypted snapshot on first launch on a second Mac with 1-click **Restore from iCloud Drive** (plus **Restore from an encrypted sync folder**), automatically pulling incremental frames on unlock, save, attachment change, and lock.

## [v0.8.2] (macOS) - 2026-12-15
### Added
- **Permanent Destroy Vault (`destroy_vault`):** Added **Destroy This Vault** in both **Settings -> Advanced Protection (Danger Zone)** and the Lock screen's **More options** menu (requires typing `DELETE`). Overwrites all 3 header slots with random noise to crypto-shred wrapped root keys, purges the Touch ID KEK from macOS Data Protection Keychain, wipes `vault.db` / `-wal` / `-shm` / `.touchid-wrap`, and resets cleanly to first-launch onboarding.
- **Plain-English 3-of-5 Envelope Recovery Guide:** Added a 3-step inline walkthrough to both the **3-of-5 Shared Recovery Envelopes** screen and the **3-of-5 Envelope Recovery** modal so creating, handing out, rehearsing, and opening 3-of-5 envelopes is self-explanatory.

### Fixed
- **Paper Theme Redesign:** Fixed hardcoded dark charcoal backgrounds on the top status bar (`.aura-bar`) and notes list column (`.entry-list-col`), fixed low-contrast badge and status text colors on light Paper surfaces, and changed the 4 starter cards into a balanced 2x2 grid.
- **Sharper Zero-Trust Copy:** Removed soft wellness wording (`gentle`, `quiet`, `quietly`, etc.) across the macOS app, local AI prompts, website, privacy guide, and browser preview, enforced permanently in `scripts/check-site-sync.py`, and adopted **Zero-Trust**, **Post-Quantum**, **Local-First**, and **Air-Gapped** terminology.

## [v0.8.1] (macOS) - 2026-12-15
### Fixed
- **Touch ID Default Onboarding on Macs Without Enrolled Fingerprints Yet:** First launch now defaults to the Touch ID / Mac Unlock screen on every signed, entitled Mac (`kSecAccessControlBiometryCurrentSet` when Touch ID is enrolled; `kSecAccessControlUserPresence` in macOS Data Protection Keychain with a 1-click **Set Up Touch ID in System Settings** button and automatic focus refresh when Touch ID is not yet enrolled or in clamshell mode, switching to Touch ID automatically once a fingerprint is added).

## [v0.8.0] (macOS) - 2026-12-15
### Added
- **Touch ID Default First-Launch Onboarding (macOS):** First launch on Touch ID-capable signed builds now defaults to 1-click **Create My Vault with Touch ID**, generating a CSPRNG 256-bit vault root wrapped behind Apple's `.biometryCurrentSet` Data Protection Keychain KEK (leaving Header Slot 0 as uniform chaff until the user optionally adds a Backup Password via `set_initial_passphrase` or prints their 24-word Backup Key). Includes self-lockout protection on `touchid_disable` and `⌘⇧L` Lockdown, a warm post-first-note Safety Net banner, and a 1-click fallback to password setup (with Touch ID opt-in checked by default).
- **Sparkle 2 Auto Critical Updates (`vahren-macos-updater`):** Embedded official Sparkle `2.11.0` (`Sparkle.framework` + `Downloader.xpc`, `Installer.xpc`, `Autoupdate`, `Updater.app` all Developer ID-signed inside-out and Apple-notarized) wired via an in-process Objective-C ARC bridge (`#![deny(unsafe_code)]`, runtime `NSBundle` load so Linux CI and `cargo test` require zero framework link dependencies). Enforces `SUEnableSystemProfiling = false` (zero telemetry), enables background downloading and unskippable `<sparkle:criticalUpdate/>` security updates from EdDSA-signed `https://vahren.rall.digital/appcast.xml`, adds native macOS `Vahren -> Check for Updates...` menu integration, and exposes a toggleable **Security & Critical Updates** card in Settings.
- **Automated Appcast & Site-Sync Guard (`scripts/update-appcast.py`, `scripts/check-site-sync.py`):** Signs both the stapled `.zip` update archive and `site/appcast.xml` itself with a dedicated Vahren EdDSA key (`digital.rall.vahren`) and verifies Mac/iOS version parity and valid XML signatures in CI.

## [v0.7.0] (macOS) / 1.4.0 Build 6 (iOS TestFlight) - 2026-12-15
### Changed
- **3-Level Protection Picker (Both Mac & iOS):** Collapsed fragmented security toggles into one plain-English picker (**Everyday**, **Paired Phone**, and **Offline Phone**), tucking Home Box sync, manual URL pairing, Travel Decoy, and cryptographic inspection cleanly into Advanced / More Options.
- **One Universal "Scan" Button:** Replaced 4 separate QR flows with a single auto-detecting scanner on iPhone (`UniversalQRScannerSheet`, also available right on first launch) and Mac (`Scan`) that handles Wi-Fi device links, zero-password single notes, and whole-vault camera transfers seamlessly.
- **Unified "Move Whole Vault" Flow & Plain-English Copy:** Merged device transfer into a single 2-tab sheet (**Same Wi-Fi** vs **Camera Only**) and moved protocol codes (`VUR1`, `VHRNNT01`, `VHRNBK01`, `BLAKE3`, block counts) strictly into Proof Mode (`⌘I`).

## [v0.6.0] (macOS) / 1.3.0 Build 5 (iOS TestFlight) - 2026-12-14
### Added
- **iOS Cold Phone Mode (Offline Kernel Separation):**
  - Added `RadioSafetyMonitor` (`NWPathMonitor`) with a live top red **Radio Detected** alarm banner and quick **Lock** button whenever Wi-Fi, Cellular, or Ethernet is active in Cold Phone Mode.
  - Hard-blocked all network paths (`Mac Key`, Home Box sync, Wi-Fi QR transfer, and Home Box recovery) when Cold Phone Mode is enabled, with an offline emerald banner and quick **Scan QR** action in My Vault.
- **Bidirectional Single-Note & Backup Optical QR (`Mac <-> Cold iPhone`, `VHRNNT01` + `VHRNBK01` + `VUR1`):**
  - Added vault-root-authenticated single-note optical envelopes (`VHRNNT01`, `XChaCha20-Poly1305` keyed via `BLAKE3_keyed(primary_root, "VAHREN-OPTICAL-NOTE-KEY-v1")`) wire-compatible between Swift and Rust for instant 2-second single-note optical exchange with zero password prompts.
  - Added Mac webcam `VUR1` optical QR scanner inside `Vahren.app` powered by pure-Rust `rqrr` (`forbid(unsafe_code)`, zero RSA, Hardened Runtime `com.apple.security.device.camera` + `NSCameraUsageDescription`) supporting both `VHRNNT01` single notes and `VHRNBK01` backups plus a manual paste fallback.
  - Added 1-click **Optical QR** toolbar actions on both macOS and iOS note editors (`Send via Optical QR` / `Scan QR`).

## [v0.5.0] (macOS) / 1.2.0 Build 4 (iOS TestFlight) - 2026-12-14
### Added
- **Assume-Spyware Mode (Tier 1 Blast-Radius Containment):**
  - macOS High-Isolation Mode keeps at most 1 decrypted note body in UI memory at a time, defers PBEE split-note materialization until a single note is clicked (`open_record`), clears editor memory on switch/blur, pauses bulk in-RAM memory indexing, and sets OS window capture protection (`setContentProtected`, with honest macOS 15+ `ScreenCaptureKit` caveat).
  - iPhone Mac Key per-note physical tap approval (`Approve 1 Note` / `Deny`) across all tabs on `GET /v1/pbee/{slot_hex}` with immediate `HTTP 429` rejection of concurrent bulk scraping requests.
  - iOS 17+ `@Environment(\.isSceneCaptured)` instant blur curtain during screen recording or mirroring.
- **Zero-Radio Optical Air-Gap QR Bridge (Tier 2 `VUR1` + `VHRNBK01`):**
  - Pure-Rust (`vahren-vault::ur_qr`) and pure-Swift (`AnimatedURBridge`) wire-compatible rateless Luby/XOR fountain-coded animated QR protocol in QR Alphanumeric Mode, surviving arbitrary dropped camera frames.
  - Pure-Rust RFC 2898 `PBKDF2-HMAC-SHA256` + `XChaCha20-Poly1305` `.vahren-backup` (`VHRNBK01`) archive sealing/opening interoperable with iOS `EncryptedBackupArchive`.
  - macOS looping SVG optical QR player and iOS continuous `AVFoundation` optical scanner + player.
- **Endpoint-Compromise Research Dossier:** Published 63-source primary research in `research/assume-spyware-architecture.md`.

### Fixed
- Upgraded GitHub Pages workflow to `actions/upload-pages-artifact@v4`.
- Scoped `isRemotePresence` inside `buildEntryListInnerHtml()` and `renderJournalSplit()` in `vahren-app/ui/app.js`.
- Prevented `inspect_disk_proof` (`inspect_location`) from issuing extra `GET /v1/pbee/{slot}` requests on remote companions.

## [v0.4.0] (macOS) / 1.1.0 Build 3 (iOS TestFlight) - 2026-12-13
### Added
- Single-use 120s local Wi-Fi QR vault transfer (`Mac <-> iPhone` and `Phone <-> Phone`) encrypted with `XChaCha20-Poly1305` (Travel Decoy strictly excluded).
- Cross-platform passphrase-encrypted `.vahren-backup` (`VHRNBK01`) export/import plus explicit `isExcludedFromBackup = true` iCloud Backup exclusion on iOS.
- 24-word Home Box (`vahren-node`) disaster restore capsules (`VHRNRC01`) verified live against Rust `vahren-node`.

## [v0.3.0] (macOS) / 1.0.0 Build 1 & 1.0.1 Build 2 (iOS) - 2026-12-13
### Added
- Native SwiftUI iOS 18+ app (`vahren-ios/`) submitted to Apple App Review (`1.0.0`, Data Not Collected) and Internal TestFlight (`1.0.1` Build `2` with 1-tap Face ID-first onboarding and 6-word passphrase generator).
- 1-click Bonjour (`_vahren-pbee._tcp`) discovery on macOS for nearby iPhone Mac Key companions and Home Boxes.
- Pure-Swift BLAKE3 + `HChaCha20` + `XChaCha20-Poly1305` encrypted sync interoperable with Rust `vahren-node`.
- Official Homebrew tap (`ericrall/homebrew-vahren`) for `Vahren.app` cask, `vahren-cli`, and `vahren-node`.

## [v0.2.0-alpha] (macOS) - 2026-12-11
### Added
- Developer ID-signed and Apple-notarized `Vahren.app` (Tauri v2, `connect-src 'none'`), `vahren-core` (FIPS 203 `ML-KEM-1024`, FIPS 205 `SLH-DSA`, `X25519`), `vahren-vault`, `vahren-cli`, `vahren-sync`, `vahren-relay`, `vahren-node`, `vahren-ffi`, and `vahren-macos-keychain` (`.biometryCurrentSet` random 32B KEK wrap).
- Internal security review (`security/INTERNAL-SECURITY-REVIEW.md`, 16 findings remediated) and plain-English privacy guide (`https://vahren.rall.digital/guide/`).
