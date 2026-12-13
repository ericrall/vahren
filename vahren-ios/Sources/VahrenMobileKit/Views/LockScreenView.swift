import SwiftUI

/// Lock screen with real password unlock, Travel Decoy support, and hardware-gated Face ID / Touch ID.
public struct LockScreenView: View {
    @Bindable private var store: SanctuaryStore
    @State private var passphrase = ""
    @State private var confirmPassphrase = ""

    private let authenticator = BiometricAuthenticator()

    public init(store: SanctuaryStore) {
        self.store = store
    }

    public var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 22) {
                    Spacer(minLength: 36)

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

                    VStack(spacing: 12) {
                        SecureField(
                            store.isInitialized ? "Password" : "Create a password (6+ characters)",
                            text: $passphrase
                        )
                        .textFieldStyle(.roundedBorder)
                        .textContentType(store.isInitialized ? .password : .newPassword)
                        .submitLabel(store.isInitialized ? .go : .next)
                        .onSubmit {
                            if store.isInitialized {
                                submitCredentials()
                            }
                        }

                        if !store.isInitialized {
                            SecureField("Repeat password", text: $confirmPassphrase)
                                .textFieldStyle(.roundedBorder)
                                .textContentType(.newPassword)
                                .submitLabel(.done)
                                .onSubmit { submitCredentials() }
                        }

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

                        Button(action: submitCredentials) {
                            Text(store.isInitialized ? "Unlock Vahren" : "Create Private Vault")
                                .font(.headline)
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 6)
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(SanctuaryTheme.vaultGold)
                        .disabled(passphrase.isEmpty)

                        if store.isInitialized && store.isFaceIdEnabled {
                            Button(
                                "Unlock with \(authenticator.biometryLabel())",
                                systemImage: authenticator.biometryLabel() == "Touch ID" ? "touchid" : "faceid"
                            ) {
                                Task { await store.unlockWithBiometrics() }
                            }
                            .buttonStyle(.bordered)
                            .frame(maxWidth: .infinity)
                        }
                    }
                    .padding(.horizontal, 20)

                    VStack(spacing: 6) {
                        Text("Wholly on your iPhone · ChaCha20-Poly1305 encryption")
                            .font(.caption.weight(.medium))
                            .foregroundStyle(SanctuaryTheme.inkSecondary)
                        Text("Open-source Apache-2.0 · No account required")
                            .font(.caption2)
                            .foregroundStyle(SanctuaryTheme.inkSecondary)
                    }
                    .multilineTextAlignment(.center)
                    .padding(.top, 18)
                }
                .padding()
            }
            .background(SanctuaryTheme.paperBackground.ignoresSafeArea())
        }
    }

    private func submitCredentials() {
        let entered = passphrase
        let confirm = confirmPassphrase
        Task {
            if store.isInitialized {
                await store.unlock(passphrase: entered)
            } else if entered == confirm {
                await store.createSanctuary(passphrase: entered)
            } else {
                store.errorMessage = "Those two passwords did not match."
            }
            passphrase = ""
            confirmPassphrase = ""
        }
    }
}
