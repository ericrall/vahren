import SwiftUI

/// Settings, hardware-gated Face ID Keychain toggle, Travel Decoy, Emergency Lockdown, and privacy info.
public struct SettingsView: View {
    @Bindable private var store: SanctuaryStore
    @State private var showChangePassword = false
    @State private var showAddBackupPassphrase = false
    @State private var backupPassphraseReason: String?
    @State private var showDecoySetup = false
    @State private var showLockdownConfirm = false
    @State private var showMoveWholeVault = false
    @State private var showUniversalScanner = false
    @State private var showReceiveTransfer = false
    @State private var showExportBackup = false
    @State private var showHomeBoxRecovery = false
    @State private var showSplitCodeSheet = false
    @State private var generatedSplitCode = ""
    @State private var copiedSplitCode = false
    @State private var showMoreOptions = false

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
                        Text("Protection")
                    }

                    Section("iCloud Drive & Mac Sync") {
                        if store.coldSanctuaryMode {
                            Label("Blocked in Offline Phone mode (zero cloud, zero radios).", systemImage: "airplane.circle.fill")
                                .font(.footnote)
                                .foregroundStyle(.secondary)
                        } else if store.icloudSyncEnabled {
                            LabeledContent("Folder", value: "iCloud Drive / Vahren")
                            if let mode = store.cloudBackupKeyMode {
                                LabeledContent(
                                    "Backup Key",
                                    value: mode == .icloudKeychainE2ee ? "iCloud Keychain E2EE" : "2-of-2 Split (Zero Apple)"
                                )
                            }
                            if let fp = store.cloudBackupKeyFingerprint {
                                LabeledContent("Key Fingerprint", value: fp)
                                    .font(.caption.monospaced())
                            }
                            if let synced = store.icloudLastSyncUTC {
                                LabeledContent("Last Synced", value: String(synced.prefix(19)).replacingOccurrences(of: "T", with: " ") + " UTC")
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
                                    Text(store.isSyncingICloud ? "Syncing with Mac..." : "Sync with Mac Now")
                                }
                            }
                            .disabled(store.isSyncingICloud)

                            if store.cloudBackupKeyMode == .icloudKeychainE2ee {
                                Button("Upgrade to 2-of-2 Split Key (Zero Apple)", systemImage: "key.2.on.ring.fill") {
                                    Task {
                                        if let code = await store.enableICloudDriveSyncWithSplitKey() {
                                            generatedSplitCode = code
                                            copiedSplitCode = false
                                            showSplitCodeSheet = true
                                        }
                                    }
                                }
                                .disabled(store.isSyncingICloud)
                            } else {
                                Button("Switch to iCloud Keychain E2EE", systemImage: "key.icloud.fill") {
                                    Task { _ = await store.enableICloudDriveSyncWithKeychain() }
                                }
                                .disabled(store.isSyncingICloud)
                            }

                            Button("Turn Off iCloud Drive Sync", role: .destructive) {
                                Task { await store.disableICloudDriveSync() }
                            }
                        } else {
                            Text("Sync encrypted 4 KiB hash-chained frames and a verified Backup Key automatically between your Mac and iPhone via iCloud Drive / Vahren. Zero plaintext ever leaves your device; Travel Decoy never syncs.")
                                .font(.footnote)
                                .foregroundStyle(.secondary)

                            Button {
                                Task { _ = await store.enableICloudDriveSyncWithKeychain() }
                            } label: {
                                HStack {
                                    if store.isSyncingICloud {
                                        ProgressView()
                                    } else {
                                        Image(systemName: "icloud.and.arrow.up.fill")
                                    }
                                    Text(store.isSyncingICloud ? "Setting Up iCloud Sync..." : "Turn On iCloud Drive Sync & Key")
                                }
                            }
                            .disabled(store.isSyncingICloud)

                            Button("Set Up 2-of-2 Split Key (Zero Apple Keychain)", systemImage: "key.2.on.ring.fill") {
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

                    Section("Devices & Camera QR") {
                        Button("Scan from Another Device", systemImage: "qrcode.viewfinder") {
                            showUniversalScanner = true
                        }

                        Button("Move Whole Vault", systemImage: "qrcode") {
                            showMoveWholeVault = true
                        }
                    }

                    Section("Unlock & Passphrase") {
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
                        DisclosureGroup("More Backup & Travel Options", isExpanded: $showMoreOptions) {
                            Button("Export Backup File (.vahren-backup)", systemImage: "lock.doc.fill") {
                                showExportBackup = true
                            }
                            Button("Restore from File or 24 Words", systemImage: "arrow.down.doc.fill") {
                                showReceiveTransfer = true
                            }
                            Button("Create 24-Word Home Box Key", systemImage: "key.2.on.ring.fill") {
                                showHomeBoxRecovery = true
                            }
                            Button("Travel Decoy Passphrase", systemImage: "suitcase.fill") {
                                if store.hasPassphrase {
                                    decoyRealPw = ""
                                    decoyNewPw = ""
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
                            ShareLink(
                                item: store.markdownExportText(),
                                subject: Text("Vahren Markdown Export")
                            ) {
                                Label("Export Plain Markdown", systemImage: "square.and.arrow.up")
                            }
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
            .sheet(isPresented: $showMoveWholeVault) {
                MoveWholeVaultSheet(store: store) {
                    showMoveWholeVault = false
                }
            }
            .sheet(isPresented: $showUniversalScanner) {
                UniversalQRScannerSheet(store: store) {
                    showUniversalScanner = false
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
            .sheet(isPresented: $showSplitCodeSheet) {
                NavigationStack {
                    ScrollView {
                        VStack(alignment: .leading, spacing: 16) {
                            Label("Zero-Apple 2-of-2 Split Backup Key Ready", systemImage: "checkmark.shield.fill")
                                .font(.headline)
                                .foregroundStyle(SanctuaryTheme.familySage)

                            Text("Your 256-bit Cloud Half is saved in iCloud Drive / Vahren. Save this 160-bit Personal Half outside iCloud Drive (such as Apple Passwords, 1Password, or a printed wallet card). Both halves are required together to unlock your synced vault on a Mac or new iPhone.")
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
