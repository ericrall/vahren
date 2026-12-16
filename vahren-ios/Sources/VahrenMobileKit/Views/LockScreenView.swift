import SwiftUI

/// Progressive first-launch welcome (1-tap Face ID or guided passphrase) and clean Day-2 unlock screen.
public struct LockScreenView: View {
    @Bindable private var store: SanctuaryStore
    @State private var passphrase = ""
    @State private var isRevealed = false
    @State private var showPassphraseCreate = false
    @State private var showPassphraseUnlock = false
    @State private var showUniversalScan = false
    @State private var showTransferRestoreSheet = false
    @State private var splitRestoreCode = ""
    @FocusState private var unlockFieldFocused: Bool

    private let authenticator = BiometricAuthenticator()

    public init(store: SanctuaryStore) {
        self.store = store
    }

    private var biometryIcon: String {
        authenticator.biometryLabel() == "Touch ID" ? "touchid" : "faceid"
    }

    public var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 22) {
                    Spacer(minLength: 28)

                    ZStack {
                        RoundedRectangle(cornerRadius: 24, style: .continuous)
                            .fill(SanctuaryTheme.vaultGold.opacity(0.14))
                            .frame(width: 84, height: 84)
                        Image(systemName: "shield.lefthalf.filled")
                            .font(.system(size: 40, weight: .medium))
                            .foregroundStyle(SanctuaryTheme.vaultGold)
                    }
                    .accessibilityHidden(true)

                    VStack(spacing: 8) {
                        Text(store.isInitialized ? "Welcome back." : "Welcome to Vahren.")
                            .font(.largeTitle.weight(.semibold))
                            .foregroundStyle(SanctuaryTheme.inkPrimary)

                        Text("Your digital home, with real walls.")
                            .font(.subheadline)
                            .foregroundStyle(SanctuaryTheme.inkSecondary)
                            .multilineTextAlignment(.center)
                    }

                    if !store.isInitialized {
                        firstLaunchSection
                            .padding(.horizontal, 20)
                    } else {
                        returningUnlockSection
                            .padding(.horizontal, 20)
                    }

                    VStack(spacing: 6) {
                        Text("Wholly on your iPhone · ChaCha20-Poly1305 encryption")
                            .font(.caption.weight(.medium))
                            .foregroundStyle(SanctuaryTheme.inkSecondary)
                        Text("Open-source Apache-2.0 · No account required")
                            .font(.caption2)
                            .foregroundStyle(SanctuaryTheme.inkSecondary)
                    }
                    .multilineTextAlignment(.center)
                    .padding(.top, 14)
                }
                .padding()
            }
            .background(SanctuaryTheme.paperBackground.ignoresSafeArea())
            .sheet(isPresented: $showUniversalScan) {
                UniversalQRScannerSheet(store: store) {
                    showUniversalScan = false
                }
            }
            .sheet(isPresented: $showTransferRestoreSheet) {
                RestoreAndTransferSheet(store: store) {
                    showTransferRestoreSheet = false
                }
            }
        }
    }

    @ViewBuilder
    private var firstLaunchSection: some View {
        VStack(spacing: 14) {
            if !store.coldSanctuaryMode && store.icloudProbe.backupKeyFound {
                icloudVaultDetectedCard
            }

            if authenticator.isBiometryAvailable() && !showPassphraseCreate {
                VStack(spacing: 14) {
                    VStack(alignment: .leading, spacing: 10) {
                        Label("Encrypted locally on this iPhone only", systemImage: "lock.shield.fill")
                        Label("Hardware \(authenticator.biometryLabel()) key in Apple Secure Enclave", systemImage: biometryIcon)
                        Label("Zero cloud account, zero tracking, zero ads", systemImage: "hand.raised.fill")
                    }
                    .font(.subheadline)
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(16)
                    .background(
                        RoundedRectangle(cornerRadius: 16, style: .continuous)
                            .fill(SanctuaryTheme.cardBackground)
                    )

                    if let error = store.errorMessage {
                        Text(error)
                            .font(.footnote)
                            .foregroundStyle(.red)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }

                    Button {
                        Task { await store.createSanctuaryWithBiometrics() }
                    } label: {
                        HStack(spacing: 8) {
                            if store.isAuthenticating {
                                ProgressView().tint(.black)
                            } else {
                                Image(systemName: biometryIcon)
                            }
                            Text(store.isAuthenticating ? "Creating Vault..." : "Create My Vault with \(authenticator.biometryLabel())")
                                .font(.headline)
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 6)
                    }
                    .buttonStyle(.borderedProminent)
                    .controlSize(.large)
                    .tint(SanctuaryTheme.vaultGold)
                    .disabled(store.isAuthenticating)

                    Button("Or create with a passphrase instead") {
                        store.errorMessage = nil
                        showPassphraseCreate = true
                    }
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(SanctuaryTheme.vaultGold)
                    .padding(.top, 4)

                    Button {
                        store.errorMessage = nil
                        showUniversalScan = true
                    } label: {
                        Label("Scan QR to Move Existing Vault", systemImage: "qrcode.viewfinder")
                            .font(.subheadline.weight(.medium))
                    }
                    .foregroundStyle(SanctuaryTheme.vaultGold)
                    .padding(.top, 2)

                    Button("Or restore from backup file / 24 words") {
                        store.errorMessage = nil
                        showTransferRestoreSheet = true
                    }
                    .font(.caption.weight(.medium))
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                }
            } else {
                VStack(spacing: 12) {
                    PassphraseSetupView(
                        store: store,
                        mode: .createNewVault,
                        onSwitchToBiometrics: authenticator.isBiometryAvailable()
                            ? {
                                store.errorMessage = nil
                                showPassphraseCreate = false
                            }
                            : nil
                    )
                    .padding(18)
                    .background(
                        RoundedRectangle(cornerRadius: 18, style: .continuous)
                            .fill(SanctuaryTheme.cardBackground)
                    )

                    Button("Transfer or Restore Existing Vault") {
                        store.errorMessage = nil
                        showTransferRestoreSheet = true
                    }
                    .font(.footnote.weight(.medium))
                    .foregroundStyle(SanctuaryTheme.vaultGold)
                }
            }
        }
    }

    @ViewBuilder
    private var icloudVaultDetectedCard: some View {
        let probe = store.icloudProbe
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                Image(systemName: "icloud.and.arrow.down.fill")
                    .foregroundStyle(SanctuaryTheme.familySage)
                Text("Found Your Vault in iCloud Drive")
                    .font(.headline)
                    .foregroundStyle(SanctuaryTheme.inkPrimary)
            }

            if let fp = probe.backupKeyFingerprint {
                Text("KEY FP \(fp) · \(probe.frameCount) encrypted sync frame\(probe.frameCount == 1 ? "" : "s")")
                    .font(.caption.monospaced())
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
            }

            if probe.backupKeyEvicted {
                Text("Your encrypted Backup Key file is downloading from iCloud Drive now. Wait a moment and tap Check Again.")
                    .font(.footnote)
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                Button("Check Again") {
                    Task { await store.refreshICloudProbe() }
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            } else if probe.backupKeyMode == .icloudKeychainE2ee && probe.keychainKeyAvailable {
                Text("Your Apple iCloud Keychain E2EE unlock key is ready on this iPhone. Restore and sync your Mac notes in 1 tap.")
                    .font(.footnote)
                    .foregroundStyle(SanctuaryTheme.inkSecondary)

                Button {
                    Task { _ = await store.restoreFromICloudKeychain() }
                } label: {
                    HStack(spacing: 8) {
                        if store.isAuthenticating {
                            ProgressView().tint(.white)
                        } else {
                            Image(systemName: "key.icloud.fill")
                        }
                        Text(store.isAuthenticating ? "Restoring & Syncing..." : "Restore & Unlock with iCloud Keychain")
                            .font(.subheadline.weight(.semibold))
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 4)
                }
                .buttonStyle(.borderedProminent)
                .tint(SanctuaryTheme.familySage)
                .disabled(store.isAuthenticating)
            } else if probe.backupKeyMode == .split2Of2ZeroApple {
                Text("2-of-2 Split Cloud Half detected in iCloud Drive / Vahren. Paste your saved VHRN-K2-... Personal Half to restore and sync.")
                    .font(.footnote)
                    .foregroundStyle(SanctuaryTheme.inkSecondary)

                TextField("VHRN-K2-XXXXXX-XXXXXX-...", text: $splitRestoreCode)
                    .font(.system(.footnote, design: .monospaced))
                    .textFieldStyle(.roundedBorder)
                    .autocorrectionDisabled()
                    #if os(iOS)
                    .textInputAutocapitalization(.characters)
                    #endif

                Button {
                    let code = splitRestoreCode
                    Task {
                        let ok = await store.restoreFromICloudSplitKey(personalHalfCode: code)
                        if ok { splitRestoreCode = "" }
                    }
                } label: {
                    HStack(spacing: 8) {
                        if store.isAuthenticating {
                            ProgressView().tint(.black)
                        }
                        Text(store.isAuthenticating ? "Unlocking..." : "Restore & Unlock with 2-of-2 Split Key")
                            .font(.subheadline.weight(.semibold))
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 4)
                }
                .buttonStyle(.borderedProminent)
                .tint(SanctuaryTheme.vaultGold)
                .disabled(splitRestoreCode.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || store.isAuthenticating)
            } else {
                Text("Your iCloud Keychain unlock key has not synced to this iPhone yet. Make sure Settings -> Apple Account -> iCloud -> Passwords & Keychain is turned on.")
                    .font(.footnote)
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                Button("Check iCloud Keychain Again") {
                    Task { await store.refreshICloudProbe() }
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .fill(SanctuaryTheme.cardBackground)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .stroke(SanctuaryTheme.familySage.opacity(0.45), lineWidth: 1.2)
        )
    }

    @ViewBuilder
    private var returningUnlockSection: some View {
        VStack(spacing: 14) {
            if let error = store.errorMessage {
                Text(error)
                    .font(.footnote)
                    .foregroundStyle(.red)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }

            if let status = store.statusMessage {
                Text(status)
                    .font(.footnote)
                    .foregroundStyle(SanctuaryTheme.familySage)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }

            if store.isFaceIdEnabled && !showPassphraseUnlock {
                Button {
                    Task { await store.unlockWithBiometrics() }
                } label: {
                    HStack(spacing: 8) {
                        if store.isAuthenticating {
                            ProgressView().tint(.black)
                        } else {
                            Image(systemName: biometryIcon)
                        }
                        Text(store.isAuthenticating ? "Unlocking..." : "Unlock with \(authenticator.biometryLabel())")
                            .font(.headline)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 6)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .tint(SanctuaryTheme.vaultGold)
                .disabled(store.isAuthenticating)

                if store.hasPassphrase {
                    Button("Unlock with Passphrase") {
                        store.errorMessage = nil
                        showPassphraseUnlock = true
                        unlockFieldFocused = true
                    }
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(SanctuaryTheme.vaultGold)
                    .padding(.top, 4)
                }
            } else {
                HStack(spacing: 8) {
                    Group {
                        if isRevealed {
                            TextField("Passphrase", text: $passphrase)
                                .font(.system(.body, design: .monospaced))
                        } else {
                            SecureField("Passphrase", text: $passphrase)
                        }
                    }
                    .textFieldStyle(.roundedBorder)
                    .autocorrectionDisabled()
                    #if os(iOS)
                    .textInputAutocapitalization(.never)
                    .textContentType(nil)
                    #endif
                    .focused($unlockFieldFocused)
                    .submitLabel(.go)
                    .onSubmit { submitUnlock() }

                    Button {
                        isRevealed.toggle()
                    } label: {
                        Image(systemName: isRevealed ? "eye.slash" : "eye")
                            .foregroundStyle(SanctuaryTheme.inkSecondary)
                    }
                    .accessibilityLabel(isRevealed ? "Hide passphrase" : "Show passphrase")
                }

                Button(action: submitUnlock) {
                    HStack(spacing: 8) {
                        if store.isAuthenticating {
                            ProgressView().tint(.black)
                        }
                        Text(store.isAuthenticating ? "Unlocking..." : "Unlock Vahren")
                            .font(.headline)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 6)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .tint(SanctuaryTheme.vaultGold)
                .disabled(passphrase.isEmpty || store.isAuthenticating)

                if store.isFaceIdEnabled {
                    Button {
                        store.errorMessage = nil
                        showPassphraseUnlock = false
                        Task { await store.unlockWithBiometrics() }
                    } label: {
                        Label("Unlock with \(authenticator.biometryLabel())", systemImage: biometryIcon)
                            .frame(maxWidth: .infinity)
                    }
                    .buttonStyle(.bordered)
                }
            }

            if !store.coldSanctuaryMode
                && store.icloudProbe.backupKeyFound
                && store.icloudProbe.backupKeyMode == .icloudKeychainE2ee
                && store.icloudProbe.keychainKeyAvailable {
                Button {
                    Task { _ = await store.restoreFromICloudKeychain() }
                } label: {
                    Label("Unlock with iCloud Backup Key", systemImage: "key.icloud.fill")
                        .font(.subheadline.weight(.medium))
                        .frame(maxWidth: .infinity)
                }
                .buttonStyle(.bordered)
                .disabled(store.isAuthenticating)
            }
        }
    }

    private func submitUnlock() {
        let entered = passphrase
        guard !entered.isEmpty else { return }
        Task {
            await store.unlock(passphrase: entered)
            if store.isUnlocked {
                passphrase = ""
                showPassphraseUnlock = false
            }
        }
    }
}
