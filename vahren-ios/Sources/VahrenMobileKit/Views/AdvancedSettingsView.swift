import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

/// Dedicated drill-down screen housing power and high-security options so the primary
/// Settings screen stays focused on Backup, Lock, and Private AI essentials.
public struct AdvancedSettingsView: View {
    @Bindable private var store: SanctuaryStore
    @State private var showDecoySetup = false
    @State private var showLockdownConfirm = false
    @State private var showMoveWholeVault = false
    @State private var showUniversalScanner = false
    @State private var showReceiveTransfer = false
    @State private var showExportBackup = false
    @State private var showHomeBoxRecovery = false
    @State private var showAddBackupPassphrase = false
    @State private var backupPassphraseReason: String?
    @State private var showSplitCodeSheet = false
    @State private var generatedSplitCode = ""
    @State private var copiedSplitCode = false
    @State private var decoyRealPw = ""
    @State private var decoyNewPw = ""
    @State private var decoyError: String?

    public init(store: SanctuaryStore) {
        self.store = store
    }

    public var body: some View {
        List {
            Section {
                Picker("Protection", selection: $store.protectionLevel) {
                    ForEach(ProtectionLevel.allCases) { level in
                        Text(level.title).tag(level)
                    }
                }
                .pickerStyle(.segmented)

                Text(store.protectionLevel.summary)
                    .font(.footnote)
                    .foregroundStyle(.secondary)

                if store.protectionLevel == .offlinePhone {
                    LabeledContent("Airplane Mode") {
                        Text(store.radioMonitor.isNetworkActive ? "Off (\(store.radioMonitor.summaryLabel) on)" : "On (All radios off)")
                            .foregroundStyle(store.radioMonitor.isNetworkActive ? .red : SanctuaryTheme.familySage)
                            .font(.footnote.weight(.medium))
                    }
                }
            } header: {
                Text("High-Security Protection")
            }

            Section("Devices & Camera QR") {
                Button("Scan from Another Device", systemImage: "qrcode.viewfinder") {
                    showUniversalScanner = true
                }

                Button("Move Whole Vault", systemImage: "qrcode") {
                    showMoveWholeVault = true
                }
            }

            Section {
                TextField("http://192.168.1.50:18770", text: $store.relayURL)
                    .font(.system(.subheadline, design: .monospaced))
                    .autocorrectionDisabled()
                    #if os(iOS)
                    .textInputAutocapitalization(.never)
                    .keyboardType(.URL)
                    #endif

                if !store.relayURL.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                    Button(store.isProbingHomeBoxAI ? "Checking Home Box..." : "Test Home Box LAN GPU", systemImage: "desktopcomputer") {
                        Task { await store.probeHomeBoxAI() }
                    }
                    .disabled(store.isProbingHomeBoxAI || store.coldSanctuaryMode)
                }

                if let hb = store.homeBoxAIStatus {
                    LabeledContent("Home Box GPU") {
                        Text(hb.available ? (hb.activeModel ?? "Connected") : "Offline")
                            .font(.footnote.weight(.medium))
                            .foregroundStyle(hb.available ? SanctuaryTheme.familySage : .secondary)
                    }
                }
            } header: {
                Text("Home Box LAN GPU & Sync")
            } footer: {
                Text("Optional self-hosted vahren-node over Wi-Fi or Tailscale for larger local models.")
            }

            if !store.coldSanctuaryMode {
                Section("Zero-Apple 2-of-2 Split Backup") {
                    if store.cloudBackupKeyMode == .split2Of2ZeroApple {
                        Button("Generate New 2-of-2 Split Code", systemImage: "key.2.on.ring.fill") {
                            Task {
                                if let code = await store.enableICloudDriveSyncWithSplitKey() {
                                    generatedSplitCode = code
                                    copiedSplitCode = false
                                    showSplitCodeSheet = true
                                }
                            }
                        }
                        .disabled(store.isSyncingICloud)

                        Button("Switch Back to iCloud Keychain E2EE", systemImage: "key.icloud.fill") {
                            Task { _ = await store.enableICloudDriveSyncWithKeychain() }
                        }
                        .disabled(store.isSyncingICloud)
                    } else {
                        Button("Use Zero-Apple 2-of-2 Split Key", systemImage: "key.2.on.ring.fill") {
                            Task {
                                if let code = await store.enableICloudDriveSyncWithSplitKey() {
                                    generatedSplitCode = code
                                    copiedSplitCode = false
                                    showSplitCodeSheet = true
                                }
                            }
                        }
                        .disabled(store.isSyncingICloud)
                    }
                }
            }

            Section("Backup Files & Recovery") {
                Button("Export Backup File (.vahren-backup)", systemImage: "lock.doc.fill") {
                    showExportBackup = true
                }
                Button("Restore from File or 24 Words", systemImage: "arrow.down.doc.fill") {
                    showReceiveTransfer = true
                }
                Button("Create 24-Word Home Box Key", systemImage: "key.2.on.ring.fill") {
                    showHomeBoxRecovery = true
                }
                ShareLink(
                    item: store.markdownExportText(),
                    subject: Text("Vahren Markdown Export")
                ) {
                    Label("Export Plain Markdown", systemImage: "square.and.arrow.up")
                }
            }

            Section("Travel & Emergency") {
                Button("Travel Decoy Passphrase", systemImage: "suitcase.fill") {
                    if store.hasPassphrase {
                        decoyRealPw = ""
                        decoyNewPw = ""
                        decoyError = nil
                        showDecoySetup = true
                    } else {
                        backupPassphraseReason = "Add a Backup Passphrase first so your real vault stays separate from your Travel Decoy."
                        showAddBackupPassphrase = true
                    }
                }

                Button("Emergency Lockdown Now", systemImage: "exclamationmark.shield.fill", role: .destructive) {
                    if store.hasPassphrase {
                        showLockdownConfirm = true
                    } else {
                        backupPassphraseReason = "Add a Backup Passphrase before running Emergency Lockdown so wiping biometrics cannot lock you out."
                        showAddBackupPassphrase = true
                    }
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(SanctuaryTheme.paperBackground)
        .navigationTitle("Advanced & High-Security")
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
        .confirmationDialog(
            "Run Emergency Lockdown?",
            isPresented: $showLockdownConfirm,
            titleVisibility: .visible
        ) {
            Button("Wipe Biometric Key & Lock", role: .destructive) {
                Task { await store.emergencyLockdown() }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Immediately stops Mac Key, deletes the hardware-gated biometric key from Keychain, and locks Vahren so only your passphrase can open it.")
        }
        .sheet(isPresented: $showMoveWholeVault) {
            MoveWholeVaultSheet(store: store) { showMoveWholeVault = false }
        }
        .sheet(isPresented: $showUniversalScanner) {
            UniversalQRScannerSheet(store: store) { showUniversalScanner = false }
        }
        .sheet(isPresented: $showReceiveTransfer) {
            RestoreAndTransferSheet(store: store) { showReceiveTransfer = false }
        }
        .sheet(isPresented: $showExportBackup) {
            ExportEncryptedBackupSheet(store: store) { showExportBackup = false }
        }
        .sheet(isPresented: $showHomeBoxRecovery) {
            HomeBoxRecoveryKeySheet(store: store) { showHomeBoxRecovery = false }
        }
        .sheet(isPresented: $showAddBackupPassphrase) {
            NavigationStack {
                ScrollView {
                    PassphraseSetupView(
                        store: store,
                        mode: .addBackupPassphrase(reason: backupPassphraseReason),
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
        .sheet(isPresented: $showSplitCodeSheet) {
            NavigationStack {
                ScrollView {
                    VStack(alignment: .leading, spacing: 16) {
                        Label("Zero-Apple 2-of-2 Split Backup Key Ready", systemImage: "checkmark.shield.fill")
                            .font(.headline)
                            .foregroundStyle(SanctuaryTheme.familySage)

                        Text("Your 256-bit Cloud Half is saved in iCloud Drive / Vahren. Save this 160-bit Personal Half outside iCloud Drive (such as Apple Passwords, 1Password, or a printed card). Both halves are required together to unlock on another device.")
                            .font(.subheadline)
                            .foregroundStyle(.secondary)

                        Text(generatedSplitCode)
                            .font(.system(.callout, design: .monospaced).weight(.semibold))
                            .textSelection(.enabled)
                            .padding(14)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .background(
                                RoundedRectangle(cornerRadius: 12, style: .continuous)
                                    .fill(SanctuaryTheme.cardBackground)
                            )

                        #if os(iOS)
                        Button {
                            UIPasteboard.general.string = generatedSplitCode
                            copiedSplitCode = true
                        } label: {
                            Label(copiedSplitCode ? "Copied Personal Half" : "Copy VHRN-K2 Code", systemImage: copiedSplitCode ? "checkmark" : "doc.on.doc")
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(SanctuaryTheme.vaultGold)
                        #endif
                    }
                    .padding(20)
                }
                .navigationTitle("Save Your Personal Half")
                #if os(iOS)
                .navigationBarTitleDisplayMode(.inline)
                #endif
                .toolbar {
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Done") { showSplitCodeSheet = false }
                    }
                }
            }
        }
        .sheet(isPresented: $showDecoySetup) {
            NavigationStack {
                Form {
                    if let decoyError {
                        Section {
                            Label(decoyError, systemImage: "exclamationmark.triangle.fill")
                                .foregroundStyle(.red)
                                .font(.footnote)
                        }
                    }
                    Section {
                        Text("Entering your Travel Decoy passphrase on the lock screen opens an ordinary travel notebook with no sign your real vault exists.")
                            .font(.footnote)
                            .foregroundStyle(.secondary)
                    }
                    Section("Travel Decoy Credentials") {
                        SecureField("Your main passphrase", text: $decoyRealPw)
                            #if os(iOS)
                            .textContentType(nil)
                            #endif
                        SecureField("New Travel Decoy passphrase (8+ characters)", text: $decoyNewPw)
                            #if os(iOS)
                            .textContentType(nil)
                            #endif
                    }
                }
                .navigationTitle("Travel Decoy")
                #if os(iOS)
                .navigationBarTitleDisplayMode(.inline)
                #endif
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button("Cancel") { showDecoySetup = false }
                    }
                    ToolbarItem(placement: .confirmationAction) {
                        Button("Save") {
                            decoyError = nil
                            let main = decoyRealPw
                            let decoy = decoyNewPw
                            guard main != decoy else {
                                decoyError = "Travel Decoy passphrase must differ from your main passphrase."
                                return
                            }
                            Task {
                                let ok = await store.configureTravelDecoy(
                                    realPassphrase: main,
                                    decoyPassphrase: decoy
                                )
                                if ok {
                                    showDecoySetup = false
                                } else {
                                    decoyError = store.errorMessage ?? "Could not configure Travel Decoy. Check your main passphrase."
                                }
                            }
                        }
                        .disabled(decoyRealPw.isEmpty || decoyNewPw.count < 8)
                    }
                }
            }
        }
    }
}
