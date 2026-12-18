# Assuming OS-Level Spyware by Default: Threat Reality, the Trusted I/O Boundary, and Survival Architectures

**Prepared for:** Vahren Architectural Design (Layer 3 Cryptography & Layer 6 Adversarial Threat Model)  
**Date:** December 15, 2026  
**Epistemic Standard:** Primary sources only (official security engineering publications from Apple Security Research, Google Project Zero, Google TAG/GTIG, Microsoft Learn, Citizen Lab, Amnesty International Security Lab, Qubes OS, Trustworthy Systems / seL4, GrapheneOS, Betrusted / Precursor / Xous, OpenTitan, Tillitis, Tails, GlobalPlatform, Blockchain Commons, and peer-reviewed IEEE / ACM / USENIX papers).  
**Related Documents:** [Layer 3: Cryptographic & Enclave Architecture](../docs/blueprint/03-cryptographic-and-enclave-architecture.md) | [Layer 6: Adversarial Threat Model](../docs/blueprint/06-adversarial-threat-model-and-verification.md) | [Post-Quantum Cryptography Research](./post-quantum-cryptography.md)

---

## Executive Summary

**Yes: for high-stakes personal writing, legal and medical records, and lifelong archives, assuming that the user's everyday general-purpose operating system (macOS, Windows, iOS, or Android) is already compromised by spyware is the only intellectually honest baseline threat model in 2026.**

Three converging empirical realities force this conclusion:

1. **Endpoint Compromise Is Industrialized and Normalized (2024-2026):** Commercial Surveillance Vendors (CSVs) such as NSO Group (Pegasus), Paragon Solutions (Graphite), and Intellexa (Predator) continue deploying zero-click and one-click exploit chains across updated phones, while Google Threat Intelligence Group (GTIG) and Amnesty Security Lab document an expanding mercenary exploit supply chain that rivals or outpaces traditional state actors in in-the-wild zero-days. Simultaneously, mainstream operating systems themselves are introducing continuous screen-capture telemetry (most visibly Microsoft Windows Recall), and commodity malware routinely harvests plaintext through accessibility APIs, screen recording permissions, and userland memory scraping.
2. **The Physics of the Trusted I/O Boundary Cannot Be Patched in Pure App Software:** Traditional end-to-end encryption (E2EE) and post-quantum storage ciphers protect data *in transit* and *at rest*, never *in use* on a hostile endpoint. Once a note is decrypted into process RAM, composited onto a shared OS framebuffer, or typed through a shared OS Human Interface Device (HID) stack, no pure software application running on that OS can hide the plaintext from kernel, root, compositor, or DMA-level spyware. Even OS-provided anti-capture APIs have hard, documented limits: on **macOS 15 (Sequoia)** and later, Apple's `ScreenCaptureKit` ignores `NSWindow.SharingType.none` (breaking Tauri's `set_content_protected(true)` and Electron's equivalent), and Apple deprecated `UIScreen.isCaptured` on iOS in favor of `UITraitSceneCaptureState` / `isSceneCaptured`, which still only observes cooperative system capture rather than blocking kernel implants.
3. **Surviving an Infected Host Requires Moving the Trust Boundary Outside the Everyday OS:** Primary-source security engineering across hardware wallets, FPGA pocket computers (Precursor / Xous), open silicon Roots of Trust (OpenTitan, Tillitis TKey), bare-metal hypervisor compartmentalization (Qubes OS), formally verified microkernels (seL4), hardware memory tagging (GrapheneOS MTE, Apple A19 Memory Integrity Enforcement), and fountain-code optical air-gaps (Blockchain Commons `UR`) converges on a clear **4-Tier Architecture Ladder for Vahren**:
   - **Tier 1 (Immediate Software, Blast-Radius Containment):** Per-note Just-In-Time (JIT) decryption decoupled from metadata listing, paired with **Per-Note Physical Approval on the iPhone Mac Key** (`LocalPresenceServer` gating `GET /v1/pbee/{slot_hex}`), single-note RAM zeroization, and honest OS capture hygiene. Root spyware on a Mac can no longer bulk-exfiltrate 1,000 notes; it sees at most the single entry the human physically approves and opens.
   - **Tier 2 (Zero-New-Hardware Today, Clean Offline Trusted I/O Appliance):** A wiped spare iPhone or iPad kept permanently in Airplane Mode + Lockdown Mode (zero Apple ID, zero SIM/eSIM, zero browser/messaging use), syncing encrypted Vahren vaults and deltas to `vahren-node` or another device via **Blockchain Commons `UR` animated QR codes** (zero radio, zero USB driver stack).
   - **Tier 3 (Amnesic Sessions):** Verified read-only Tails or hardened live Linux media running `vahren-cli` / Linux Vahren for clean ephemeral sessions that bypass an infected local macOS/Windows installation (subject to host firmware and physical keylogger limits).
   - **Tier 4 (Dedicated Hardware Endgame: Vahren Pocket):** A purpose-built pocket writing and vault device following the Precursor / OpenTitan lineage (matte E-Ink display, physical keyboard, auditable RISC-V/FPGA or open silicon RoT, minimal memory-safe Rust microkernel, zero cellular baseband, and optical QR sync), removing the general-purpose OS attack surface altogether.

---

## 1. Why "Assume Spyware" Is the Honest Threat Model (2024-2026 Reality)

For two decades, consumer security architecture assumed a clean split: networks and cloud servers are untrusted, while the user's personal computer or phone is a trusted endpoint. Between 2021 and 2026, primary-source forensic evidence from threat researchers, OS vendors, and civil-society labs dismantled that assumption across four distinct attack classes.

### 1.1 Industrialized Zero-Click Commercial Spyware

Mercenary spyware is no longer an exotic nation-state rarity reserved for heads of state; it is a commercialized, multi-vendor market with modular exploit brokers targeting journalists, lawyers, executives, opposition figures, and civil society worldwide.

