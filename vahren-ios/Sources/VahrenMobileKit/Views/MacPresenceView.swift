import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

/// Zero-dongle Mac Presence Bridge & optional Home Box (`vahren-node`) status view.
public struct MacPresenceView: View {
    @Bindable private var store: SanctuaryStore
    @State private var copiedAddress = false
    @State private var copiedDiagnostics = false
    @State private var showMacScanner = false
    @State private var diagnosticEvents: [ConnectionDiagnosticEvent] = []

    public init(store: SanctuaryStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            List {
                if store.activeMode == .decoy {
                    Section("Companion Sync") {
                        Label(
                            "Offline notebook mode is active on this device.",
                            systemImage: "wifi.slash"
                        )
                        .foregroundStyle(.secondary)
                    }
                } else {
                    Section {
                        TimelineView(.periodic(from: .now, by: 2)) { ctx in
                            let activeMac = store.isMacBridgeRunning
                                && (store.lastMacHeartbeatAt.map { ctx.date.timeIntervalSince($0) <= 12 } ?? false)
                            let lastSeenText: String = {
                                guard let last = store.lastMacHeartbeatAt else {
                                    return "Waiting for your Mac on this Wi-Fi"
                                }
                                let secs = max(0, Int(ctx.date.timeIntervalSince(last)))
                                if secs <= 3 { return "Mac checked in just now" }
                                if secs < 60 { return "Last Mac check \(secs)s ago" }
                                return "Last Mac check \(secs / 60)m ago"
                            }()

                            VStack(alignment: .leading, spacing: 14) {
                                HStack(spacing: 12) {
                                    ZStack {
                                        Circle()
                                            .fill((activeMac ? SanctuaryTheme.familySage : (store.isMacBridgeRunning ? SanctuaryTheme.vaultGold : Color.secondary)).opacity(0.16))
                                            .frame(width: 44, height: 44)
                                        Image(systemName: activeMac ? "checkmark.shield.fill" : (store.isMacBridgeRunning ? "iphone.radiowaves.left.and.right" : "iphone"))
                                            .font(.title3.weight(.semibold))
                                            .foregroundStyle(activeMac ? SanctuaryTheme.familySage : (store.isMacBridgeRunning ? SanctuaryTheme.vaultGold : .secondary))
                                    }
                                    VStack(alignment: .leading, spacing: 3) {
                                        HStack(spacing: 8) {
                                            Text(
                                                activeMac
                                                    ? "Connected to Your Mac"
                                                    : (store.isMacBridgeRunning ? "Ready for Your Mac" : "Mac Key Paused")
                                            )
                                            .font(.headline)
                                            Spacer(minLength: 4)
                                            if activeMac {
                                                Text("Live")
                                                    .font(.caption2.weight(.bold))
                                                    .foregroundStyle(SanctuaryTheme.familySage)
                                                    .padding(.horizontal, 8)
                                                    .padding(.vertical, 3)
                                                    .background(SanctuaryTheme.familySage.opacity(0.16), in: Capsule())
                                            }
                                        }
                                        Text(
                                            store.isMacBridgeRunning
                                                ? "\(lastSeenText) · \(store.presenceSlotCount) protected item\(store.presenceSlotCount == 1 ? "" : "s") held"
                                                : "Turn on Mac Key to hold the second half of protected Mac notes and chats."
                                        )
                                        .font(.caption)
                                        .foregroundStyle(.secondary)
                                        .fixedSize(horizontal: false, vertical: true)
                                    }
                                }

                                if !store.isMacBridgeRunning {
                                    Button {
                                        Task { await store.startMacPresenceBridge() }
                                    } label: {
                                        HStack(spacing: 8) {
                                            Image(systemName: "key.radiowaves.forward.fill")
                                            Text("Activate Mac Key")
                                        }
                                        .font(.headline)
                                        .frame(maxWidth: .infinity)
                                        .padding(.vertical, 4)
                                    }
                                    .buttonStyle(.borderedProminent)
                                    .controlSize(.large)
                                    .tint(SanctuaryTheme.vaultGold)
                                }

                                Toggle(isOn: $store.keepScreenAwakeOnDesk) {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text("Keep Screen Awake on Desk")
                                            .font(.subheadline.weight(.medium))
                                        Text("Prevents auto-lock while this tab is open so your Mac stays linked without dropping.")
                                            .font(.caption2)
                                            .foregroundStyle(.secondary)
                                            .fixedSize(horizontal: false, vertical: true)
                                    }
                                }
                                .tint(SanctuaryTheme.familySage)

                                Toggle(isOn: $store.requirePerNoteApproval) {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text("Tap to Approve Every Item")
                                            .font(.subheadline.weight(.medium))
                                        Text("Every protected note or chat opened on Mac requires 1 tap on your iPhone first.")
                                            .font(.caption2)
                                            .foregroundStyle(.secondary)
                                            .fixedSize(horizontal: false, vertical: true)
                                    }
                                }
                                .tint(SanctuaryTheme.vaultGold)

                                if store.isMacBridgeRunning {
                                    Button(role: .destructive) {
                                        store.stopMacPresenceBridge()
                                    } label: {
                                        HStack(spacing: 6) {
                                            Image(systemName: "pause.circle")
                                            Text("Pause Mac Key")
                                        }
                                        .font(.footnote.weight(.semibold))
                                        .frame(maxWidth: .infinity)
                                    }
                                    .buttonStyle(.bordered)
                                    .controlSize(.regular)
                                    .tint(.secondary)
                                    .padding(.top, 2)
                                }
                            }
                            .padding(.vertical, 6)
                        }
                    } header: {
                        Text("Live Mac Connection")
                    } footer: {
                        Text("Locking your iPhone or pausing Mac Key cuts off second-half access immediately so split entries on your Mac hold mathematically 0 bits alone.")
                    }

                    if let bridgeURL = store.macBridgeURL, store.isMacBridgeRunning {
                        Section(store.isMaxSecurityLinked || store.isMacActivelyConnected ? "Linked Mac Details" : "Pair With Your Mac") {
                            if let svc = store.companionServiceName {
                                LabeledContent("Bonjour Name", value: svc)
                                    .font(.caption)
                            }
                            LabeledContent("Local Address") {
                                Text(bridgeURL)
                                    .font(.system(.caption, design: .monospaced))
                                    .textSelection(.enabled)
                            }
                            LabeledContent("Held 2-of-2 Items", value: "\(store.presenceSlotCount)")
                            if let pqSummary = store.negotiatedPQTransportSummary {
                                LabeledContent("Key Exchange") {
                                    Text(pqSummary)
                                        .font(.caption2.monospaced())
                                        .foregroundStyle(SanctuaryTheme.familySage)
                                        .multilineTextAlignment(.trailing)
                                }
                            }

                            Button("Scan Mac QR to Link or Re-Link", systemImage: "qrcode.viewfinder") {
                                showMacScanner = true
                            }

                            Button(
                                copiedAddress ? "Copied Local Address" : "Copy Address for Mac Vahren.app",
                                systemImage: copiedAddress ? "checkmark" : "doc.on.doc"
                            ) {
                                copyToClipboard(bridgeURL)
                                copiedAddress = true
                                Task {
                                    try? await Task.sleep(for: .seconds(2))
                                    copiedAddress = false
                                }
                            }

                            if !store.isMaxSecurityLinked && !store.isMacActivelyConnected {
                                VStack(alignment: .leading, spacing: 6) {
                                    Text("How to connect from Mac:")
                                        .font(.caption.weight(.semibold))
                                    Text("1. Open Vahren on your Mac on the same Wi-Fi.")
                                    Text("2. Open Settings -> Protection -> Paired Phone.")
                                    Text("3. Click Link iPhone with 1-Scan QR (Max Security).")
                                }
                                .font(.caption)
                                .foregroundStyle(.secondary)
                                .padding(.vertical, 4)
                            }
                        }
                    }

                    Section("Connection Diagnostics (Zero-Plaintext)") {
                        if !store.isMacBridgeRunning {
                            Button("Scan Mac QR to Link or Re-Link", systemImage: "qrcode.viewfinder") {
                                showMacScanner = true
                            }
                        }

                        HStack(spacing: 12) {
                            Button(
                                copiedDiagnostics ? "Copied Diagnostics" : "Copy Safe Diagnostics",
                                systemImage: copiedDiagnostics ? "checkmark" : "doc.on.doc"
                            ) {
                                copyToClipboard(store.copyableDiagnosticsReport())
                                copiedDiagnostics = true
                                Task {
                                    try? await Task.sleep(for: .seconds(2))
                                    copiedDiagnostics = false
                                }
                            }
                            Spacer()
                            Button("Refresh") {
                                diagnosticEvents = store.diagnosticEventsSnapshot()
                            }
                            .font(.caption.weight(.semibold))
                            Button("Clear", role: .destructive) {
                                store.clearDiagnostics()
                                diagnosticEvents = []
                            }
                            .font(.caption)
                        }

                        if diagnosticEvents.isEmpty {
                            Text("No connection events yet. Only timestamps, HTTP codes, and 8-char slot prefixes appear here. Zero notes or keys.")
                                .font(.caption)
                                .foregroundStyle(.secondary)
                        } else {
                            ForEach(diagnosticEvents.suffix(15).reversed()) { ev in
                                VStack(alignment: .leading, spacing: 2) {
                                    HStack(spacing: 6) {
                                        Text(ev.category.uppercased())
                                            .font(.caption2.weight(.bold))
                                            .foregroundStyle(ev.level == .error ? .red : (ev.level == .warn ? .orange : SanctuaryTheme.familySage))
                                        Text(String(ev.timestampUTC.dropFirst(11).prefix(12)))
                                            .font(.caption2.monospaced())
                                            .foregroundStyle(.secondary)
                                    }
                                    Text(ev.message)
                                        .font(.caption2.monospaced())
                                        .foregroundStyle(.primary)
                                        .textSelection(.enabled)
                                }
                                .padding(.vertical, 2)
                            }
                        }
                    }

                    Section("Optional Home Box (vahren-node)") {
                        TextField("http://192.168.1.50:18770", text: $store.relayURL)
                            .autocorrectionDisabled()
                            #if os(iOS)
                            .textInputAutocapitalization(.never)
                            .keyboardType(.URL)
                            #endif
                        Button(store.isProbingRelay ? "Checking Home Box..." : "Test Home Box Connection") {
                            Task { await store.probeConfiguredRelay() }
                        }
                        .disabled(store.isProbingRelay || store.isSyncingRelay || store.relayURL.trimmingCharacters(in: .whitespaces).isEmpty)

                        Button(store.isSyncingRelay ? "Syncing Encrypted Frames..." : "Sync Encrypted Notes Now") {
                            Task { await store.syncWithHomeBox() }
                        }
                        .disabled(store.isSyncingRelay || store.isProbingRelay || store.relayURL.trimmingCharacters(in: .whitespaces).isEmpty)

                        if let status = store.statusMessage {
                            Text(status)
                                .font(.footnote)
                                .foregroundStyle(SanctuaryTheme.familySage)
                        }

                        if let health = store.relayHealth {
                            LabeledContent("Connected Node", value: "\(health.service) v\(health.version)")
                            LabeledContent("Encrypted Frames", value: "\(health.framesCount)")
                            LabeledContent("Presence Slots", value: "\(health.pbeeSlotsCount)")
                        }
                        if let err = store.errorMessage {
                            Text(err)
                                .font(.footnote)
                                .foregroundStyle(.red)
                        }
                    }
                }
            }
            .navigationTitle("Mac Key")
            .onAppear {
                diagnosticEvents = store.diagnosticEventsSnapshot()
                syncIdleTimer()
            }
            .onDisappear {
                setIdleTimerDisabled(false)
            }
            .onChange(of: store.presenceSlotCount) { _, _ in
                diagnosticEvents = store.diagnosticEventsSnapshot()
            }
            .onChange(of: store.lastMacHeartbeatAt) { _, _ in
                diagnosticEvents = store.diagnosticEventsSnapshot()
            }
            .onChange(of: store.isMacBridgeRunning) { _, _ in
                diagnosticEvents = store.diagnosticEventsSnapshot()
                syncIdleTimer()
            }
            .onChange(of: store.keepScreenAwakeOnDesk) { _, _ in
                syncIdleTimer()
            }
            .sheet(isPresented: $showMacScanner) {
                UniversalQRScannerSheet(store: store) {
                    showMacScanner = false
                    diagnosticEvents = store.diagnosticEventsSnapshot()
                }
            }
        }
    }

    private func syncIdleTimer() {
        setIdleTimerDisabled(store.isMacBridgeRunning && store.keepScreenAwakeOnDesk)
    }

    private func setIdleTimerDisabled(_ disabled: Bool) {
        #if canImport(UIKit)
        UIApplication.shared.isIdleTimerDisabled = disabled
        #endif
    }

    private func copyToClipboard(_ text: String) {
        #if canImport(UIKit)
        UIPasteboard.general.string = text
        #endif
    }
}
