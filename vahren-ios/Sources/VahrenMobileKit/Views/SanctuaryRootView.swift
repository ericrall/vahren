import SwiftUI

/// Top-level root view switching cleanly between the Lock Screen and the 3-tab Vault,
/// with automatic locking on background, iOS 17+ `isSceneCaptured` screen-recording blur,
/// and live Assume-Spyware per-note Mac approval prompts across all tabs.
public struct SanctuaryRootView: View {
    @Environment(\.scenePhase) private var scenePhase
    #if os(iOS)
    @Environment(\.isSceneCaptured) private var isSceneCaptured
    #endif
    @Bindable private var store: SanctuaryStore
    @State private var selectedTab: Int
    @State private var allowCapturedReveal = false
    @State private var showOnboardingMacScanner = false

    public init(store: SanctuaryStore, initialTab: Int = 0) {
        self.store = store
        _selectedTab = State(initialValue: initialTab)
    }

    private var shouldObscureForCapture: Bool {
        #if os(iOS)
        return store.isUnlocked && isSceneCaptured && !allowCapturedReveal
        #else
        return false
        #endif
    }

    public var body: some View {
        ZStack {
            Group {
                if store.isUnlocked {
                    TabView(selection: $selectedTab) {
                        if store.activeMode == .real {
                            Tab("Chat", systemImage: "bubble.left.and.bubble.right.fill", value: 0) {
                                PrivateChatView(store: store)
                            }
                        }
                        Tab("Vault", systemImage: "book.closed.fill", value: 1) {
                            QuickCaptureJournalView(store: store)
                        }
                        if store.activeMode == .real && store.journey.showMacKeyTab {
                            Tab("Mac Key", systemImage: "iphone.radiowaves.left.and.right", value: 2) {
                                MacPresenceView(store: store)
                            }
                        }
                        Tab("Settings", systemImage: "gearshape.fill", value: 3) {
                            SettingsView(store: store)
                        }
                    }
                    .tint(SanctuaryTheme.vaultGold)
                    .onChange(of: store.activeMode) { _, newMode in
                        if newMode == .decoy && (selectedTab == 0 || selectedTab == 2) {
                            selectedTab = 1
                        }
                    }
                    .onChange(of: store.journey.showMacKeyTab) { _, showMacKey in
                        if !showMacKey && selectedTab == 2 {
                            selectedTab = 3
                        }
                    }
                    .onAppear {
                        if store.activeMode == .decoy && (selectedTab == 0 || selectedTab == 2) {
                            selectedTab = 1
                        } else if !store.journey.showMacKeyTab && selectedTab == 2 {
                            selectedTab = 0
                        }
                    }
                } else {
                    LockScreenView(store: store)
                }
            }
            .blur(radius: shouldObscureForCapture ? 22 : 0)

            // Cold Phone Mode: live radio/network alarm if Wi-Fi, Cellular, or Ethernet is active
            if store.coldSanctuaryMode && store.radioMonitor.isNetworkActive && store.isUnlocked {
                VStack {
                    HStack(spacing: 12) {
                        Image(systemName: "wifi.exclamationmark")
                            .font(.title3)
                            .foregroundStyle(.white)
                        VStack(alignment: .leading, spacing: 2) {
                            Text("Turn on Airplane Mode")
                                .font(.subheadline.weight(.bold))
                                .foregroundStyle(.white)
                            Text("\(store.radioMonitor.summaryLabel) is on. Keep Wi-Fi and Bluetooth off in Offline Phone mode.")
                                .font(.caption)
                                .foregroundStyle(.white.opacity(0.92))
                        }
                        Spacer(minLength: 4)
                        Button("Lock") {
                            Task { await store.lock() }
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(.black.opacity(0.45))
                        .controlSize(.small)
                    }
                    .padding(12)
                    .background(Color.red.gradient, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                    .shadow(radius: 10)
                    .padding(.horizontal, 14)
                    .padding(.top, 8)
                    Spacer()
                }
                .transition(.move(edge: .top).combined(with: .opacity))
            }

            // Assume-Spyware per-note Mac Key physical approval card (visible over any tab)
            if store.pendingPresenceApproval != nil, store.isUnlocked {
                VStack {
                    VStack(alignment: .leading, spacing: 10) {
                        HStack(spacing: 10) {
                            Image(systemName: "hand.raised.shield.fill")
                                .font(.title2)
                                .foregroundStyle(SanctuaryTheme.vaultGold)
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Mac Wants to Open 1 Note")
                                    .font(.headline)
                                    .foregroundStyle(.primary)
                                Text("Tap Approve only if you just clicked a protected note on your Mac.")
                                    .font(.caption)
                                    .foregroundStyle(.secondary)
                            }
                        }
                        HStack(spacing: 10) {
                            Button {
                                store.approvePendingPresenceRequest()
                            } label: {
                                Label("Approve 1 Note", systemImage: "checkmark.circle.fill")
                                    .font(.subheadline.weight(.semibold))
                                    .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(SanctuaryTheme.familySage)

                            Button(role: .destructive) {
                                store.denyPendingPresenceRequest()
                            } label: {
                                Label("Deny", systemImage: "xmark.circle.fill")
                                    .font(.subheadline.weight(.semibold))
                                    .frame(maxWidth: .infinity)
                            }
                            .buttonStyle(.borderedProminent)
                            .tint(.red)
                        }
                    }
                    .padding(16)
                    .background(.regularMaterial, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
                    .overlay(
                        RoundedRectangle(cornerRadius: 18, style: .continuous)
                            .stroke(SanctuaryTheme.vaultGold.opacity(0.6), lineWidth: 1.5)
                    )
                    .shadow(radius: 16)
                    .padding(.horizontal, 16)
                    .padding(.top, 8)
                    Spacer()
                }
                .transition(.move(edge: .top).combined(with: .opacity))
            }

            // iOS 17+ Cooperative Screen Capture Curtain (stops screen recording & AirPlay leaks)
            if shouldObscureForCapture {
                VStack(spacing: 18) {
                    Image(systemName: "eye.slash.fill")
                        .font(.system(size: 48))
                        .foregroundStyle(SanctuaryTheme.vaultGold)
                    Text("Screen Capture Detected")
                        .font(.title2.weight(.semibold))
                    Text("Vahren automatically hides your notes while screen recording or mirroring is active.")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                        .multilineTextAlignment(.center)
                        .padding(.horizontal, 28)

                    VStack(spacing: 10) {
                        Button(role: .destructive) {
                            Task { await store.lock() }
                        } label: {
                            Label("Lock Vault Now", systemImage: "lock.fill")
                                .font(.headline)
                                .frame(maxWidth: .infinity)
                        }
                        .buttonStyle(.borderedProminent)
                        .controlSize(.large)
                        .tint(.red)

                        Button("Reveal Anyway") {
                            allowCapturedReveal = true
                        }
                        .font(.footnote.weight(.medium))
                        .foregroundStyle(SanctuaryTheme.vaultGold)
                    }
                    .padding(.horizontal, 36)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(.ultraThinMaterial)
            }
        }
        .animation(.easeInOut(duration: 0.2), value: store.pendingPresenceApproval?.id)
        .sheet(isPresented: Binding(
            get: { store.isUnlocked && store.showLinkMacOnboardingSheet },
            set: { store.showLinkMacOnboardingSheet = $0 }
        )) {
            NavigationStack {
                ScrollView {
                    VStack(spacing: 18) {
                        ZStack {
                            RoundedRectangle(cornerRadius: 20, style: .continuous)
                                .fill(SanctuaryTheme.vaultGold.opacity(0.14))
                                .frame(width: 64, height: 64)
                            Image(systemName: "lock.shield.fill")
                                .font(.system(size: 30, weight: .medium))
                                .foregroundStyle(SanctuaryTheme.vaultGold)
                        }
                        .padding(.top, 8)
                        VStack(spacing: 8) {
                            Text("Link Your Mac (Max Security)")
                                .font(.title2.weight(.semibold))
                                .multilineTextAlignment(.center)
                                .fixedSize(horizontal: false, vertical: true)
                            Text("Pair with Vahren on your Mac so both devices hold the keys together for every new saved chat and vault note.")
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                                .multilineTextAlignment(.center)
                                .fixedSize(horizontal: false, vertical: true)
                                .padding(.horizontal, 8)
                        }
                        if store.isMacBridgeRunning, let service = store.companionServiceName {
                            HStack(spacing: 8) {
                                Image(systemName: "checkmark.circle.fill")
                                    .foregroundStyle(SanctuaryTheme.familySage)
                                Text("Ready on this Wi-Fi as \(service)")
                                    .font(.footnote.weight(.semibold))
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                            .padding(12)
                            .frame(maxWidth: .infinity)
                            .background(SanctuaryTheme.familySage.opacity(0.12), in: RoundedRectangle(cornerRadius: 12, style: .continuous))
                        }
                        VStack(spacing: 12) {
                            Button {
                                store.showLinkMacOnboardingSheet = false
                                showOnboardingMacScanner = true
                            } label: {
                                Label("Scan Mac QR Code", systemImage: "qrcode.viewfinder")
                                    .font(.headline)
                                    .frame(maxWidth: .infinity)
                                    .padding(.vertical, 4)
                            }
                            .buttonStyle(.borderedProminent)
                            .controlSize(.large)
                            .tint(SanctuaryTheme.vaultGold)

                            Button {
                                Task {
                                    store.protectionLevel = .pairedPhone
                                    await store.startMacPresenceBridge()
                                }
                            } label: {
                                Label(
                                    store.isMacBridgeRunning ? "Mac Key Bridge Active" : "Turn On Mac Key Bridge on This Wi-Fi",
                                    systemImage: "iphone.radiowaves.left.and.right"
                                )
                                .font(.subheadline.weight(.semibold))
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 4)
                            }
                            .buttonStyle(.bordered)
                            .controlSize(.large)
                            .tint(SanctuaryTheme.vaultGold)

                            Button("Skip for now (use this iPhone only)") {
                                store.showLinkMacOnboardingSheet = false
                            }
                            .font(.subheadline.weight(.medium))
                            .foregroundStyle(.secondary)
                            .padding(.top, 4)
                        }
                    }
                    .padding(24)
                }
                .navigationTitle("Max Security")
                #if os(iOS)
                .navigationBarTitleDisplayMode(.inline)
                #endif
            }
            .presentationDetents([.large])
        }
        .sheet(isPresented: $showOnboardingMacScanner) {
            UniversalQRScannerSheet(store: store) {
                showOnboardingMacScanner = false
            }
        }
        .task {
            store.radioMonitor.start()
            await store.refreshInitialization()
        }
        .onChange(of: scenePhase) { _, newPhase in
            if newPhase == .background && store.isUnlocked {
                allowCapturedReveal = false
                Task { await store.lock() }
            } else if newPhase == .active {
                Task {
                    if !store.isUnlocked {
                        await store.refreshInitialization()
                    } else {
                        if (store.isMaxSecurityLinked || store.protectionLevel == .pairedPhone)
                            && !store.coldSanctuaryMode
                            && !store.isMacBridgeRunning
                            && store.activeMode == .real {
                            await store.startMacPresenceBridge()
                        }
                        if store.icloudSyncEnabled && !store.coldSanctuaryMode {
                            await store.syncICloudDriveNow(silent: true)
                        }
                    }
                }
            }
        }
        #if os(iOS)
        .onChange(of: isSceneCaptured) { _, captured in
            if !captured {
                allowCapturedReveal = false
            }
        }
        #endif
    }
}
