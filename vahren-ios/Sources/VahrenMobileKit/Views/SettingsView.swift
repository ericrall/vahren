import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

/// Streamlined 4-section Essentials Settings screen. High-security modes, camera QR,
/// Home Box, 2-of-2 Split Keys, Travel Decoy, and Lockdown live cleanly inside AdvancedSettingsView.
public struct SettingsView: View {
    @Bindable private var store: SanctuaryStore
    @State private var showChangePassword = false
    @State private var showAddBackupPassphrase = false
    @State private var showDisableICloudConfirm = false
    @State private var copiedDiagnostics = false
    @State private var curPw = ""
    @State private var newPw = ""
    @State private var confirmPw = ""
    @State private var changePwError: String?

    private let authenticator = BiometricAuthenticator()

    public init(store: SanctuaryStore) {
        self.store = store
    }

    private var activeAISummary: String {
        if store.selectedChatTier == .homeBoxLan, let hb = store.homeBoxAIStatus, hb.available {
            return "Home Box GPU (\(hb.activeModel ?? "LAN"))"
        }
        return store.appleFoundationAvailability.isAvailable
            ? "Apple On-Device AI (0-Byte Offline)"
            : "Requires iOS 26+ or Home Box"
    }

    private func formattedSyncTimestamp(_ raw: String) -> String {
        let iso = ISO8601DateFormatter()
        iso.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        let isoPlain = ISO8601DateFormatter()
        guard let date = iso.date(from: raw) ?? isoPlain.date(from: raw) else {
            return String(raw.prefix(19)).replacingOccurrences(of: "T", with: " ")
        }
        let elapsed = Date().timeIntervalSince(date)
        if elapsed < 45 { return "Just now" }
        let rel = RelativeDateTimeFormatter()
        rel.unitsStyle = .abbreviated
        return rel.localizedString(for: date, relativeTo: Date())
    }

