import SwiftUI

/// Settings, hardware-gated Face ID Keychain toggle, Travel Decoy, Emergency Lockdown, and privacy info.
public struct SettingsView: View {
    @Bindable private var store: SanctuaryStore
    @State private var showChangePassword = false
    @State private var showAddBackupPassphrase = false
    @State private var backupPassphraseReason: String?
    @State private var showDecoySetup = false
    @State private var showLockdownConfirm = false
    @State private var showSendTransfer = false
    @State private var showReceiveTransfer = false
    @State private var showExportBackup = false
    @State private var showHomeBoxRecovery = false

    @State private var curPw = ""
    @State private var newPw = ""
    @State private var confirmPw = ""

    @State private var decoyRealPw = ""
    @State private var decoyNewPw = ""

    private let authenticator = BiometricAuthenticator()

    public init(store: SanctuaryStore) {
        self.store = store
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
                    Section("Unlock & Hardware Keychain") {
                        if store.isFaceIdEnabled {
                            LabeledContent(authenticator.biometryLabel(), value: "Enabled (.biometryCurrentSet)")
                            if store.hasPassphrase {
                                Button("Remove \(authenticator.biometryLabel()) Quick-Unlock", role: .destructive) {
                                    store.disableBiometrics()
                                }
                            }
                        } else {
                            Button(
                                "Enable \(authenticator.biometryLabel()) Quick-Unlock",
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
                                showChangePassword = true
                            }
                        } else {
                            Button("Add Backup Passphrase", systemImage: "key.shield.fill") {
                                backupPassphraseReason = nil
                                showAddBackupPassphrase = true
                            }
                        }
                    }

                    Section {
                        Toggle(isOn: $store.coldSanctuaryMode) {
                            Label("Cold Phone Mode (Offline Kernel)", systemImage: "airplane.circle.fill")
                        }
                        .tint(SanctuaryTheme.familySage)

                        LabeledContent("Radio Status") {
                            Text(store.radioMonitor.summaryLabel)
                                .foregroundStyle(store.radioMonitor.isNetworkActive ? .red : SanctuaryTheme.familySage)
                                .font(.footnote.weight(.medium))
                        }
                    } header: {
                        Text("Cold Phone Air-Gap")
                    } footer: {
                        Text("Turn a spare iPhone in permanent Airplane Mode into a separate offline kernel. Cold Phone Mode hard-blocks Wi-Fi sync, Mac Key, and local network transfers, alerts immediately if any radio turns on, and exchanges notes strictly over camera Optical QR (VUR1).")
                    }

                    Section("Travel Defense") {
                        Button("Configure Travel Decoy Passphrase", systemImage: "suitcase.fill") {
                            if store.hasPassphrase {
                                decoyRealPw = ""
                                decoyNewPw = ""
                                showDecoySetup = true
                            } else {
                                backupPassphraseReason = "Add a Backup Passphrase first so your real vault stays distinct from your Travel Decoy."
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

                if store.activeMode == .real {
                    Section("Transfer & Multi-Device Backup") {
                        Button("Link / Transfer to New Device (QR)", systemImage: "qrcode") {
                            showSendTransfer = true
                        }

                        Button("Link With Existing Mac / Phone", systemImage: "arrow.down.doc.fill") {
                            showReceiveTransfer = true
                        }

                        Button("Export Encrypted Backup (.vahren-backup)", systemImage: "lock.doc.fill") {
                            showExportBackup = true
                        }

                        Button("Create 24-Word Home Box Recovery Key", systemImage: "key.2.on.ring.fill") {
                            showHomeBoxRecovery = true
                        }
                    }
                }

                Section("Export & Ownership") {
                    ShareLink(
                        item: store.markdownExportText(),
                        subject: Text("Vahren Markdown Export")
                    ) {
                        Label("Export Notes as Markdown", systemImage: "square.and.arrow.up")
                    }
                }

                Section("How Vahren Protects You") {
                    Label("Wholly on your iPhone with 256-bit ChaCha20-Poly1305 encryption", systemImage: "lock.shield.fill")
                    Label("No cloud account, no telemetry, no third-party trackers", systemImage: "hand.raised.fill")
                    Label("Locks automatically when you leave the app", systemImage: "timer")
                    if let guideURL = URL(string: "https://vahren.rall.digital/guide/") {
                        Link(destination: guideURL) {
                            Label("Read the Plain-English Privacy Guide", systemImage: "book.pages")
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
            .navigationTitle("Settings")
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
                Text("This immediately stops the Mac Key bridge, deletes the hardware-gated biometric key from Keychain, and locks Vahren so only your password can open it.")
            }
            .sheet(isPresented: $showSendTransfer) {
                SendVaultTransferSheet(store: store) {
                    showSendTransfer = false
                }
            }
            .sheet(isPresented: $showReceiveTransfer) {
                RestoreAndTransferSheet(store: store) {
                    showReceiveTransfer = false
                }
            }
            .sheet(isPresented: $showExportBackup) {
                ExportEncryptedBackupSheet(store: store) {
                    showExportBackup = false
                }
            }
            .sheet(isPresented: $showHomeBoxRecovery) {
                HomeBoxRecoveryKeySheet(store: store) {
                    showHomeBoxRecovery = false
                }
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
            .sheet(isPresented: $showChangePassword) {
                NavigationStack {
                    Form {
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
                                guard newPw == confirmPw else {
                                    store.errorMessage = "The two new passphrases did not match."
                                    return
                                }
                                let current = curPw
                                let updated = newPw
                                Task {
                                    let ok = await store.changePassphrase(current: current, updated: updated)
                                    if ok { showChangePassword = false }
                                }
                            }
                            .disabled(curPw.isEmpty || newPw.count < 8 || confirmPw.isEmpty)
                        }
                    }
                }
            }
            .sheet(isPresented: $showDecoySetup) {
                NavigationStack {
                    Form {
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
                                let main = decoyRealPw
                                let decoy = decoyNewPw
                                Task {
                                    let ok = await store.configureTravelDecoy(
                                        realPassphrase: main,
                                        decoyPassphrase: decoy
                                    )
                                    if ok { showDecoySetup = false }
                                }
                            }
                            .disabled(decoyRealPw.isEmpty || decoyNewPw.count < 8)
                        }
                    }
                }
            }
        }
    }
}
