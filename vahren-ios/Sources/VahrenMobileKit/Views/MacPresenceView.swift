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
                        VStack(alignment: .leading, spacing: 10) {
                            HStack(spacing: 12) {
                                Image(systemName: store.isMacBridgeRunning ? "iphone.radiowaves.left.and.right" : "iphone")
                                    .font(.title2)
                                    .foregroundStyle(store.isMacBridgeRunning ? SanctuaryTheme.familySage : SanctuaryTheme.vaultGold)
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(store.isMacBridgeRunning ? "Ready for Your Mac" : "Use iPhone as Mac Key")
                                        .font(.headline)
                                    Text(
                                        store.isMacBridgeRunning
                                            ? "Listening on local Wi-Fi. Each protected note on Mac waits for your tap here."
                                            : "Keep one half of your private Mac notes on this iPhone, with no USB stick."
                                    )
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                                }
                            }

                            if store.isMacBridgeRunning {
                                Button(role: .destructive) {
                                    store.stopMacPresenceBridge()
                                } label: {
                                    HStack(spacing: 8) {
                                        Image(systemName: "stop.circle.fill")
                                        Text("Stop Mac Presence Key")
                                    }
                                    .font(.headline)
                                    .foregroundStyle(.white)
                                    .frame(maxWidth: .infinity)
                                }
                                .buttonStyle(.borderedProminent)
                                .controlSize(.large)
                                .tint(.red)
                            } else {
                                Button {
                                    Task { await store.startMacPresenceBridge() }
                                } label: {
                                    HStack(spacing: 8) {
                                        Image(systemName: "key.radiowaves.forward.fill")
                                        Text("Activate Mac Presence Key")
                                    }
                                    .font(.headline)
                                    .frame(maxWidth: .infinity)
                                }
                                .buttonStyle(.borderedProminent)
                                .controlSize(.large)
                                .tint(SanctuaryTheme.vaultGold)
                            }

                            Toggle(isOn: $store.requirePerNoteApproval) {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text("Tap to Approve Every Note")
                                        .font(.subheadline.weight(.medium))
                                    Text("Every protected note opened on Mac requires 1 tap on your iPhone first.")
                                        .font(.caption2)
                                        .foregroundStyle(.secondary)
                                }
                            }
                            .tint(SanctuaryTheme.vaultGold)
                            .padding(.top, 4)
                        }
                        .padding(.vertical, 6)
                    } header: {
                        Text("iPhone as Your Second Half")
                    } footer: {
                        Text("Locking your iPhone or stopping this bridge cuts off second-half access immediately so split entries on your Mac hold mathematically 0 bits alone.")
                    }

                    if let bridgeURL = store.macBridgeURL, store.isMacBridgeRunning {
                        Section("Pair With Your Mac") {
                            LabeledContent("Local Address") {
                                Text(bridgeURL)
                                    .font(.system(.caption, design: .monospaced))
                                    .textSelection(.enabled)
                            }
                            LabeledContent("Held Second-Half Slots", value: "\(store.presenceSlotCount)")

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

                            VStack(alignment: .leading, spacing: 6) {
                                Text("How to connect from Mac:")
                                    .font(.caption.weight(.semibold))
                                Text("1. Open Vahren on your Mac on the same Wi-Fi.")
                                Text("2. Open Settings -> Protection -> Paired Phone.")
                                Text("3. Click Find Nearby iPhone (or paste the address above).")
                            }
                            .font(.caption)
                            .foregroundStyle(.secondary)
                            .padding(.vertical, 4)
                        }
                    }

                    Section("Connection Diagnostics (Zero-Plaintext)") {
                        Button("Scan Mac QR to Re-Link", systemImage: "qrcode.viewfinder") {
                            showMacScanner = true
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
            }
            .onChange(of: store.presenceSlotCount) { _, _ in
                diagnosticEvents = store.diagnosticEventsSnapshot()
            }
            .onChange(of: store.isMacBridgeRunning) { _, _ in
                diagnosticEvents = store.diagnosticEventsSnapshot()
            }
            .sheet(isPresented: $showMacScanner) {
                UniversalQRScannerSheet(store: store) {
                    showMacScanner = false
                    diagnosticEvents = store.diagnosticEventsSnapshot()
                }
            }
        }
    }

    private func copyToClipboard(_ text: String) {
        #if canImport(UIKit)
        UIPasteboard.general.string = text
        #endif
    }
}
