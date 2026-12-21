import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

/// Stage 0 ultra-clean first-launch welcome (1-tap Face ID) and returning unlock screen.
public struct LockScreenView: View {
    @Bindable private var store: SanctuaryStore
    @State private var passphrase = ""
    @State private var isRevealed = false
    @State private var showPassphraseCreate = false
    @State private var showPassphraseUnlock = false
    @State private var showRestoreSheet = false
    @State private var showUniversalScan = false
    @State private var showRestoreActions = false
    @State private var copiedDiagnostics = false
    @State private var splitRestoreCode = ""
    @State private var isRecheckingICloud = false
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
                VStack(spacing: 24) {
                    Spacer(minLength: 52)

                    ZStack {
                        RoundedRectangle(cornerRadius: 20, style: .continuous)
                            .fill(SanctuaryTheme.vaultGold.opacity(0.12))
                            .frame(width: 68, height: 68)
                        Image(systemName: "shield.lefthalf.filled")
                            .font(.system(size: 32, weight: .medium))
                            .foregroundStyle(SanctuaryTheme.vaultGold)
                    }
                    .accessibilityHidden(true)

                    VStack(spacing: 8) {
                        Text(store.isInitialized ? "Welcome back." : "Welcome to Vahren.")
                            .font(.system(.largeTitle, design: .serif).weight(.semibold))
                            .foregroundStyle(SanctuaryTheme.inkPrimary)

                        Text(
                            store.isInitialized
                                ? (store.protectionLevel == .pairedPhone
                                    ? "Your private vault is locked. Unlock to reconnect your Mac Key."
                                    : "Your private vault is locked.")
                                : "Private AI and encrypted notes, wholly on your iPhone."
                        )
                        .font(.subheadline)
                        .foregroundStyle(SanctuaryTheme.inkSecondary)
                        .multilineTextAlignment(.center)
                    }
                    .padding(.horizontal, 12)

                    if !store.isInitialized {
                        firstLaunchSection
                            .padding(.horizontal, 20)
                    } else {
                        returningUnlockSection
                            .padding(.horizontal, 20)
                    }
                }
                .padding()
            }
            .background(SanctuaryTheme.paperBackground.ignoresSafeArea())
            .confirmationDialog(
                "Restore Existing Vault",
                isPresented: $showRestoreActions,
                titleVisibility: .visible
            ) {
                Button("Scan QR from Mac or iPhone") {
                    store.errorMessage = nil
                    showUniversalScan = true
                }
                Button("Restore from Backup File or 24 Words") {
                    store.errorMessage = nil
                    showRestoreSheet = true
                }
                Button("Cancel", role: .cancel) {}
            }
            .sheet(isPresented: $showUniversalScan) {
                UniversalQRScannerSheet(store: store) {
                    showUniversalScan = false
                }
            }
            .sheet(isPresented: $showRestoreSheet) {
                RestoreAndTransferSheet(store: store) {
                    showRestoreSheet = false
                }
            }
        }
    }

    @ViewBuilder
    private var firstLaunchSection: some View {
        let hasCloudVault = !store.coldSanctuaryMode && (store.icloudProbe.backupKeyFound || store.icloudProbe.backupKeyEvicted)
        VStack(spacing: 16) {
            if hasCloudVault {
                icloudVaultDetectedCard
            }

            if authenticator.isBiometryAvailable() && !showPassphraseCreate {
                VStack(spacing: 16) {
                    if let error = store.errorMessage {
                        Text(error)
                            .font(.footnote)
                            .foregroundStyle(.red)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }

                    if hasCloudVault {
                        Button {
                            Task { await store.createSanctuaryWithBiometrics() }
                        } label: {
                            HStack(spacing: 8) {
                                if store.isAuthenticating {
                                    ProgressView()
                                } else {
                                    Image(systemName: biometryIcon)
                                }
                                Text(store.isAuthenticating ? "Securing Vault..." : "Start Fresh with \(authenticator.biometryLabel())")
                                    .font(.subheadline.weight(.semibold))
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 4)
                        }
                        .buttonStyle(.bordered)
                        .controlSize(.large)
                        .disabled(store.isAuthenticating)
                    } else {
                        Button {
                            Task { await store.createSanctuaryWithBiometrics() }
                        } label: {
                            HStack(spacing: 8) {
                                if store.isAuthenticating {
                                    ProgressView().tint(.white)
                                } else {
                                    Image(systemName: biometryIcon)
                                }
                                Text(store.isAuthenticating ? "Securing Vault..." : "Continue with \(authenticator.biometryLabel())")
                                    .font(.headline)
                            }
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 6)
                        }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.large)
                        .tint(SanctuaryTheme.vaultGold)
                        .disabled(store.isAuthenticating)
                    }

                    Button {
                        store.errorMessage = nil
                        showUniversalScan = true
                    } label: {
                        HStack(spacing: 8) {
                            Image(systemName: "qrcode.viewfinder")
                            Text("Link With Your Mac (Max Security)")
                                .font(.subheadline.weight(.semibold))
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 4)
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.large)
                    .tint(SanctuaryTheme.vaultGold)
                    .disabled(store.isAuthenticating)

                    HStack(spacing: 14) {
                        Button("Use Passphrase") {
                            store.errorMessage = nil
                            showPassphraseCreate = true
                        }
                        .foregroundStyle(SanctuaryTheme.inkSecondary)

                        Text("·")
                            .foregroundStyle(SanctuaryTheme.inkSecondary.opacity(0.6))
                            .accessibilityHidden(true)

                        Button("Restore") {
                            store.errorMessage = nil
                            showRestoreActions = true
                        }
                        .foregroundStyle(SanctuaryTheme.inkSecondary)
                    }
                    .font(.subheadline.weight(.medium))
                    .padding(.top, 4)
                }
            } else {
                VStack(spacing: 14) {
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
                    .overlay(
                        RoundedRectangle(cornerRadius: 18, style: .continuous)
                            .stroke(SanctuaryTheme.borderSubtle, lineWidth: 1)
                    )

                    Button {
                        store.errorMessage = nil
                        showUniversalScan = true
                    } label: {
                        HStack(spacing: 8) {
                            Image(systemName: "qrcode.viewfinder")
                            Text("Link With Your Mac (Max Security)")
                                .font(.subheadline.weight(.semibold))
                        }
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 4)
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.large)
                    .tint(SanctuaryTheme.vaultGold)

                    Button("Restore Existing Vault") {
                        store.errorMessage = nil
                        showRestoreActions = true
                    }
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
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

            if probe.backupKeyEvicted {
                HStack(spacing: 8) {
                    ProgressView()
                        .controlSize(.small)
                    Text("Downloading your encrypted Backup Key from iCloud Drive...")
                        .font(.footnote.weight(.medium))
                        .foregroundStyle(SanctuaryTheme.inkPrimary)
                }
                Text("Wait a moment and tap Check Again so you don't start an empty vault by mistake.")
                    .font(.caption)
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                Button {
                    isRecheckingICloud = true
                    Task {
                        await store.refreshICloudProbe()
                        isRecheckingICloud = false
                    }
                } label: {
                    HStack(spacing: 6) {
                        if isRecheckingICloud {
                            ProgressView().controlSize(.small)
                        }
                        Text(isRecheckingICloud ? "Checking..." : "Check Again")
                            .font(.subheadline.weight(.semibold))
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 4)
                }
                .buttonStyle(.borderedProminent)
                .tint(SanctuaryTheme.vaultGold)
                .disabled(isRecheckingICloud)
            } else if probe.backupKeyMode == .icloudKeychainE2ee && probe.keychainKeyAvailable {
                Text("Your encrypted vault and iCloud Backup Key are ready on this iPhone.")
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
                        Text(store.isAuthenticating ? "Restoring..." : "Restore & Unlock")
                            .font(.subheadline.weight(.semibold))
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 4)
                }
                .buttonStyle(.borderedProminent)
                .tint(SanctuaryTheme.familySage)
                .disabled(store.isAuthenticating)
            } else if probe.backupKeyMode == .split2Of2ZeroApple {
                Text("Paste your saved VHRN-K2-... Personal Half to restore on this iPhone.")
                    .font(.footnote)
                    .foregroundStyle(SanctuaryTheme.inkSecondary)

                HStack(spacing: 8) {
                    TextField("VHRN-K2-...", text: $splitRestoreCode)
                        .font(.system(.footnote, design: .monospaced))
                        .textFieldStyle(.roundedBorder)
                        .autocorrectionDisabled()
                        #if os(iOS)
                        .textInputAutocapitalization(.characters)
                        #endif
                        .submitLabel(.go)
                        .onSubmit {
                            let code = splitRestoreCode.trimmingCharacters(in: .whitespacesAndNewlines)
                            guard !code.isEmpty, !store.isAuthenticating else { return }
                            Task {
                                let ok = await store.restoreFromICloudSplitKey(personalHalfCode: code)
                                if ok { splitRestoreCode = "" }
                            }
                        }

                    #if os(iOS)
                    Button("Paste") {
                        if let clip = UIPasteboard.general.string {
                            splitRestoreCode = clip.trimmingCharacters(in: .whitespacesAndNewlines)
                        }
                    }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
                    #endif
                }

                Button {
                    let code = splitRestoreCode
                    Task {
                        let ok = await store.restoreFromICloudSplitKey(personalHalfCode: code)
                        if ok { splitRestoreCode = "" }
                    }
                } label: {
                    HStack(spacing: 8) {
                        if store.isAuthenticating {
                            ProgressView().tint(.white)
                        }
                        Text(store.isAuthenticating ? "Unlocking..." : "Restore & Unlock")
                            .font(.subheadline.weight(.semibold))
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 4)
                }
                .buttonStyle(.borderedProminent)
                .tint(SanctuaryTheme.vaultGold)
                .disabled(splitRestoreCode.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || store.isAuthenticating)
            } else {
                Text("Turn on Settings -> Apple Account -> iCloud -> Passwords & Keychain to restore in one tap.")
                    .font(.footnote)
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                Button("Check Again") {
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
                .stroke(SanctuaryTheme.familySage.opacity(0.4), lineWidth: 1)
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
                            ProgressView().tint(.white)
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
                    Button("Enter Passphrase") {
                        store.errorMessage = nil
                        showPassphraseUnlock = true
                        unlockFieldFocused = true
                    }
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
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
                            .frame(minWidth: 44, minHeight: 44)
                    }
                    .accessibilityLabel(isRevealed ? "Hide passphrase" : "Show passphrase")
                }

                Button(action: submitUnlock) {
                    HStack(spacing: 8) {
                        if store.isAuthenticating {
                            ProgressView().tint(.white)
                        }
                        Text(store.isAuthenticating ? "Unlocking..." : "Unlock")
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
                    Button("Unlock with \(authenticator.biometryLabel())", systemImage: biometryIcon) {
                        store.errorMessage = nil
                        showPassphraseUnlock = false
                        Task { await store.unlockWithBiometrics() }
                    }
                    .font(.subheadline.weight(.medium))
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                    .padding(.top, 2)
                }
            }

            if !store.coldSanctuaryMode
                && store.icloudProbe.backupKeyFound
                && store.icloudProbe.backupKeyMode == .icloudKeychainE2ee
                && store.icloudProbe.keychainKeyAvailable {
                Button("Unlock with iCloud Backup Key", systemImage: "key.icloud.fill") {
                    Task { _ = await store.restoreFromICloudKeychain() }
                }
                .font(.footnote.weight(.medium))
                .foregroundStyle(SanctuaryTheme.inkSecondary)
                .disabled(store.isAuthenticating)
                .padding(.top, 4)
            }

            HStack(spacing: 14) {
                Button("Re-Link With Mac or Restore") {
                    store.errorMessage = nil
                    showRestoreActions = true
                }
                .foregroundStyle(SanctuaryTheme.inkSecondary)

                if store.errorMessage != nil {
                    Text("·")
                        .foregroundStyle(SanctuaryTheme.inkSecondary.opacity(0.6))
                        .accessibilityHidden(true)

                    Button(copiedDiagnostics ? "Copied Diagnostics" : "Copy Safe Diagnostics") {
                        #if canImport(UIKit)
                        UIPasteboard.general.string = store.copyableDiagnosticsReport()
                        #endif
                        copiedDiagnostics = true
                        Task {
                            try? await Task.sleep(for: .seconds(2))
                            copiedDiagnostics = false
                        }
                    }
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                }
            }
            .font(.footnote.weight(.medium))
            .padding(.top, 8)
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