    public var body: some View {
        NavigationStack {
            List {
                if let status = store.statusMessage {
                    Section {
                        Label(status, systemImage: "checkmark.circle.fill")
                            .foregroundStyle(SanctuaryTheme.familySage)
                            .font(.subheadline)
                    }
                }

                if let error = store.errorMessage {
                    Section {
                        Label(error, systemImage: "exclamationmark.triangle.fill")
                            .foregroundStyle(.red)
                            .font(.subheadline)
                    }
                }

                if store.activeMode == .real {
                    Section("Backup & Sync") {
                        if store.coldSanctuaryMode {
                            Label("Paused in Offline Phone mode.", systemImage: "airplane.circle.fill")
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                        } else if store.icloudSyncEnabled {
                            LabeledContent("iCloud Drive E2EE", value: "On")
                            if let synced = store.icloudLastSyncUTC {
                                LabeledContent(
                                    "Last Synced",
                                    value: formattedSyncTimestamp(synced)
                                )
                                .font(.caption)
                            }
                            Button {
                                Task { await store.syncICloudDriveNow(silent: false) }
                            } label: {
                                HStack {
                                    if store.isSyncingICloud {
                                        ProgressView()
                                    } else {
                                        Image(systemName: "arrow.triangle.2.circlepath.icloud.fill")
                                    }
                                    Text(store.isSyncingICloud ? "Syncing..." : "Sync with Mac Now")
                                }
                            }
                            .disabled(store.isSyncingICloud)

                            Button("Turn Off iCloud Backup", role: .destructive) {
                                showDisableICloudConfirm = true
                            }
                        } else {
                            Button {
                                Task { _ = await store.enableICloudDriveSyncWithKeychain() }
                            } label: {
                                HStack {
                                    if store.isSyncingICloud {
                                        ProgressView()
                                    } else {
                                        Image(systemName: "icloud.and.arrow.up.fill")
                                    }
                                    Text(store.isSyncingICloud ? "Setting Up Backup..." : "Turn On iCloud Backup & Sync")
                                }
                            }
                            .disabled(store.isSyncingICloud)
                        }
                    }

                    Section("Unlock & Security") {
                        if store.isFaceIdEnabled {
                            LabeledContent(authenticator.biometryLabel(), value: "On")
                            if store.hasPassphrase {
                                Button("Turn Off \(authenticator.biometryLabel())", role: .destructive) {
                                    store.disableBiometrics()
                                }
                            }
                        } else {
                            Button(
                                "Turn On \(authenticator.biometryLabel())",
                                systemImage: authenticator.biometryLabel() == "Touch ID" ? "touchid" : "faceid"
                            ) {
                                Task { await store.enableBiometrics() }
                            }
                        }

                        if store.hasPassphrase {
                            Button("Change Passphrase", systemImage: "key.fill") {
                                curPw = ""
                                newPw = ""
                                confirmPw = ""
                                changePwError = nil
                                showChangePassword = true
                            }
                        } else {
                            Button("Add Backup Passphrase", systemImage: "key.shield.fill") {
                                showAddBackupPassphrase = true
                            }
                        }
                    }

                    Section("Private AI") {
                        LabeledContent("Engine", value: activeAISummary)
                    }

                    Section {
                        NavigationLink {
                            AdvancedSettingsView(store: store)
                        } label: {
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Advanced & High-Security")
                                    .font(.body)
                                Text("Paired Phone, Offline Phone, Home Box, Split Key, Travel Decoy")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                            .padding(.vertical, 2)
                        }
                    }
                } else {
                    Section("Export") {
                        ShareLink(
                            item: store.markdownExportText(),
                            subject: Text("Vahren Export")
                        ) {
                            Label("Export Notes as Markdown", systemImage: "square.and.arrow.up")
                        }
                    }
                }

                Section("Privacy & About") {
                    Button {
                        #if canImport(UIKit)
                        UIPasteboard.general.string = store.copyableDiagnosticsReport()
                        #endif
                        copiedDiagnostics = true
                        Task {
                            try? await Task.sleep(for: .seconds(2))
                            copiedDiagnostics = false
                        }
                    } label: {
                        Label(
                            copiedDiagnostics ? "Copied Safe Diagnostics" : "Copy Safe Connection Diagnostics",
                            systemImage: copiedDiagnostics ? "checkmark.circle.fill" : "stethoscope"
                        )
                    }
                    if let guideURL = URL(string: "https://vahren.rall.digital/guide/") {
                        Link(destination: guideURL) {
                            Label("How Your Privacy Works (60s)", systemImage: "book.pages")
                        }
                    }
                    if let privacyURL = URL(string: "https://vahren.rall.digital/privacy/") {
                        Link(destination: privacyURL) {
                            Label("Privacy Policy", systemImage: "doc.text")
                        }
                    }
                    if let repoURL = URL(string: "https://github.com/ericrall/vahren") {
                        Link(destination: repoURL) {
                            Label("Open-Source Code (Apache-2.0)", systemImage: "chevron.left.forwardslash.chevron.right")
                        }
                    }
                }

                Section {
                    Button("Lock Vahren Now", systemImage: "lock.fill", role: .destructive) {
                        Task { await store.lock() }
                    }
                }
            }
            .scrollContentBackground(.hidden)
            .background(SanctuaryTheme.paperBackground)
            .navigationTitle("Settings")
            .confirmationDialog(
                "Turn Off iCloud Backup & Sync?",
                isPresented: $showDisableICloudConfirm,
                titleVisibility: .visible
            ) {
                Button("Turn Off Sync on This iPhone", role: .destructive) {
                    Task { await store.disableICloudDriveSync() }
                }
                Button("Cancel", role: .cancel) {}
            } message: {
                Text("This iPhone will stop syncing with your Mac via iCloud Drive. Existing encrypted files already in iCloud Drive are left untouched.")
            }
            .sheet(isPresented: $showAddBackupPassphrase) {
                NavigationStack {
                    ScrollView {
                        PassphraseSetupView(
                            store: store,
                            mode: .addBackupPassphrase(reason: nil),
                            onComplete: { showAddBackupPassphrase = false }
                        )
                        .padding()
                    }
                    .navigationTitle("Backup Passphrase")
                    #if os(iOS)
                    .navigationBarTitleDisplayMode(.inline)
                    #endif
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Cancel") { showAddBackupPassphrase = false }
                        }
                    }
                }
            }
            .sheet(isPresented: $showChangePassword) {
                NavigationStack {
                    Form {
                        if let changePwError {
                            Section {
                                Label(changePwError, systemImage: "exclamationmark.triangle.fill")
                                    .foregroundStyle(.red)
                                    .font(.footnote)
                            }
                        }
                        Section("Update Vault Passphrase") {
                            SecureField("Current passphrase", text: $curPw)
                                #if os(iOS)
                                .textContentType(nil)
                                #endif
                            SecureField("New passphrase (8+ characters)", text: $newPw)
                                #if os(iOS)
                                .textContentType(nil)
                                #endif
                            SecureField("Repeat new passphrase", text: $confirmPw)
                                #if os(iOS)
                                .textContentType(nil)
                                #endif
                        }
                    }
                    .navigationTitle("Change Passphrase")
                    #if os(iOS)
                    .navigationBarTitleDisplayMode(.inline)
                    #endif
                    .toolbar {
                        ToolbarItem(placement: .cancellationAction) {
                            Button("Cancel") { showChangePassword = false }
                        }
                        ToolbarItem(placement: .confirmationAction) {
                            Button("Save") {
                                changePwError = nil
                                guard newPw == confirmPw else {
                                    changePwError = "The two new passphrases did not match."
                                    return
                                }
                                let current = curPw
                                let updated = newPw
                                Task {
                                    let ok = await store.changePassphrase(current: current, updated: updated)
                                    if ok {
                                        showChangePassword = false
                                    } else {
                                        changePwError = store.errorMessage ?? "Could not update passphrase. Check your current passphrase."
                                    }
                                }
                            }
                            .disabled(curPw.isEmpty || newPw.count < 8 || confirmPw.isEmpty)
                        }
                    }
                }
            }
        }
    }
}
