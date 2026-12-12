import SwiftUI

/// Calm Face ID / Password lock screen engineered for 1-second effortless entry.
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
            VStack(spacing: 20) {
                Spacer()

                Image(systemName: "shield.lefthalf.filled")
                    .font(.system(size: 48))
                    .foregroundStyle(SanctuaryTheme.vaultGold)
                    .accessibilityHidden(true)

                VStack(spacing: 6) {
                    Text(store.isInitialized ? "Welcome back." : "Welcome to Vahren.")
                        .font(.largeTitle.weight(.semibold))
                        .foregroundStyle(SanctuaryTheme.inkPrimary)

                    Text("Vault-grade privacy. Paper-notebook simplicity.")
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

                    if !store.isInitialized {
                        SecureField("Repeat password", text: $confirmPassphrase)
                            .textFieldStyle(.roundedBorder)
                    }

                    if let error = store.errorMessage {
                        Text(error)
                            .font(.footnote)
                            .foregroundStyle(.red)
                            .frame(maxWidth: .infinity, alignment: .leading)
                    }

                    Button {
                        Task {
                            if store.isInitialized {
                                await store.unlock(passphrase: passphrase)
                            } else if passphrase == confirmPassphrase {
                                await store.createSanctuary(passphrase: passphrase)
                            } else {
                                store.errorMessage = "Those two passwords didn't match."
                            }
                            passphrase = ""
                            confirmPassphrase = ""
                        }
                    } label: {
                        Text(store.isInitialized ? "Unlock Sanctuary" : "Create Private Sanctuary")
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 6)
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(SanctuaryTheme.vaultGold)

                    if store.isInitialized {
                        Button("Unlock with \(authenticator.biometryLabel())", systemImage: "faceid") {
                            Task {
                                _ = await authenticator.authenticate()
                            }
                        }
                        .buttonStyle(.bordered)
                    }
                }
                .padding(.horizontal, 24)

                Spacer()

                Text("Quantum-ready local encryption · Zero cloud accounts · Zero trackers")
                    .font(.caption)
                    .foregroundStyle(SanctuaryTheme.inkSecondary)
                    .multilineTextAlignment(.center)
                    .padding(.bottom, 16)
            }
            .padding()
            .background(SanctuaryTheme.paperBackground.ignoresSafeArea())
        }
    }
}