* **Commercial Surveillance Vendors (CSVs) at Scale:** In its flagship *Buying Spying* report ([Google TAG, 2024](https://blog.google/threat-analysis-group/commercial-surveillance-vendors-google-tag-report/)), Google's Threat Analysis Group documented tracking roughly 40 commercial surveillance vendors globally. In late 2025, Google Threat Intelligence Group reported that despite U.S. sanctions and export controls, Intellexa (maker of **Predator**) continued operating and sourcing modular mobile zero-day exploit chains ([Google Cloud Threat Intelligence, 2025](https://cloud.google.com/blog/topics/threat-intelligence/intellexa-zero-day-exploits-continue)).
* **Upstream Exploit Supply Chains (2026):** Amnesty International's Security Lab published two landmark 2026 investigations: *Inside Pegasus* ([Amnesty Security Lab, July 2026](https://securitylab.amnesty.org/latest/2026/07/inside-pegasus-the-evolution-of-the-worlds-most-notorious-spyware/)), analyzing internal NSO Group technical documentation disclosed through U.S. litigation, and *The Spyware Supply Chain Behind Intellexa's Zero-Day Arsenal* ([Amnesty Security Lab, December 2026](https://securitylab.amnesty.org/latest/2026/12/the-spyware-supply-chain-behind-intellexas-zero-day-arsenal/)), tracing commercial zero-day brokers feeding mobile exploits directly into mercenary spyware platforms.
* **Paragon Solutions "Graphite" (2025 Zero-Click WhatsApp Exploit):** In early 2025, The Citizen Lab mapped Paragon Solutions' **Graphite** spyware infrastructure and collaborated with Meta after WhatsApp disrupted a zero-click exploit campaign targeting more than 90 individuals across over 20 countries, including journalists and human rights workers in Europe ([Citizen Lab, 2025](https://citizenlab.ca/research/a-first-look-at-paragons-proliferating-spyware-operations/)). Targets had end-to-end encrypted WhatsApp installed; Graphite compromised the endpoint itself without requiring a click.
* **NSO Group FORCEDENTRY and BLASTPASS (Zero-Click iOS Chains):** Google Project Zero's technical dissections demonstrated just how deeply zero-click chains penetrate hardened mobile OSes:
  * **FORCEDENTRY** exploited an integer overflow in Apple's ImageIO JBIG2 PDF decoder to build a virtual logic-gate computer in memory for remote code execution ([Project Zero, Dec 2021](https://projectzero.google/2021/12/a-deep-dive-into-nso-zero-click.html)), then escaped the sandbox using logic bugs that bypassed hardware mitigations ([Project Zero, Mar 2022](https://googleprojectzero.blogspot.com/2022/03/forcedentry-sandbox-escape.html)).
  * **BLASTPASS** bypassed Apple's BlastDoor iMessage sandbox on fully patched iOS 16.6 by delivering malicious WebP image payloads inside PassKit attachments (`CVE-2023-41064` / `CVE-2023-41061`) ([Citizen Lab, Sep 2023](https://citizenlab.ca/blastpass-nso-group-iphone-zero-click-zero-day-exploit-captured-in-the-wild/); [Project Zero, Mar 2025](https://googleprojectzero.blogspot.com/2025/03/blasting-past-webp.html)).
* **Operation Triangulation (Hardware MMIO Bypass):** Kaspersky GReAT's forensic dissection of **Operation Triangulation** revealed a four-zero-day iMessage zero-click chain (`CVE-2023-41990`, `CVE-2023-32434`, `CVE-2023-32435`, `CVE-2023-38606`) that bypassed Apple's hardware-enforced Page Protection Layer (PPL) on A12-A16 SoCs by writing directly to undocumented, device-tree-absent hardware Memory-Mapped I/O (MMIO) registers near the graphics coprocessor (`0x206040000`, `0x206140000`, `0x206150000`) ([Securelist, Dec 2023](https://securelist.com/operation-triangulation-the-last-hardware-mystery/111669/)). Even hardened software boundaries fail when an undocumented silicon interface sits beneath them.

### 1.2 First-Party OS Screen Scraping and AI Telemetry

A second, historically unprecedented shift occurred in 2024-2026: **the operating system vendor itself began building continuous screen-scraping pipelines directly into the OS** to feed local and hybrid AI assistants.

* **Microsoft Windows Recall:** Microsoft introduced **Recall** on Copilot+ PCs to capture periodic screenshots of the user's active desktop and build a locally indexed OCR and vector database of everything displayed on screen ([Microsoft Windows Experience Blog, Sep 2024](https://blogs.windows.com/windowsexperience/2024/09/27/update-on-recall-security-and-privacy-architecture/); [Microsoft Learn Recall Developer Docs](https://learn.microsoft.com/en-us/windows/apps/develop/windows-integration/recall/)). After intense security criticism of the initial plaintext SQLite preview, Microsoft re-architected Recall to be opt-in, encrypted inside Virtualization-Based Security (VBS) enclaves, gated by Windows Hello Enhanced Sign-in Security (ESS), and paired with on-device sensitive-content classification (Microsoft Classification Engine).
* **Why "Local AI Telemetry" Still Breaks Endpoint Secrecy:** Even when kept local inside a VBS enclave, an OS-wide screenshot database converts ephemeral on-screen plaintext (including disappearing messages, decrypted journal notes, and privileged drafts) into a single high-value forensic archive indexed for instant semantic search. Any credential compromise, Windows Hello unlock, coerced access, or future OS policy change exposes everything ever rendered on screen.
* **Signal's Forced DRM Workaround:** Because Windows initially lacked a dedicated developer API to opt sensitive applications out of Recall snapshots, **Signal Desktop** took the extraordinary step of enabling Windows' DRM-style screen-capture exclusion flag (`SetWindowDisplayAffinity`) by default on Windows 11 so Recall captures only a blank rectangle ([Signal Blog, May 2025](https://signal.org/blog/signal-doesnt-recall/)). Signal explicitly warned users that app-level flags are a stopgap and that accessibility software can conflict with them.

### 1.3 Accessibility, Screen Recording, and Commodity Infostealer Malware

Even without a million-dollar zero-day exploit, everyday desktop and mobile endpoints suffer constant exposure to commodity spyware that abuses legitimate OS extension APIs:

* **Android `AccessibilityService` Abuse:** Banking trojans and stalkerware routinely weaponize Android's `AccessibilityService` API to inspect live UI view hierarchies (`AccessibilityNodeInfo`), capture keystrokes (`AccessibilityEvent`), draw phishing overlays, and inject synthetic clicks. In response, Google added developer opt-out controls like `accessibilityDataSensitive` and blocked high-risk permission grants during active phone calls ([Android Developers Blog](https://developer.android.com/blog/posts/enhancing-android-security-stop-malware-from-snooping-on-your-app-data); [Google Security Blog, 2025](https://blog.google/security/whats-new-in-android-security-privacy-2025/)).
* **macOS Input Monitoring, Screen Recording, and Userland Stealers:** On macOS, Apple enforces app privacy permissions through Transparency, Consent, and Control (TCC) covering Input Monitoring (keystroke capture), Screen Recording, Accessibility, and Data Vaults ([Apple Platform Security: Protecting App Access to User Data](https://support.apple.com/guide/security/protecting-app-access-to-user-data-secc01781f46/web)). Yet once a user is tricked into granting Accessibility or Screen Recording to a rogue utility, or once malware obtains user privileges on a non-sandboxed desktop, standard macOS processes can invoke AppleScript, prompt for passwords, read unencrypted clipboard/window state, or inspect memory of non-hardened processes.

### 1.4 Why Traditional E2EE Collapses Against a Hostile OS

End-to-end encryption (Signal Protocol, PGP, `ML-KEM-1024` + `XChaCha20-Poly1305` vaults) guarantees mathematically strong confidentiality **between two cryptographic endpoints**. It makes no claim about what happens *inside* an endpoint after decryption.

| Security Layer | Protects Against | Fails Completely Against |
| :--- | :--- | :--- |
| **TLS 1.3 / Hybrid PQC Transport** | Passive wiretaps, ISP/network MITM, Harvest-Now-Decrypt-Later | Compromised sender or receiver OS |
| **Zero-Knowledge Encrypted Vault at Rest (`Argon2id` + `XChaCha20-Poly1305`)** | Stolen powered-off laptop, cloud server breach, server subpoena, cold disk imaging | Live spyware on an unlocked OS reading decrypted RAM, keystrokes, or framebuffer |
| **Client-Side Local AI (`127.0.0.1`)** | Cloud AI prompt retention, third-party discovery (*U.S. v. Heppner*) | Local OS screen scrapers, keyloggers, or root memory dumpers |
| **Two-Half PBEE Split (Static / Auto-Fetch)** | Stolen laptop alone (holds 0 bits offline) | Root spyware running on the Mac *while the second half is continuously reachable without per-note human gating* |

**Bottom line:** Treating the host OS as trusted creates a brittle single point of catastrophic failure. Designing under an **"Assume Spyware"** threat model does not mean giving up on cryptography; it means explicitly separating what cryptography on an everyday OS can contain (blast radius, at-rest secrecy, zero server possession) from what requires a **hardware-enforced Trusted I/O boundary**.

---

## 2. The Hard Physics of Endpoint Compromise (The Trusted I/O Boundary)

Why can no pure software app (not Signal, not 1Password, not Vahren) hide plaintext from a compromised host OS once the user reads or edits that plaintext? The answer is not a missing API or an implementation bug. It is an architectural theorem rooted in how general-purpose operating systems multiplex hardware.

### 2.1 The Trusted Path Problem

Classic computer security formalized this problem over forty years ago in the U.S. Department of Defense *Trusted Computer System Evaluation Criteria* (DoD 5200.28-STD, the "Orange Book") and later codified it in **NIST SP 800-53 Control SC-11 (Trusted Path)** ([NIST CSRC Glossary: Trusted Path](https://csrc.nist.gov/glossary/term/trusted_path)). A **Trusted Path** requires an isolated, unspoofable physical or logical channel directly between the human user (eyes and fingers) and the **Trusted Computing Base (TCB)**.

On a general-purpose desktop or smartphone (macOS, Windows, iOS, Android), the user's eyes and fingers do **not** connect directly to an application. Every character typed and every pixel displayed crosses at least five shared, privileged layers controlled by the host OS:

```text
Human Fingers ──► Physical Keyboard / Touch Digitizer
                     │ (1) USB / SPI / I2C Bus & DMA Controllers
                     ▼
              OS Kernel HID / Touch Driver (Ring 0 / EL1)
                     │ (2) Window Server / Compositor / Input Method Editor (IME)
                     ▼
              Application Process RAM & WebView / UI Framework (Userland)
                     │ (3) GPU Command Buffer & Display Compositor (WindowServer / DWM / SurfaceFlinger)
                     ▼
              Shared Framebuffer ──► Display Pipeline (eDP / HDMI / MIPI-DSI) ──► Human Eyes
```

If an adversary controls **any** layer above or beside the application (the kernel, the HID driver, the Input Method Editor, the GPU/compositor, a DMA-capable peripheral, or a hypervisor), three physical invariants hold:

1. **Keystroke Interception:** Every keystroke or touch coordinate passes through the OS kernel and window manager before reaching the application. A keylogger at the kernel HID layer, Accessibility/Input Monitoring layer, or keyboard firmware sees every passphrase and every sentence before encryption ever runs.
2. **RAM Inspection:** To edit, search, or render a note, plaintext must temporarily materialize in CPU registers and RAM (and in WebView/Tauri/Electron apps, inside JavaScript/DOM/Skia/CoreGraphics buffers). A root or kernel process with `task_for_pid` / `vm_read`, `/dev/mem`, or `ReadProcessMemory` capabilities can dump every byte of decrypted plaintext currently resident in memory.
3. **Framebuffer Capture:** To become visible photons for human eyes, decrypted text must be rasterized into a display buffer managed by the OS compositor (`WindowServer` on macOS, `SpringBoard`/`backboardd` on iOS, Desktop Window Manager `DWM` on Windows, `SurfaceFlinger` on Android). Any entity with kernel, compositor, or GPU framebuffer read access can copy every pixel displayed on screen without the application ever receiving a notification.

### 2.2 What OS Anti-Capture APIs Actually Stop vs. What They Cannot Stop

Operating systems expose window-level privacy flags and capture-detection APIs. These are genuinely useful hygiene controls against *unprivileged* apps, accidental screen sharing, OS app-switcher thumbnails, and cooperative OS telemetry like Windows Recall. **They are NOT defenses against privileged OS spyware.** Worse, recent OS updates have actively weakened desktop window-exclusion guarantees.

| Platform & API | Primary Documentation | What It Actually Stops | Critical Limitations & What It CANNOT Stop |
| :--- | :--- | :--- | :--- |
| **macOS: `NSWindow.sharingType = .none`** (Tauri `set_content_protected(true)`) | [Apple AppKit Docs: `NSWindow.sharingType`](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.property) | Legacy CoreGraphics window-list reads (`CGWindowListCreateImage`) and older unprivileged window capture tools. | **Broken on macOS 15 Sequoia+:** Modern `ScreenCaptureKit` captures the post-composited Quartz display stream and ignores `NSWindow.SharingType.none`, so protected windows still appear in ScreenCaptureKit recordings and video calls ([Tauri Issue #14200](https://github.com/tauri-apps/tauri/issues/14200); [Electron Issue #48258](https://github.com/electron/electron/issues/48258)). Cannot stop root, kernel, WindowServer, or DMA spyware. |
| **iOS / iPadOS: `UITraitSceneCaptureState` / `@Environment(\.isSceneCaptured)`** *(replaces deprecated `UIScreen.isCaptured`)* | [Apple UIKit Docs: `UIScreen.isCaptured` (Deprecated)](https://developer.apple.com/documentation/uikit/uiscreen/iscaptured); [Apple `sceneCaptureState`](https://developer.apple.com/documentation/uikit/uitraitcollection/scenecapturestate); [SwiftUI Protecting Sensitive Content](https://developer.apple.com/documentation/swiftui/protecting-sensitive-content-when-screen-sharing) | Cooperative screen recording, AirPlay mirroring, QuickTime capture, and screen sharing; allows apps to redact/blur UI while captured and react to screenshot notifications. | Purely cooperative system trait. A kernel-level implant (Pegasus, Triangulation) reads IOSurface / framebuffer memory or hooks UIKit directly without setting `sceneCaptureState` or firing screenshot notifications. |
| **Windows: `SetWindowDisplayAffinity` (`WDA_EXCLUDEFROMCAPTURE` / `WDA_MONITOR`)** | [Microsoft Learn: `SetWindowDisplayAffinity`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity); [Signal Blog on Recall](https://signal.org/blog/signal-doesnt-recall/) | Unprivileged GDI/DXGI screen capture, standard screenshot utilities, and **Microsoft Windows Recall** snapshots (when DWM compositing is active). | Microsoft explicitly warns this is **not** a bulletproof security boundary. Bypassed by kernel drivers, DWM injection, external HDMI capture cards, privileged memory reads, or DLL injection into the owning process. Can also disrupt legitimate screen readers. |
| **Android: `WindowManager.LayoutParams.FLAG_SECURE` + `accessibilityDataSensitive`** | [Android Docs: `FLAG_SECURE`](https://developer.android.com/reference/android/view/WindowManager.LayoutParams#FLAG_SECURE); [Android Fraud Prevention & Accessibility](https://developer.android.com/security/fraud-prevention/activities); [Android Developers Blog](https://developer.android.com/blog/posts/enhancing-android-security-stop-malware-from-snooping-on-your-app-data) | Non-secure screen recording, screenshots, Recents thumbnails, non-secure external displays, and non-accessibility-tool malware snooping via `AccessibilityService`. | Bypassed by rooted devices, kernel exploits, privileged system services, or malicious apps that qualify as / hijack authorized accessibility tools or compromise `SurfaceFlinger`. |

> [!IMPORTANT]
> **The Engineering Rule:** Never market or architect `NSWindow.sharingType = .none`, `WDA_EXCLUDEFROMCAPTURE`, `FLAG_SECURE`, or `sceneCaptureState` as "spyware immunity." Ship them as low-cost **Tier 1 hygiene** against accidental screen-shares, app-switcher snapshots, unprivileged scrapers, and Windows Recall, while telling users plainly that surviving kernel spyware requires moving secrets and I/O across a hardware isolation boundary.

---

## 3. Proven Primary-Source Architectures That Survive an Infected Host OS

Across cryptography hardware, aerospace/defense systems, and investigative journalism, four primary-source architectural families have proven able to maintain secrecy or integrity even when the user's everyday laptop or phone is assumed hostile.

### 3.A Dedicated Trusted I/O Hardware (Zero General-Purpose OS)

The cleanest way to defeat OS-level spyware is to **remove the general-purpose OS, browser engine, baseband modem, and app ecosystem from the device that handles plaintext and private keys**.

1. **Hardware Wallets (WYSIWYS Trusted Displays):**
   * **Principle:** Cryptocurrency signing devices were built explicitly under the **"Assume the Host PC Is Completely Infected"** threat model. The untrusted host constructs an unsigned payload; the hardware device displays exact human-readable details on its own physically wired screen ("What You See Is What You Sign" / WYSIWYS) and requires a physical button press before signing.
   * **Ledger (`ST33` Secure Element + Direct Secure Screen):** In Ledger's architecture, the `ST33` Common Criteria EAL5+/EAL6+ Secure Element directly drives the device's display and physical buttons, rather than trusting an intermediary general-purpose MCU to render what the user approves ([Ledger Secure Screen Security Model](https://www.ledger.com/academy/topics/ledgersolutions/ledger-wallets-secure-screen-security-model)).
   * **Trezor (`TROPIC01` Auditable Secure Element):** Trezor pairs open-source firmware ([Trezor Firmware Docs](https://docs.trezor.io/trezor-firmware/)) with Tropic Square's **`TROPIC01`** transparent, open-architecture secure element (integrated in Trezor Safe 7) so physical security silicon does not require NDA-bound blind trust ([Trezor Guide: What is TROPIC01](https://trezor.io/guides/trezor-devices/trezor-safe-7/what-is-the-tropic-01-chip)).
   * **Coldcard & SeedSigner (Zero-USB Air-Gapped Signers):** Coinkite's **Coldcard** supports fully air-gapped workflows via microSD, NFC, or QR without ever connecting a USB data cable to a host computer ([Coldcard Official Docs](https://coldcard.com/docs/)). **SeedSigner** goes even further into statelessness: an off-the-shelf Raspberry Pi Zero (with Wi-Fi/Bluetooth physically absent or disabled), camera, and small screen running open-source software strictly in volatile RAM, communicating solely via QR codes and forgetting all secrets the moment power is removed ([SeedSigner Explainers](https://seedsigner.com/explainers/)).
   * *Limitation for Vahren:* Hardware wallets have tiny screens and lack keyboards, making them ideal for approving transactions or keys, but unusable for long-form writing and reading.

2. **Precursor / Betrusted / Xous (Pocket Open-Hardware Trusted I/O Computer):**
   * Designed by Andrew "bunnie" Huang and Sean "xobs" Cross specifically to solve the exact problem of trusting endpoints in an era of spyware and opaque silicon ([Introducing Precursor, bunnie's blog](https://www.bunniestudios.com/blog/2020/introducing-precursor/); [Betrusted Official Site](https://betrusted.io/)).
   * **Auditable Dual-FPGA SoC ("No Dark Matter"):** Instead of a black-box ARM mobile SoC with undocumented MMIO registers (like the Operation Triangulation hardware registers), Precursor synthesizes its entire CPU and peripheral bus from open-source RTL (`betrusted-soc` via LiteX) onto a **Xilinx Spartan-7 (`XC7S50`) FPGA** running a ~100 MHz 32-bit **VexRiscv** soft core, paired with a secondary **Lattice iCE40UP5K** Embedded Controller FPGA for power isolation and physical keyboard matrix scanning.
   * **Trusted I/O by Construction:** Physical tactile QWERTY keyboard wired directly into the trusted domain, matte monochrome LCD, zero cellular baseband modem (eliminating baseband RCE completely), self-sealing Xilinx BBRAM/eFuse bitstream encryption, and **Xous**, a pure-Rust capability/message-passing microkernel with strict hardware memory protection between isolated processes ([Xous Documentation](https://xous.dev/)).
   * *Why this matters for Vahren:* Precursor proves that a pocketable, inspectable, keyboard-equipped Trusted I/O device capable of running Rust cryptography and private text/vault workflows without a general-purpose OS is physically buildable today.

3. **OpenTitan ("Earl Grey") and Tillitis TKey (Auditable Silicon & Forgetful Keys):**
   * **OpenTitan:** Managed under lowRISC, **OpenTitan Earl Grey** is the premier open-source silicon Root of Trust chip featuring a RISC-V Ibex core, hardware cryptographic engines, TRNG, and physical side-channel (SCA) and fault-injection (FI) countermeasures ([OpenTitan Documentation](https://opentitan.org/documentation/)). It solves the "closed foundry secure element" problem for both a Home Box (`vahren-node`) and future pocket hardware.
   * **Tillitis TKey:** A radically open USB-C security token built on a **Lattice iCE40UP5K FPGA** running a soft RISC-V core with **no persistent application flash** ([Tillitis Developer Docs](https://dev.tillitis.se/intro/)). On every insertion, the host loads a tiny app binary; the TKey hashes the binary using `BLAKE2s` together with its hardware-fused Unique Device Secret (UDS) to derive a Compound Device Identifier (CDI). Any tampered firmware automatically derives completely different keys, and a physical touch sensor gates every cryptographic operation.

4. **The Pragmatic Pattern Today: Dedicated Offline iPhone/iPad in Lockdown + Airplane Mode:**
   * While not open silicon, a freshly wiped iPhone or iPad (ideally A19/A19 Pro with hardware Memory Integrity Enforcement) configured **permanently in Airplane Mode + Lockdown Mode**, with **no SIM/eSIM, no Wi-Fi credentials, no Bluetooth pairing, no Apple ID, no iMessage, no Mail, and no web browsing**, acts as a highly capable, immediately available Trusted I/O writing device.
   * *Why it works:* Zero-click remote spyware (FORCEDENTRY, BLASTPASS, Graphite, Triangulation) requires a **network delivery vector** (iMessage, WhatsApp, Safari, cellular baseband, Wi-Fi/AirDrop). Removing all radios permanently after initial setup cuts off every remote zero-click delivery path while retaining Apple's Secure Enclave hardware encryption ([Apple Secure Enclave Docs](https://support.apple.com/guide/security/the-secure-enclave-sec59b0b31ff/web)) and Lockdown Mode hardening ([Apple Lockdown Mode Docs](https://support.apple.com/en-us/105120)).
   * *Honest limit:* It remains closed-source Apple hardware/firmware (so it does not defend against an adversary who compromises Apple's factory supply chain or installs a physical implant before offline isolation).

---

### 3.B Compartmentalized and Verified OS Architectures

When users must remain on laptop or smartphone form factors rather than single-purpose appliances, four architectures sharply reduce the probability or blast radius of OS spyware.

1. **Qubes OS (Bare-Metal Hypervisor Compartmentalization + Split Vault):**
   * **Architecture:** Qubes OS runs a bare-metal **Xen** hypervisor isolating everyday tasks (untrusted web browsing, email, networking, USB controllers) into separate lightweight virtual machines ("qubes" / AppVMs) ([Qubes OS System Architecture](https://doc.qubes-os.org/en/development/developer/system/architecture.html)).
   * **Networkless `dom0` Trusted GUI:** Unlike standard Linux/macOS/Windows desktops where one shared compositor sees all apps, Qubes isolates each AppVM's GUI rendering and marshals window buffers to a completely offline management/GUI domain (`dom0`, transitioning toward dedicated GUI domains) ([Qubes GUI Domain Architecture](https://www.qubes-os.org/news/2020/03/18/gui-domain/)). `dom0` draws unspoofable colored window borders so an infected `untrusted` browser VM cannot spoof or spy on a `vault` window.
   * **Offline Vault AppVM & Split GPG:** Sensitive private keys live inside a permanently networkless `vault` AppVM (`netvm = none`). Online AppVMs never hold private keys; instead, they invoke narrow **Qrexec** RPC requests, prompting `dom0` for explicit user confirmation before the offline `vault` performs a single sign or decrypt operation ([Qubes Split GPG Documentation](https://doc.qubes-os.org/en/latest/user/security-in-qubes/split-gpg.html)). *This Split-Vault + Per-Operation Human Confirmation pattern directly inspires Vahren's Tier 1 Mac Key architecture.*

2. **seL4 (Formally Verified Separation Microkernel):**
   * Developed by NICTA / Trustworthy Systems, **seL4** is the world's first general-purpose OS microkernel (~8,700 lines of C and ~600 lines of assembly) with a machine-checked Isabelle/HOL proof of **functional correctness** linking the C implementation down to its abstract mathematical specification ([Klein et al., SOSP 2009](https://trustworthy.systems/publications/nictaabstracts/Klein_EHACDEEKNSTW_09.abstract); [Klein et al., ACM TOCS 2014](https://sel4.systems/Research/pdfs/comprehensive-formal-verification-os-microkernel.pdf)).
   * Beyond functional correctness (eliminating buffer overflows, null dereferences, and kernel crashes by proof), the Trustworthy Systems team formally proved **integrity** (unauthorized writes are impossible) and **confidentiality via non-interference** (properly configured isolated partitions cannot leak secrets across kernel boundaries).
   * *Honest limit:* seL4 proves kernel isolation; it does not magically secure a giant Linux VM running on top of seL4 if both secrets and untrusted browsers live inside that same VM, nor does it eliminate microarchitectural hardware timing side-channels without hardware support.

3. **GrapheneOS (Hardened Mobile OS + Production ARMv9 MTE):**
   * GrapheneOS hardens AOSP against memory-corruption spyware through **`hardened_malloc`** (isolated size-class slabs, randomized delayed reuse, guard regions, zero-on-free, immediate invalid/double-free detection) combined with production hardware **ARMv9 Memory Tagging Extension (MTE)** across the base OS, system services, and its hardened Vanadium browser on Pixel 8+ hardware ([GrapheneOS Features](https://grapheneos.org/features)).
   * By stamping 16-byte memory granules with 4-bit hardware tags and checking pointers on access, synchronous MTE terminates use-after-free and buffer-overflow exploit attempts immediately, while strict per-app exploit-protection toggles and sandboxed Google Play (zero special OS privileges) shrink the mobile attack surface sharply.

4. **Apple Lockdown Mode + Memory Integrity Enforcement (MIE) + Secure Exclaves:**
   * **Lockdown Mode:** Hardens iOS, iPadOS, watchOS, and macOS by disabling JIT JavaScript in Safari, blocking most Message attachments and link previews, blocking unsolicited FaceTime calls, requiring unlock for wired USB accessories, and blocking MDM/configuration profiles ([Apple Support: About Lockdown Mode](https://support.apple.com/en-us/105120); [Apple Personal Safety Guide](https://support.apple.com/guide/personal-safety/harden-your-devices-with-lockdown-mode-ipsd5baf79d0/web)).
   * **Memory Integrity Enforcement (MIE):** Introduced with Apple's **A19 and A19 Pro** silicon (iPhone 17 generation) after a five-year silicon-and-OS co-design, MIE combines **Enhanced Memory Tagging Extension (EMTE)** in **always-on synchronous mode** with Apple's type-aware secure allocators and hardware **Tag Confidentiality Enforcement (TCE)** (blocking Spectre-style tag leaks) across the XNU kernel and core userland attack surfaces ([Apple Security Research: Memory Integrity Enforcement](https://security.apple.com/blog/memory-integrity-enforcement/)). MIE directly targets the memory-corruption primitives powering mercenary zero-click chains.
   * **Secure Exclaves & SPTM:** Apple silicon uses the **Secure Page Table Monitor (SPTM)** above XNU to enforce hardware-isolated **Secure Exclaves** (`exclaveOS`) for sensitive pipelines such as camera/microphone processing and the hardware-enforced **Secure Indicator Light**, preventing even a compromised XNU kernel from secretly reading raw ambient sensor feeds or painting over recording indicators ([Apple Security Research: Secure Exclaves](https://security.apple.com/blog/secure-exclaves/)).

5. **Tails (Amnesic Live OS):**
   * **Tails** boots from read-only live USB/DVD media completely independent of the computer's installed OS disk, routes all network traffic over Tor, leaves zero trace on host storage, and actively erases RAM on shutdown or USB removal (using kernel memory poisoning and cleanup routines) to defeat cold-boot forensics ([Tails Design: Memory Erasure](https://tails.net/contribute/design/memory_erasure/)).
   * **Tails' Own Explicit Boundaries:** Tails documentation states candidly (*"Tails is safe but not magic"*) that a live OS **cannot** defeat compromised **BIOS/UEFI or peripheral firmware** (which execute below the OS) or **physical hardware keyloggers** ([Tails Warnings](https://tails.net/doc/about/warnings/index.en.html)).

---

### 3.C Hardware-Assisted Trusted UI and TEEs (and Why Cloud TEEs Do Not Solve Local Spyware)

A frequent architectural misconception is that putting code inside a Trusted Execution Environment (TEE) automatically defeats OS spyware. Primary-source specifications draw a razor-sharp line between **local Trusted UI** and **computation-only TEEs**.

1. **ARM TrustZone TUI & GlobalPlatform TEE Trusted User Interface API:**
   * Normally, a TEE (Arm TrustZone Secure World) protects keys from a compromised Rich Execution Environment (REE, e.g., Android/Linux), but if the user types a PIN into an REE screen, REE spyware steals it.
   * **GlobalPlatform's TEE Trusted User Interface API (`GPD_SPE_020`)** and **Low-Level TUI API (`GPD_SPE_055`)** specify how a Trusted Application temporarily seizes exclusive hardware control of the display framebuffer and touch/keypad interrupts inside the Secure World so the REE can neither read pixels nor intercept touches ([GlobalPlatform TUI API v1.0](https://globalplatform.org/specs-library/trusted-user-interface-api-v1/); [GlobalPlatform TUI Low-Level API v1.0.1](https://globalplatform.org/specs-library/globalplatform-technology-tee-trusted-user-interface-low-level-api-v1-0-1/)).

2. **Android Protected Confirmation (`ConfirmationPrompt`):**
   * Introduced in Android 9 (API 28), **Android Protected Confirmation** is the closest mainstream consumer deployment of a hardware Trusted UI available to third-party developers ([Android Developers: Protected Confirmation](https://developer.android.com/privacy-and-security/security-android-protected-confirmation); [AOSP Protected Confirmation Architecture](https://source.android.com/docs/security/features/protected-confirmation); [`ConfirmationPrompt` API Reference](https://developer.android.com/reference/android/security/ConfirmationPrompt)).
   * When invoked, a TrustZone TEE takes exclusive control of the display and physical volume/power buttons to display a short UTF-8 prompt string. Only after the user presses a physical hardware button does the TEE / StrongBox sign the prompt with a hardware-backed key bound via `setUserConfirmationRequired(true)`. Even a fully compromised Android Linux kernel cannot forge that confirmation or silently alter the displayed prompt text.
   * *Scope Limit:* `ConfirmationPrompt` is strictly limited to short confirmation messages (approving a payment, key release, or transaction) and depends on OEM hardware support. It does **not** let a third-party app render a full scrollable text editor or read/write multi-page documents inside TrustZone.

3. **Why Third-Party Apps on iOS and macOS Do NOT Get Apple Secure Exclaves or Trusted UI:**
   * Apple's Secure Enclave ([Apple Platform Security: Secure Enclave](https://support.apple.com/guide/security/the-secure-enclave-sec59b0b31ff/web)) and **Secure Exclaves** ([Apple Security Research: Secure Exclaves](https://security.apple.com/blog/secure-exclaves/)) are reserved strictly for Apple-signed first-party system components (biometrics, Keychain/CryptoKit key storage, Secure Indicator Light, ambient sensor pipelines).
   * Third-party iOS and macOS apps can store non-exportable keys inside the Secure Enclave and require Face ID / Touch ID (`kSecUseDataProtectionKeychain` + `.biometryCurrentSet`), which protects keys *at rest*. However, **Apple exposes zero public API for third-party apps to run a text editor, display framebuffer, or keyboard inside a Secure Exclave**. All third-party UI rendering and keystrokes remain inside the standard XNU/WindowServer/SpringBoard trust domain.

4. **Why Server TEEs (Intel TDX, AMD SEV-SNP, Apple PCC) Do NOT Solve Local Spyware:**
   * Server confidential computing architectures such as **Intel Trust Domain Extensions (TDX)** ([Intel TDX Technical Documentation](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-trust-domain-extensions.html)), **AMD SEV-SNP** ([AMD SEV-SNP Repository & Architecture](https://github.com/AMDESE/AMDSEV)), and **Apple Private Cloud Compute (PCC)** ([Apple Security Research: Private Cloud Compute](https://security.apple.com/blog/private-cloud-compute/); [Apple PCC Threat Model](https://security.apple.com/documentation/private-cloud-compute/attacks); [Apple Expanding PCC with Intel TDX + NVIDIA CC](https://security.apple.com/blog/expanding-pcc/)) encrypt VM DRAM and GPU memory with cryptographic remote attestation so **cloud hypervisors, cloud operators, and physical data-center admins cannot inspect workloads**.
   * They solve **remote cloud privacy** (such as Vahren's optional Tier-2 Confidential AI burst). They do **nothing** to protect text once it returns over TLS to an infected laptop or smartphone and is drawn on that endpoint's screen or typed on its keyboard.

---

### 3.D Optical / Animated QR Air-Gaps (Blockchain Commons `UR`)

Even if a user maintains a clean offline Trusted I/O device (Tier 2 offline iPhone or Tier 4 Vahren Pocket), syncing backups or transferring encrypted notes to a networked `vahren-node` or laptop introduces a perilous bridge: **cables and radios**.

* **Why USB, Wi-Fi, Bluetooth, and SD Cards Are Dangerous Bridges:** Plugging a USB cable into an infected host exposes huge kernel-level USB stack parsers (HID, mass storage, CDC/ECM, Lightning/USB-C PD) and allows BadUSB / DMA / baseband or driver exploits. Enabling Wi-Fi or Bluetooth exposes complex wireless firmware and kernel networking stacks to nearby attackers.
* **Blockchain Commons Uniform Resources (`UR`, `BCR-2020-005`):** To transfer arbitrarily large structured binary payloads across a strict **optical air-gap** (screen-to-camera QR codes) with zero electrical or radio contact, Blockchain Commons specified the **`UR` standard** ([BCR-2020-005 Specification on GitHub](https://github.com/BlockchainCommons/Research/blob/master/papers/bcr-2020-005-ur.md)):
  1. **CBOR Encoding:** Structured binary data (such as encrypted Vahren note deltas, `.vahren-counsel` letters, or encrypted backup chunks) is serialized canonically via CBOR.
  2. **Bytewords Encoding:** Binary bytes map into alphanumeric uppercase characters optimized for QR alphanumeric mode, eliminating binary-mode overhead and encoding ambiguities.
  3. **Luby Transform (LT) Rateless Fountain Codes:** Payloads larger than a single QR frame are split into an endless stream of animated QR frames using XOR-combined Luby Transform fountain codes. The scanning camera can start scanning mid-loop and miss arbitrary frames due to glare or hand motion; as soon as it captures slightly more than `K` frames, it deterministically reconstructs the entire payload and verifies its cryptographic digest/AEAD tag.
* **Security Property:** An optical QR bridge is strictly **unidirectional per transfer**, has **zero persistent driver state**, carries **zero electrical/RF path**, and reduces the parser attack surface on the clean device to a tiny, memory-safe Rust QR + CBOR + AEAD verifier. Any malformed or tampered frame fails `XChaCha20-Poly1305` / `BLAKE3` verification before touching vault state.

---

## 4. What Vahren Can Solve Under "Assume Spyware" (Honest 4-Tier Architecture Ladder)

Because Vahren already ships an open-source, zero-RSA Rust vault core (`vahren-core` / `vahren-vault`), a native macOS Tauri app (`Vahren.app`), a zero-dongle `vahren-node` Home Box, a `vahren-cli` verifier, and a Swift 6.2 iOS companion (`vahren-ios`) with a working `/v1/pbee/{slot_hex}` **Mac Key** presence server (`LocalPresenceServer.swift`), Vahren can deliver honest, staged defense under the "Assume Spyware" model starting immediately, without pretending software alone achieves hardware isolation.

### Codebase Reality Check (Why Tier 1 Upgrades Are Urgent)

Inspecting Vahren's current implementation reveals two specific amplification paths if the user's Mac is already compromised at root/kernel level:

1. **Bulk Decryption on Unlock (`vahren-app/crates/vahren-vault/src/store.rs` & `memory.rs`):** Currently, `list_records()` iterates over every row in a chamber and calls `decrypt_row()`, and `memory.rs` indexes all decrypted journal entries in volatile RAM for BM25 semantic recall. While zero plaintext touches disk, an attacker with live root memory access on the unlocked Mac can dump the entire archive in a single memory scan.
2. **Unprompted PBEE Share Serving (`vahren-ios/.../LocalPresenceServer.swift`):** Currently, once the iPhone Mac Key bridge is active over `_vahren-pbee._tcp`, `LocalPresenceServer` serves `GET /v1/pbee/{slot_hex}` automatically for any valid 64-hex slot identifier derived from `primary_root` (`derive_remote_pbee_slot_hex`). If root spyware on the Mac extracts `primary_root` from RAM while unlocked, it can silently loop through every `record_id` in `vault.db` and harvest every `S_token` half from the iPhone in seconds without the user noticing.

The **4-Tier Architecture Ladder** closes these gaps systematically from immediate software containment up to true hardware isolation.

---

### Tier 1 (Immediate Software): Blast-Radius Containment on an Infected Mac or Phone

**Goal:** Assume the Mac *is* infected with root spyware. Prevent silent bulk exfiltration of a 1,000-note archive, and shrink exposure down to the single note currently opened with explicit out-of-band human approval.

1. **Split Header vs. Body Envelopes + Per-Note Just-In-Time (JIT) Decryption:**
   * Refactor `vault.db` record storage so each row separates a minimal **list envelope** (opaque record ID, timestamp, optional short title/tag encrypted under a list key) from the **body ciphertext** (encrypted under a per-record key derived via `BLAKE3` KDF + PBEE two-half split `S_node ^ S_token`).
   * Opening Vahren renders the list *without* decrypting note bodies. In **High-Isolation ("Assume Spyware") Mode**, disable bulk in-RAM BM25 indexing (`memory.rs`) and local AI bulk context loading so 999 unopened notes remain encrypted ciphertext (and mathematically 0 bits on the Mac alone when PBEE-split).
2. **Per-Note Physical Approval on iPhone Mac Key (`LocalPresenceServer.swift`):**
   * Upgrade `GET /v1/pbee/{slot_hex}` in `vahren-ios` so High-Isolation PBEE slots are **never** served silently in batch.
   * When the Mac requests `S_token` for a note, `LocalPresenceServer` presents an interactive approval sheet on the iPhone showing the note's short label/timestamp (or human-verifiable slot handle) and requires an explicit **physical tap + optional Face ID** (`LocalAuthentication`) to release **one** single `S_token` half, enforced with strict rate limiting (e.g., max 1 release per physical interaction, no batch endpoint).
   * *Security Result:* Even total Ring-0 kernel compromise on the Mac **cannot silently dump 1,000 notes**. If spyware tries to iterate over 1,000 `record_id`s, the user's iPhone immediately alerts them to an unexpected unlock request and blocks all 1,000 attempts. Blast radius collapses from "entire life archive" to "the one note actively opened on screen."
3. **Zero-Bulk-Cache RAM Scrubbing (`zeroize` + Single Active `EphemeralHandle`):**
   * Hold at most **one** decrypted note buffer in volatile RAM at a time. Navigating away, switching windows, closing the note, or hitting a short inactivity timer immediately runs `zeroize` on the plaintext buffer and drops the `EphemeralHandle` (`S_token` half). Use `mlock` (where OS limits permit) to discourage swap paging, and clear clipboard automatically after short timeouts on copy.
4. **Honest OS Capture Hygiene:**
   * **macOS:** Enable `set_content_protected(true)` (`NSWindow.sharingType = .none`) for legacy capture blocking, while explicitly warning macOS 15+ users inside Settings that `ScreenCaptureKit` bypasses `.none` and cannot stop privileged screen recorders.
   * **Windows (future build):** Call `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` by default to block Windows Recall and DWM scrapers.
   * **iOS / iPadOS (`vahren-ios`):** Adopt iOS 17+ `@Environment(\.isSceneCaptured)` / `UITraitSceneCaptureState` (replacing deprecated `UIScreen.isCaptured`) plus `UIApplication.userDidTakeScreenshotNotification` to automatically redact/blur open notes and display a visible security banner during mirroring/recording, and blur on app-switcher backgrounding (`scenePhase != .active`).
   * **Android (future build):** Set `FLAG_SECURE` and `accessibilityDataSensitive = true` on all sensitive views.

---

### Tier 2 (Zero-New-Hardware Today): Dedicated Clean Offline Device + Animated QR Bridge

**Goal:** Eliminate live OS spyware on the writing/reading endpoint *today* using hardware many users already own (a spare or older iPhone, iPad, or GrapheneOS Pixel), costing \$0 in custom hardware manufacturing.

1. **The Clean Offline Appliance Setup:**
   * Factory-wipe a spare iPhone/iPad (ideally A19/A19 Pro for hardware MIE, or recent iOS device) or a GrapheneOS Pixel (with ARMv9 MTE enabled).
   * Install Vahren once (via audited build / App Store or verified APK), then **permanently remove all network and identity surfaces**:
     * Remove physical SIM and delete all eSIMs.
     * Enable **Lockdown Mode** (iOS/iPadOS) or strict GrapheneOS Exploit Protection.
     * Enable **Airplane Mode** permanently; forget all Wi-Fi SSIDs; disable Bluetooth and AirDrop.
     * Sign out of (or never sign into) Apple ID / Google Account; never open Safari, Messages, Mail, or third-party apps.
2. **Optical Animated QR Sync Bridge (`UR` Fountain Codes):**
   * Implement a pure-Rust **Blockchain Commons `UR` (`BCR-2020-005`)** encoder/decoder inside `vahren-core` (`vahren-qr`) wrapping Vahren's existing uniform encrypted sync envelopes (`UniformSyncEnvelope`) and `.vahren-backup` / `.vahren-counsel` payloads.
   * To back up a week's writing from the offline Vahren device to `vahren-node` (or an everyday Mac), the offline device displays an encrypted animated QR stream on screen; the Mac or `vahren-node` companion scans it with its camera and stores the ciphertext blindly.
   * Because the payload is already encrypted with `XChaCha20-Poly1305` (or PBEE-split) inside the clean offline device, **the infected everyday Mac scanning the QR code only ever sees opaque ciphertext, never plaintext**.
   * *Throughput Realism:* At ~200-400 bytes per QR frame at 5-8 frames per second, fountain-code QR comfortably transfers 1-3 KB/s: a 10 KB journal note syncs in 3-5 seconds, and 100 KB of weekly text drafts syncs in under a minute with zero USB cables and zero radios. (Large multi-megabyte voice memos or PDFs remain better suited to one-way encrypted SD/USB transfer or Tier 3/4 workflows.)

---

### Tier 3 (Amnesic Sessions): Verified Read-Only Live OS + `vahren-cli` / Linux Build

**Goal:** Allow users with only a single everyday laptop (x86-64 PC or Intel Mac) to conduct clean, ephemeral writing and vault-verification sessions without trusting their daily installed Windows/macOS/Linux partition.

1. **Workflow:**
   * Boot from a cryptographically verified, read-only **Tails** live USB (or a minimal reproducible read-only Linux image) offline (networking disabled during vault work).
   * Run **`vahren-cli`** (or a lightweight Linux Vahren build) against an encrypted `vault.db` stored on a dedicated hardware-encrypted or PBEE-paired external medium, keeping zero data on the internal drive.
   * On shutdown (or emergency USB pull), Tails executes RAM erasure to neutralize cold-boot recovery ([Tails Memory Erasure Design](https://tails.net/contribute/design/memory_erasure/)).
2. **Honest Boundaries:**
   * Completely defeats persistent userland and kernel spyware residing inside the user's normal Windows/Linux OS partition.
   * **Does NOT defeat** compromised UEFI/BIOS firmware, Intel ME / AMD PSP rootkits, malicious thunderbolt/PCIe DMA implants, or physical hardware keyloggers ([Tails Warnings](https://tails.net/doc/about/warnings/index.en.html)). Furthermore, Apple Silicon Macs do not support standard Tails x86-64 live USB booting, making Tier 2 (dedicated offline iOS/GrapheneOS device) far more practical for Apple Silicon users.

---

### Tier 4 (The True Hardware Endgame): Vahren Pocket

**Goal:** Eliminate the general-purpose OS, opaque mobile SoC, baseband modem, and shared compositor entirely by building a dedicated pocket writing and vault appliance following the **Precursor / Betrusted + OpenTitan + Tillitis** open-hardware lineage.

| Hardware Subsystem | Recommended Vahren Pocket Architecture | Why It Defeats OS Spyware Structurally |
| :--- | :--- | :--- |
| **Compute & Silicon RoT** | Auditable open-source RISC-V / FPGA SoC (Precursor `betrusted-soc` / LiteX lineage) or **OpenTitan Earl Grey** silicon RoT paired with minimal open RISC-V application core | Eliminates opaque commercial SoCs and undocumented hardware MMIO registers (Operation Triangulation class); hardware RTL is publicly inspectable and reproducible. |
| **Operating System** | Pure-Rust minimal microkernel (**Xous** or formally verified **seL4** separation kernel) running only the Vahren editor, crypto engine (`vahren-core`), and QR parser | Shrinks TCB from ~50+ million lines of C/C++ (macOS/iOS/Windows/Android) to ~10k-50k lines of memory-safe Rust or formally verified C; zero browser engine, zero PDF/WebP/JBIG2 parsers, zero third-party app ecosystem. |
| **Display (Trusted Output)** | Matte **E-Ink** display driven directly over low-speed SPI from the trusted domain | Zero shared desktop compositor; zero GPU framebuffer spyware; no high-frequency continuous HDMI/LVDS display refresh clock (sharply lowering RF emanations vs. LCDs); multi-week battery life; sunlight readable. |
| **Input (Trusted Input)** | Physical tactile mechanical/dome QWERTY keyboard wired directly into the trusted controller matrix | Zero USB/Bluetooth HID stack; zero OS Input Method Editor; zero touchscreen firmware blob between fingers and plaintext. |
| **Radios & Sync I/O** | **Zero cellular baseband**; zero Wi-Fi/Bluetooth (or hard physical power-cutoff switch physically disconnecting RF power rails); primary sync via integrated camera + **Blockchain Commons `UR` animated QR** (plus optional passive NFC tap for short PBEE proofs) | Zero remote zero-click attack surface; physically impossible to exploit remotely over cellular, Wi-Fi, or Bluetooth while writing. |
| **Physical & Coercion Defense** | Translucent or easily inspectable mechanical enclosure (Precursor anti-evil-maid philosophy) + battery-backed tamper-zeroizable key RAM + Vahren dual-slot **Travel Decoy** passphrase | Allows visual inspection for hardware implants, rapid memory zeroization, and plausible deniability at borders. |

---

### Comparative Survival Matrix Across All 4 Vahren Tiers

| Threat Scenario | Tier 1 (Infected Mac + Per-Note iPhone Mac Key) | Tier 2 (Dedicated Offline Lockdown iPhone + `UR` QR) | Tier 3 (Verified Read-Only Tails + `vahren-cli`) | Tier 4 (Vahren Pocket Open Hardware) |
| :--- | :--- | :--- | :--- | :--- |
| **Cloud breach / subpoena / company buyout** | **Survives** (zero server possession) | **Survives** | **Survives** | **Survives** |
| **Windows Recall / unprivileged screen scraper** | **Mitigated** (WDA / capture redaction; macOS 15 SCK caveat) | **Survives** (no desktop OS / no Recall) | **Survives** (amnesic Linux) | **Survives** (no general-purpose OS) |
| **Root spyware on Mac attempts silent 1,000-note bulk dump** | **Blocked** (iPhone Mac Key requires physical per-note approval; JIT decryption) | **Survives** (Mac only ever scans encrypted QR blobs) | **Survives** (Mac/Windows disk not booted) | **Survives** (zero connection to infected Mac) |
| **Root / kernel spyware on everyday Mac reads the 1 actively opened note** | **Vulnerable** (Trusted I/O physics on infected Mac) | **Survives** (plaintext never decrypted on Mac) | **Survives** (unless host UEFI/BIOS compromised) | **Survives** |
| **Zero-click remote mobile spyware (Pegasus / Graphite / BLASTPASS)** | **Vulnerable** if online iPhone itself is hit | **Strongly Resistant** (all radios permanently off, Lockdown Mode, zero messaging/browser) | **Survives** (offline live session) | **Survives** (no baseband, no browser, no messaging parsers) |
| **Host UEFI/BIOS or closed mobile SoC silicon backdoor** | **Vulnerable** | **Residual Trust** in closed Apple/Google factory silicon | **Vulnerable** to host BIOS/UEFI rootkit | **Strongly Resistant** (auditable open RTL / OpenTitan silicon) |
| **Over-the-shoulder camera / close-range TEMPEST / armed coercion** | **Vulnerable** (Travel Decoy mitigates coercion only) | **Vulnerable** (Travel Decoy mitigates coercion only) | **Vulnerable** | **Vulnerable** (E-Ink lowers RF leakage; Travel Decoy mitigates coercion only) |

---

## 5. Honest Residual Limits (What Even Tier 4 Cannot Defeat)

Intellectual honesty requires stating plainly where even dedicated open-hardware Trusted I/O ends. Moving out of a compromised OS solves the software and remote-exploit problem, leaving four irreducible physical-world limits:

1. **Physical Line-of-Sight & Optical Surveillance:**
   * A hidden room camera, shoulder-surfing observer, or high-speed optical sensor capturing reflections off eyeglasses or walls bypasses every cryptographic and hardware boundary. Markus Kuhn proved as early as 2002 that even diffuse light reflected off nearby walls from displays can carry reconstructible video signals ([Markus Kuhn, IEEE S&P 2002](https://www.cl.cam.ac.uk/~mgk25/ieee02-optical.pdf)). Matte, non-emissive E-Ink reduces reflected-light emissions compared to bright emissive displays, but cannot defeat a direct optical camera aimed at the screen.
2. **Close-Proximity Electromagnetic (RF / TEMPEST) and Acoustic Emanations:**
   * Electronic circuits unintentionally radiate compromising electromagnetic signals. Wim van Eck first publicly demonstrated remote display reconstruction in 1985 (*Computers & Security*, Vol. 4, Issue 4, pp. 269-286); Markus Kuhn proved that modern flat-panel LCDs and high-speed digital video links (DVI/LVDS/HDMI) remain vulnerable to RF eavesdropping ([Markus Kuhn, PET 2004](https://www.cl.cam.ac.uk/~mgk25/pet2004-fpd.pdf)); and Martin Vuagnoux and Sylvain Pasini demonstrated at USENIX Security 2009 that wired PS/2, USB, wireless, and laptop keyboards emit compromising RF emanations allowing keystroke recovery up to ~20 meters away, even through walls ([Vuagnoux & Pasini, USENIX Security 2009](https://www.usenix.org/event/sec09/tech/full_papers/vuagnoux.pdf)).
   * *Engineering Nuance:* A battery-powered, low-clock-speed E-Ink device without long external keyboard cables or gigabit HDMI/LVDS links emits orders of magnitude less RF energy than a desktop workstation, yet without formal Faraday-cage / classified TEMPEST shielding and acoustic dampening, close-proximity physical RF or microphone-based acoustic keystroke attacks remain theoretically feasible against nation-state physical surveillance teams.
3. **Physical Supply-Chain Interdiction and Invasive Hardware Implants:**
   * If a physical adversary intercepts a device in transit (or gains unsupervised physical access to a user's hotel room) and installs a miniature hardware implant wired across the keyboard matrix or screen connector, software and microkernels cannot detect it. Open, auditable hardware designs like Precursor mitigate this via transparent/inspectable enclosures, open BOMs, and self-sealing FPGA bitstreams, but they cannot eliminate invasive tampering if the user never physically controls or inspects the device.
4. **Physical Coercion ("Rubber-Hose Cryptanalysis"):**
   * No cipher, microkernel, or pocket hardware prevents an adversary with physical custody of the user from using violence, detention, or contempt orders to demand a passphrase.
   * *Practical Mitigation (and Its Honest Limit):* Vahren's existing **Travel Decoy** architecture (dual-slot headers filled with indistinguishable uniform random chaff on disk, with Travel Decoy vaults structurally barred from syncing) and instant Emergency Lockdown (`Cmd+Shift+L`, deleting Touch ID KEK wrapping) provide concrete, realistic defense for border crossings and opportunistic device seizures. Against a state adversary who already knows with certainty that a specific hidden archive exists on a seized device and is willing to apply indefinite detention or physical force, plausible deniability has hard human limits.

---

## Primary-Source Reference Index

### Spyware, Zero-Click Chains & OS Telemetry
* The Citizen Lab (2025): [A First Look at Paragon's Proliferating Spyware Operations (Graphite WhatsApp zero-click)](https://citizenlab.ca/research/a-first-look-at-paragons-proliferating-spyware-operations/)
* The Citizen Lab (2023): [BLASTPASS: NSO Group iPhone Zero-Click, Zero-Day Exploit Captured in the Wild](https://citizenlab.ca/blastpass-nso-group-iphone-zero-click-zero-day-exploit-captured-in-the-wild/)
* Google Project Zero (2021): [A Deep Dive into an NSO Zero-Click iMessage Exploit: Remote Code Execution (FORCEDENTRY)](https://projectzero.google/2021/12/a-deep-dive-into-nso-zero-click.html)
* Google Project Zero (2022): [FORCEDENTRY: Sandbox Escape](https://googleprojectzero.blogspot.com/2022/03/forcedentry-sandbox-escape.html)
* Google Project Zero (2025): [Blasting Past WebP (BLASTPASS analysis)](https://googleprojectzero.blogspot.com/2025/03/blasting-past-webp.html)
* Kaspersky GReAT / Securelist (2023): [Operation Triangulation: The Last (Hardware) Mystery (`CVE-2023-38606` MMIO)](https://securelist.com/operation-triangulation-the-last-hardware-mystery/111669/)
* Google TAG (2024): [Buying Spying: Insights into Commercial Surveillance Vendors](https://blog.google/threat-analysis-group/commercial-surveillance-vendors-google-tag-report/)
* Google Cloud Threat Intelligence (2025): [Intellexa Zero-Day Exploits Continue](https://cloud.google.com/blog/topics/threat-intelligence/intellexa-zero-day-exploits-continue)
* Amnesty International Security Lab (July 2026): [Inside Pegasus: The Evolution of the World's Most Notorious Spyware](https://securitylab.amnesty.org/latest/2026/07/inside-pegasus-the-evolution-of-the-worlds-most-notorious-spyware/)
* Amnesty International Security Lab (Dec 2026): [The Spyware Supply Chain Behind Intellexa's Zero-Day Arsenal](https://securitylab.amnesty.org/latest/2026/12/the-spyware-supply-chain-behind-intellexas-zero-day-arsenal/)
* Microsoft Windows Experience Blog (2024): [Update on Recall Security and Privacy Architecture](https://blogs.windows.com/windowsexperience/2024/09/27/update-on-recall-security-and-privacy-architecture/)
* Microsoft Learn: [Windows Recall Developer Integration](https://learn.microsoft.com/en-us/windows/apps/develop/windows-integration/recall/)
* Signal (2025): [By Default, Signal Doesn't Recall](https://signal.org/blog/signal-doesnt-recall/)

### Trusted Path, OS Capture APIs & Platform Controls
* NIST CSRC Glossary: [Trusted Path (SP 800-53 SC-11 / TCSEC lineage)](https://csrc.nist.gov/glossary/term/trusted_path)
* Apple Developer Documentation: [`NSWindow.sharingType`](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.property)
* Upstream macOS 15 Sequoia `ScreenCaptureKit` Bypass Tracking: [Tauri Issue #14200](https://github.com/tauri-apps/tauri/issues/14200) | [Electron Issue #48258](https://github.com/electron/electron/issues/48258)
* Apple Developer Documentation: [`UIScreen.isCaptured` (Deprecated)](https://developer.apple.com/documentation/uikit/uiscreen/iscaptured)
* Apple Developer Documentation: [`UITraitCollection.sceneCaptureState`](https://developer.apple.com/documentation/uikit/uitraitcollection/scenecapturestate)
* Apple Developer Documentation: [Protecting Sensitive Content When Screen Sharing (SwiftUI `isSceneCaptured`)](https://developer.apple.com/documentation/swiftui/protecting-sensitive-content-when-screen-sharing)
* Apple Platform Security: [Protecting App Access to User Data (TCC, Input Monitoring, Screen Recording)](https://support.apple.com/guide/security/protecting-app-access-to-user-data-secc01781f46/web)
* Microsoft Learn: [`SetWindowDisplayAffinity` (`WDA_EXCLUDEFROMCAPTURE`)](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity)
* Android Developers: [`WindowManager.LayoutParams.FLAG_SECURE`](https://developer.android.com/reference/android/view/WindowManager.LayoutParams#FLAG_SECURE)
* Android Developers Blog: [Stop Malware From Snooping on Your App Data (`accessibilityDataSensitive`)](https://developer.android.com/blog/posts/enhancing-android-security-stop-malware-from-snooping-on-your-app-data)
* Google Security Blog (2025): [What's New in Android Security & Privacy 2025](https://blog.google/security/whats-new-in-android-security-privacy-2025/)

### Dedicated Hardware, Hardened/Verified OSes, TEEs & Optical Air-Gaps
* Andrew "bunnie" Huang (2020): [Introducing Precursor](https://www.bunniestudios.com/blog/2020/introducing-precursor/)
* Betrusted & Xous Official Documentation: [Betrusted](https://betrusted.io/) | [Xous OS](https://xous.dev/)
* OpenTitan Official Documentation: [Earl Grey Silicon Root of Trust](https://opentitan.org/documentation/)
* Tillitis Official Developer Documentation: [Tillitis TKey Architecture](https://dev.tillitis.se/intro/)
* Trezor Official Documentation: [Trezor Firmware Docs](https://docs.trezor.io/trezor-firmware/) | [What Is the TROPIC01 Chip](https://trezor.io/guides/trezor-devices/trezor-safe-7/what-is-the-tropic-01-chip)
* Ledger Official Architecture: [Ledger Secure Screen (`ST33`) Security Model](https://www.ledger.com/academy/topics/ledgersolutions/ledger-wallets-secure-screen-security-model)
* Air-Gapped Hardware Signers: [Coldcard Official Docs](https://coldcard.com/docs/) | [SeedSigner Explainers](https://seedsigner.com/explainers/)
* Qubes OS Official Documentation: [System Architecture](https://doc.qubes-os.org/en/development/developer/system/architecture.html) | [GUI Domain](https://www.qubes-os.org/news/2020/03/18/gui-domain/) | [Split GPG](https://doc.qubes-os.org/en/latest/user/security-in-qubes/split-gpg.html)
* Trustworthy Systems (seL4): [Klein et al., SOSP 2009 Abstract](https://trustworthy.systems/publications/nictaabstracts/Klein_EHACDEEKNSTW_09.abstract) | [Klein et al., ACM TOCS 2014 Comprehensive Formal Verification (PDF)](https://sel4.systems/Research/pdfs/comprehensive-formal-verification-os-microkernel.pdf)
* GrapheneOS Official Documentation: [Features (`hardened_malloc`, ARMv9 MTE)](https://grapheneos.org/features)
* Apple Security Research: [Memory Integrity Enforcement (MIE / EMTE on A19)](https://security.apple.com/blog/memory-integrity-enforcement/)
* Apple Security Research: [Secure Exclaves (SPTM & Secure Indicator Light)](https://security.apple.com/blog/secure-exclaves/)
* Apple Platform Security & Support: [Secure Enclave](https://support.apple.com/guide/security/the-secure-enclave-sec59b0b31ff/web) | [About Lockdown Mode](https://support.apple.com/en-us/105120) | [Personal Safety Guide: Lockdown Mode](https://support.apple.com/guide/personal-safety/harden-your-devices-with-lockdown-mode-ipsd5baf79d0/web)
* Tails OS Official Documentation: [Memory Erasure Design](https://tails.net/contribute/design/memory_erasure/) | [Warnings (Hardware & Firmware Limits)](https://tails.net/doc/about/warnings/index.en.html)
* GlobalPlatform Specifications: [TEE Trusted User Interface API v1.0](https://globalplatform.org/specs-library/trusted-user-interface-api-v1/) | [TEE Trusted User Interface Low-Level API v1.0.1](https://globalplatform.org/specs-library/globalplatform-technology-tee-trusted-user-interface-low-level-api-v1-0-1/)
* Android Developers & AOSP: [Android Protected Confirmation Overview](https://developer.android.com/privacy-and-security/security-android-protected-confirmation) | [AOSP Protected Confirmation Architecture](https://source.android.com/docs/security/features/protected-confirmation) | [`ConfirmationPrompt` API Reference](https://developer.android.com/reference/android/security/ConfirmationPrompt)
* Server TEEs (Cloud Confidential Compute Threat Models): [Intel TDX Technical Article](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-trust-domain-extensions.html) | [AMD SEV-SNP GitHub & Docs](https://github.com/AMDESE/AMDSEV) | [Apple Private Cloud Compute](https://security.apple.com/blog/private-cloud-compute/) | [Apple PCC Threat Model](https://security.apple.com/documentation/private-cloud-compute/attacks) | [Expanding PCC with Intel TDX & NVIDIA CC](https://security.apple.com/blog/expanding-pcc/)
* Blockchain Commons (`BCR-2020-005`): [Uniform Resources (UR) & Luby Transform Animated QR Codes](https://github.com/BlockchainCommons/Research/blob/master/papers/bcr-2020-005-ur.md)

### Residual Physical Emanations
* Wim van Eck (1985): *Electromagnetic Radiation from Video Display Units: An Eavesdropping Risk?*, *Computers & Security*, Vol. 4, Issue 4, pp. 269-286.
* Markus G. Kuhn (IEEE S&P 2002): [Optical Time-Domain Eavesdropping Risks of CRT Displays (PDF)](https://www.cl.cam.ac.uk/~mgk25/ieee02-optical.pdf)
* Markus G. Kuhn (PET 2004): [Electromagnetic Eavesdropping Risks of Flat-Panel Displays (PDF)](https://www.cl.cam.ac.uk/~mgk25/pet2004-fpd.pdf)
* Martin Vuagnoux & Sylvain Pasini (USENIX Security 2009): [Compromising Electromagnetic Emanations of Wired and Wireless Keyboards (PDF)](https://www.usenix.org/event/sec09/tech/full_papers/vuagnoux.pdf)
