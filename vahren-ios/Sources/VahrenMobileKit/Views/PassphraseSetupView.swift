import SwiftUI
#if canImport(UIKit)
import UIKit
#endif

public enum PassphraseSetupMode: Sendable {
    case createNewVault
    case addBackupPassphrase(reason: String?)
}

/// Zero-iCloud-hijack passphrase creation view with 1-tap 6-word memorable generator,
/// live plain-English strength rating, reveal toggle, and smooth keyboard focus.
public struct PassphraseSetupView: View {
    @Bindable private var store: SanctuaryStore
    private let mode: PassphraseSetupMode
    private let onComplete: (() -> Void)?
    private let onSwitchToBiometrics: (() -> Void)?

    @State private var passphrase = ""
    @State private var confirmPassphrase = ""
    @State private var isRevealed = false
    @State private var confirmedSaved = false
    @State private var enableBiometrics = true
    @State private var copiedPassphrase = false
    @State private var localValidationError: String?

    private enum Field: Hashable {
        case primary
        case confirm
    }
    @FocusState private var focusedField: Field?

    private let authenticator = BiometricAuthenticator()

    public init(
        store: SanctuaryStore,
        mode: PassphraseSetupMode,
        onComplete: (() -> Void)? = nil,
        onSwitchToBiometrics: (() -> Void)? = nil
    ) {
        self.store = store
        self.mode = mode
        self.onComplete = onComplete
        self.onSwitchToBiometrics = onSwitchToBiometrics
    }

    private var strength: PassphraseStrength {
        PassphraseGenerator.evaluateStrength(passphrase)
    }

    private var strengthColor: Color {
        switch strength {
        case .empty: .secondary
        case .tooShort: .red
        case .fair: .orange
        case .strong: SanctuaryTheme.vaultGold
        case .veryStrong: SanctuaryTheme.familySage
        }
    }

    private var canSubmit: Bool {
        guard strength.isAcceptable, !store.isAuthenticating else { return false }
        if isRevealed {
            return confirmedSaved
        }
        return !confirmPassphrase.isEmpty
    }

    private var titleText: String {
        switch mode {
        case .createNewVault:
            "Choose a Passphrase"
        case .addBackupPassphrase:
            "Add Backup Passphrase"
        }
    }

    private var subtitleText: String {
        switch mode {
        case .createNewVault:
            "Vahren keeps no cloud copy and cannot email a reset link. Pick 6 memorable words or type your own."
        case let .addBackupPassphrase(reason):
            reason ?? "Protect against a lost iPhone or Face ID reset, and unlock Travel Decoy and Emergency Lockdown."
        }
    }

    private var submitLabel: String {
        switch mode {
        case .createNewVault:
            "Create Private Vault"
        case .addBackupPassphrase:
            "Save Backup Passphrase"
        }
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            VStack(alignment: .leading, spacing: 6) {
                Text(titleText)
                    .font(.title2.weight(.semibold))
                    .foregroundStyle(SanctuaryTheme.inkPrimary)
                Text(subtitleText)
                    .font(.subheadline)
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
            }

            // 1-tap 6-word memorable passphrase generator
            HStack(spacing: 10) {
                Button {
                    passphrase = PassphraseGenerator.generate(wordCount: 6)
                    confirmPassphrase = passphrase
                    isRevealed = true
                    confirmedSaved = false
                    localValidationError = nil
                    store.errorMessage = nil
                    focusedField = nil
                } label: {
                    Label(
                        passphrase.isEmpty ? "Suggest 6 Words" : "Shuffle Words",
                        systemImage: "dice.fill"
                    )
                    .font(.subheadline.weight(.medium))
                }
                .buttonStyle(.bordered)
                .tint(SanctuaryTheme.vaultGold)

                if !passphrase.isEmpty && isRevealed {
                    Button {
                        copyToClipboard(passphrase)
                        copiedPassphrase = true
                        Task {
                            try? await Task.sleep(for: .seconds(2))
                            copiedPassphrase = false
                        }
                    } label: {
                        Label(copiedPassphrase ? "Copied" : "Copy", systemImage: copiedPassphrase ? "checkmark" : "doc.on.doc")
                            .font(.subheadline.weight(.medium))
                    }
                    .buttonStyle(.bordered)
                }

                Spacer()

                Button {
                    isRevealed.toggle()
                    localValidationError = nil
                } label: {
                    Image(systemName: isRevealed ? "eye.slash" : "eye")
                        .foregroundStyle(SanctuaryTheme.inkSecondary)
                }
                .accessibilityLabel(isRevealed ? "Hide passphrase" : "Show passphrase")
            }

            // Primary passphrase field (NO .newPassword textContentType => zero iCloud Passwords hijack)
            VStack(alignment: .leading, spacing: 8) {
                Group {
                    if isRevealed {
                        TextField("At least 8 characters or 6 words", text: $passphrase, axis: .vertical)
                            .font(.system(.body, design: .monospaced))
                            .lineLimit(1...3)
                    } else {
                        SecureField("At least 8 characters", text: $passphrase)
                    }
                }
                .textFieldStyle(.roundedBorder)
                .autocorrectionDisabled()
                #if os(iOS)
                .textInputAutocapitalization(.never)
                .textContentType(nil)
                #endif
                .focused($focusedField, equals: .primary)
                .submitLabel(isRevealed ? .done : .next)
                .onSubmit {
                    if !isRevealed {
                        focusedField = .confirm
                    }
                }
                .onChange(of: passphrase) { _, _ in
                    localValidationError = nil
                    store.errorMessage = nil
                }

                // Live plain-English strength bar
                VStack(alignment: .leading, spacing: 4) {
                    ProgressView(value: strength.progress)
                        .tint(strengthColor)
                    Text(strength.label)
                        .font(.caption)
                        .foregroundStyle(strengthColor)
                }

                if isRevealed {
                    Toggle(isOn: $confirmedSaved) {
                        Text("I memorized or saved this passphrase (Vahren cannot reset it)")
                            .font(.footnote)
                            .foregroundStyle(SanctuaryTheme.inkPrimary)
                    }
                    .tint(SanctuaryTheme.vaultGold)
                    .padding(.top, 4)
                } else {
                    SecureField("Repeat passphrase", text: $confirmPassphrase)
                        .textFieldStyle(.roundedBorder)
                        .autocorrectionDisabled()
                        #if os(iOS)
                        .textInputAutocapitalization(.never)
                        .textContentType(nil)
                        #endif
                        .focused($focusedField, equals: .confirm)
                        .submitLabel(.done)
                        .onSubmit { submit() }
                        .onChange(of: confirmPassphrase) { _, _ in
                            localValidationError = nil
                        }
                }
            }

            if case .createNewVault = mode, authenticator.isBiometryAvailable() {
                Toggle(isOn: $enableBiometrics) {
                    Label(
                        "Turn on \(authenticator.biometryLabel()) Quick-Unlock",
                        systemImage: authenticator.biometryLabel() == "Touch ID" ? "touchid" : "faceid"
                    )
                    .font(.subheadline)
                }
                .tint(SanctuaryTheme.vaultGold)
            }

            if let err = localValidationError ?? store.errorMessage {
                Text(err)
                    .font(.footnote)
                    .foregroundStyle(.red)
            }

            Button(action: submit) {
                HStack(spacing: 8) {
                    if store.isAuthenticating {
                        ProgressView()
                            .tint(.black)
                    }
                    Text(store.isAuthenticating ? "Securing Vault..." : submitLabel)
                        .font(.headline)
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 6)
            }
            .buttonStyle(.borderedProminent)
            .controlSize(.large)
            .tint(SanctuaryTheme.vaultGold)
            .disabled(!canSubmit)

            if let onSwitchToBiometrics {
                Button("Back to 1-Tap \(authenticator.biometryLabel()) Setup") {
                    onSwitchToBiometrics()
                }
                .font(.footnote.weight(.medium))
                .foregroundStyle(SanctuaryTheme.vaultGold)
                .frame(maxWidth: .infinity)
                .padding(.top, 2)
            }
        }
    }

    private func submit() {
        localValidationError = nil
        store.errorMessage = nil
        let trimmed = passphrase.trimmingCharacters(in: .whitespacesAndNewlines)
        guard trimmed.count >= 8 else {
            localValidationError = "Please use at least 8 characters (or tap Suggest 6 Words)."
            return
        }
        if !isRevealed && passphrase != confirmPassphrase {
            // Preserve primary field so a single typo never forces re-typing everything
            localValidationError = "The second passphrase did not match. Tap the eye icon to inspect or re-enter the second box."
            confirmPassphrase = ""
            focusedField = .confirm
            return
        }

        let secret = passphrase
        let shouldEnableBio = enableBiometrics && authenticator.isBiometryAvailable()
        Task {
            switch mode {
            case .createNewVault:
                await store.createSanctuary(passphrase: secret, enableBiometrics: shouldEnableBio)
                if store.isUnlocked {
                    passphrase = ""
                    confirmPassphrase = ""
                    onComplete?()
                }
            case .addBackupPassphrase:
                let ok = await store.setInitialBackupPassphrase(secret)
                if ok {
                    passphrase = ""
                    confirmPassphrase = ""
                    onComplete?()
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
