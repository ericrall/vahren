import Foundation
import Observation
#if canImport(UIKit)
import UIKit
#endif

public enum ProtectionLevel: String, CaseIterable, Identifiable, Sendable {
    case everyday
    case pairedPhone
    case offlinePhone

    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .everyday: return "Everyday"
        case .pairedPhone: return "Paired Phone"
        case .offlinePhone: return "Offline Phone"
        }
    }

    public var summary: String {
        switch self {
        case .everyday:
            return "Encrypted privately on this iPhone with Face ID. Zero cloud and zero extra setup."
        case .pairedPhone:
            return "Acts as a physical approval key for your Mac. Every protected note on Mac waits for 1 tap here."
        case .offlinePhone:
            return "Dedicated Airplane-Mode vault. Blocks all Wi-Fi and sync, alerts if a radio turns on, and moves notes strictly via camera."
        }
    }
}

public struct PendingPresenceApproval: Identifiable, Sendable, Equatable {
    public let id: UUID
    public let slotPrefix: String
    public let requestedAt: Date

    public init(id: UUID = UUID(), slotPrefix: String, requestedAt: Date = Date()) {
        self.id = id
        self.slotPrefix = slotPrefix
        self.requestedAt = requestedAt
    }
}

/// Observable MainActor coordinator powering the Vahren iOS app (encrypted vault, Face ID KEK,
/// Travel Decoy, and zero-dongle Mac Presence Bridge).
@Observable
@MainActor
public final class SanctuaryStore {
    public private(set) var isInitialized = false
    public private(set) var hasPassphrase = false
    public private(set) var isUnlocked = false
    public private(set) var isAuthenticating = false
    public private(set) var activeMode: VaultMode = .real
    public private(set) var journalEntries: [JournalEntry] = []
    public private(set) var chatThreads: [ChatThread] = []
    /// Strictly RAM-only Ephemeral Chat state (never serialized to disk, never synced to iCloud).
    public private(set) var ephemeralMessages: [ChatMessage] = []
    public var ephemeralUseVaultMemory = false
    public var ephemeralPinnedRecordIds: [String] = []
    public static let ephemeralStreamId = "__ephemeral__"
    public private(set) var familyEntries: [JournalEntry] = []
    public var selectedChatTier: ChatInferenceTier = .appleFoundation
    public private(set) var isStreamingChat = false
    public private(set) var streamingChatText = ""
    public private(set) var streamingChatThreadId: String?
    public private(set) var appleFoundationAvailability: AppleFoundationChatEngine.Availability = AppleFoundationChatEngine.checkAvailability()
    public private(set) var homeBoxAIStatus: HomeBoxAIModelsStatus?
    public private(set) var isProbingHomeBoxAI = false
    private var chatStreamTask: Task<Void, Never>?
    private var backgroundICloudSyncTask: Task<Void, Never>?
    private let homeBoxAIClient = HomeBoxLANChatClient()
    public private(set) var syncStatus = SyncStatus()
    public private(set) var isFaceIdEnabled = false
    public private(set) var isMacBridgeRunning = false
    public private(set) var macBridgeURL: String?
    public private(set) var presenceSlotCount = 0
    public private(set) var isMaxSecurityLinked = false
    public private(set) var companionServiceName: String?
    public private(set) var lastMacHeartbeatAt: Date?
    public private(set) var lastApprovalFeedback: String?
    public private(set) var negotiatedPQTransportSummary: String?
    public var keepScreenAwakeOnDesk: Bool = UserDefaults.standard.object(forKey: "vahren.keepScreenAwakeOnDesk") as? Bool ?? true {
        didSet {
            UserDefaults.standard.set(keepScreenAwakeOnDesk, forKey: "vahren.keepScreenAwakeOnDesk")
        }
    }
    public var isMacActivelyConnected: Bool {
        guard isMacBridgeRunning, let last = lastMacHeartbeatAt else { return false }
        return Date().timeIntervalSince(last) <= 12
    }
    private var approvalFeedbackClearTask: Task<Void, Never>?
    private var autoStartBridgeTask: Task<Void, Never>?
    public var showLinkMacOnboardingSheet = false
    /// Assume-Spyware blast-radius defense: requires 1 physical tap on iPhone for each PBEE note
    /// share released to Mac (prevents root spyware on Mac from silently dumping all split notes).
    public var requirePerNoteApproval = true
    public var protectionLevel: ProtectionLevel {
        get {
            if coldSanctuaryMode { return .offlinePhone }
            let stored = UserDefaults.standard.string(forKey: "vahren.protectionLevel")
            if stored == ProtectionLevel.pairedPhone.rawValue { return .pairedPhone }
            return .everyday
        }
        set {
            UserDefaults.standard.set(newValue.rawValue, forKey: "vahren.protectionLevel")
            switch newValue {
            case .everyday:
                coldSanctuaryMode = false
            case .pairedPhone:
                coldSanctuaryMode = false
                requirePerNoteApproval = true
            case .offlinePhone:
                coldSanctuaryMode = true
            }
        }
    }

    /// Cold Phone Mode (dedicated permanently offline device): blocks all network sockets/sync
    /// and warns prominently whenever Wi-Fi, Cellular, or Ethernet is active.
    public var coldSanctuaryMode: Bool {
        didSet {
            UserDefaults.standard.set(coldSanctuaryMode, forKey: "vahren.coldSanctuaryMode")
            if coldSanctuaryMode {
                stopMacPresenceBridge()
                stopLocalDeviceTransfer()
            }
        }
    }
    public let radioMonitor = RadioSafetyMonitor()
    public private(set) var pendingPresenceApproval: PendingPresenceApproval?
    private var pendingApprovalContinuation: CheckedContinuation<PresenceApprovalDecision, Never>?
    private var pendingApprovalTimeoutTask: Task<Void, Never>?
    public var relayURL = ""
    public private(set) var relayHealth: RelayHealthPayload?
    public private(set) var isProbingRelay = false
    public private(set) var isSyncingRelay = false
    public private(set) var activeTransferOffer: LocalTransferOffer?
    public private(set) var transferCompletedBanner: String?
    public private(set) var icloudProbe: ICloudDriveContainerProbe = .unavailable
    public private(set) var icloudSyncEnabled = false
    public private(set) var icloudLastSyncUTC: String?
    public private(set) var cloudBackupKeyMode: CloudBackupKeyMode?
    public private(set) var cloudBackupKeyId: String?
    public private(set) var cloudBackupKeyFingerprint: String?
    public private(set) var isSyncingICloud = false
    public private(set) var lastSplitPersonalHalfCode: String?
    public private(set) var lastICloudSyncReport: ICloudFolderSyncReport?
    private var syncedInnerSeq: UInt64 = 0
    private var syncedInnerHeadHash: [UInt8] = UniformSyncEnvelope.genesisChainHash
    private var pushedEntryFingerprints: [String: Date] = [:]
    public var searchQuery = ""
    public var dismissedSafetyNudge: Bool = UserDefaults.standard.bool(forKey: "vahren.dismissedSafetyNudge") {
        didSet {
            UserDefaults.standard.set(dismissedSafetyNudge, forKey: "vahren.dismissedSafetyNudge")
        }
    }
    public var journey: OnboardingJourney {
        OnboardingJourney(
            isInitialized: isInitialized,
            chatCount: chatThreads.count,
            noteCount: journalEntries.count,
            hasBackup: icloudSyncEnabled || hasPassphrase,
            protectionLevel: protectionLevel,
            isMacBridgeRunning: isMacBridgeRunning,
            isMaxSecurityLinked: isMaxSecurityLinked,
            hasHomeBox: !relayURL.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
            dismissedSafetyNudge: dismissedSafetyNudge
        )
    }
    public var statusMessage: String?
    public var errorMessage: String?

    private let engine: any VaultEngineProtocol
    private let keychain: KeychainKEKStore
    private let cloudKeychain: any CloudKeychainKEKStoring
    private let icloudFolderOverrideURL: URL?
    private let localSupportDirectory: URL?
    private let relayClient: RelaySyncClient
    private let presenceServer: LocalPresenceServer
    private let transferServer = LocalTransferServer()
    private let transferClient = LocalTransferClient()

    public init(
        engine: any VaultEngineProtocol = CryptoKitVaultEngine(),
        keychain: KeychainKEKStore = KeychainKEKStore(),
        relayClient: RelaySyncClient = RelaySyncClient(),
        cloudKeychain: any CloudKeychainKEKStoring = ICloudKeychainKEKStore(),
        icloudFolderOverrideURL: URL? = nil,
        localSupportDirectory: URL? = nil
    ) {
        self.engine = engine
        self.keychain = keychain
        self.relayClient = relayClient
        self.cloudKeychain = cloudKeychain
        self.icloudFolderOverrideURL = icloudFolderOverrideURL
        self.localSupportDirectory = localSupportDirectory
        self.presenceServer = LocalPresenceServer(engine: engine)
        self.coldSanctuaryMode = UserDefaults.standard.bool(forKey: "vahren.coldSanctuaryMode")
        self.isFaceIdEnabled = keychain.isEnabled()
    }

    public var filteredVaultEntries: [JournalEntry] {
        let q = searchQuery.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        guard !q.isEmpty else { return journalEntries }
        return journalEntries.filter { entry in
            entry.title.lowercased().contains(q)
                || entry.body.lowercased().contains(q)
                || entry.tags.contains(where: { $0.lowercased().contains(q) })
        }
    }

    public func refreshInitialization() async {
        isInitialized = await engine.isInitialized()
        hasPassphrase = await engine.hasPassphrase()
        isFaceIdEnabled = keychain.isEnabled()
        if !coldSanctuaryMode {
            await refreshICloudProbe()
        }
    }

    public func refreshICloudProbe() async {
        guard !coldSanctuaryMode else {
            icloudProbe = .unavailable
            return
        }
        icloudProbe = await ICloudDriveFolderSync.probeContainer(
            keychainStore: cloudKeychain,
            overrideFolderURL: icloudFolderOverrideURL
        )
    }

    public func createSanctuary(passphrase: String, enableBiometrics: Bool = false) async {
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }
        do {
            try await engine.createSanctuary(passphrase: passphrase)
            isInitialized = true
            hasPassphrase = true
            isUnlocked = true
            activeMode = .real
            if enableBiometrics {
                let rootKey = try await engine.exportRealRootKey()
                let kc = keychain
                do {
                    try await Task.detached(priority: .userInitiated) {
                        try kc.enableQuickUnlock(rootKey: rootKey)
                    }.value
                    isFaceIdEnabled = true
                } catch {
                    // Vault creation succeeded; surface non-fatal biometric enrollment note cleanly
                    isFaceIdEnabled = keychain.isEnabled()
                }
            }
            await reloadChambers()
            isMaxSecurityLinked = await engine.getPairingAuthKey() != nil
            if !coldSanctuaryMode && !isMaxSecurityLinked {
                showLinkMacOnboardingSheet = true
            }
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    /// 1-tap Face ID / Touch ID first launch: verifies biometrics, creates a CSPRNG 256-bit
    /// encrypted vault with zero password slot on disk, and wraps the root key behind
    /// `.biometryCurrentSet`. Automatically rolls back if Keychain enrollment fails.
    public func createSanctuaryWithBiometrics(authenticator: BiometricAuthenticator = BiometricAuthenticator()) async {
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }

        let verified = await authenticator.authenticate(reason: "Create your private Vahren vault")
        guard verified else {
            errorMessage = "\(authenticator.biometryLabel()) verification was cancelled. Try again or create with a passphrase."
            return
        }

        do {
            let rootKey = try await engine.createSanctuaryWithRandomRoot()
            let kc = keychain
            do {
                try await Task.detached(priority: .userInitiated) {
                    try kc.enableQuickUnlock(rootKey: rootKey)
                }.value
            } catch {
                await engine.rollbackFailedCreation()
                errorMessage = "Could not protect your vault key with \(authenticator.biometryLabel()): \(error.localizedDescription)"
                return
            }
            isInitialized = true
            hasPassphrase = false
            isFaceIdEnabled = true
            isUnlocked = true
            activeMode = .real
            await reloadChambers()
            isMaxSecurityLinked = await engine.getPairingAuthKey() != nil
            if !coldSanctuaryMode && !isMaxSecurityLinked {
                showLinkMacOnboardingSheet = true
            }
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    /// Seals a Backup Passphrase into Header Slot 0 on a Face ID-first vault so the user has
    /// offline recovery, Travel Decoy, and safe Emergency Lockdown.
    public func setInitialBackupPassphrase(_ passphrase: String) async -> Bool {
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }
        do {
            try await engine.setInitialPassphrase(passphrase)
            hasPassphrase = true
            statusMessage = "Backup Passphrase saved. You can now use Travel Decoy and Emergency Lockdown safely."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    public func unlock(passphrase: String) async {
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }
        do {
            try await engine.unlock(passphrase: passphrase)
            activeMode = await engine.activeMode() ?? .real
            hasPassphrase = await engine.hasPassphrase()
            isUnlocked = true
            await reloadChambers()
            let hasPairKey = await engine.getPairingAuthKey() != nil
            isMaxSecurityLinked = (activeMode == .real) && hasPairKey
            ConnectionDiagnosticsLog.shared.record(
                category: "vault",
                level: .info,
                "unlock passphrase mode=\(activeMode.rawValue) max_linked=\(isMaxSecurityLinked) slots=\(presenceSlotCount)"
            )
            if activeMode == .real && (isMaxSecurityLinked || protectionLevel == .pairedPhone) && !coldSanctuaryMode && !isMacBridgeRunning {
                autoStartBridgeTask?.cancel()
                autoStartBridgeTask = Task { [weak self] in
                    guard let self, !Task.isCancelled, self.isUnlocked, self.activeMode == .real, !self.isMacBridgeRunning else { return }
                    await self.startMacPresenceBridge()
                }
            }
            if activeMode == .real && icloudSyncEnabled && !coldSanctuaryMode {
                Task { [weak self] in
                    await self?.syncICloudDriveNow(silent: true)
                }
            }
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func unlockWithBiometrics() async {
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }
        do {
            let kc = keychain
            let rootKey = try await Task.detached(priority: .userInitiated) {
                try kc.unwrapRootKey(reason: "Unlock your private Vahren vault")
            }.value
            try await engine.unlockWithRootKey(rootKey)
            activeMode = .real
            hasPassphrase = await engine.hasPassphrase()
            isUnlocked = true
            await reloadChambers()
            isMaxSecurityLinked = await engine.getPairingAuthKey() != nil
            ConnectionDiagnosticsLog.shared.record(
                category: "vault",
                level: .info,
                "unlock biometrics ok max_linked=\(isMaxSecurityLinked) slots=\(presenceSlotCount)"
            )
            if (isMaxSecurityLinked || protectionLevel == .pairedPhone) && !coldSanctuaryMode && !isMacBridgeRunning {
                autoStartBridgeTask?.cancel()
                autoStartBridgeTask = Task { [weak self] in
                    guard let self, !Task.isCancelled, self.isUnlocked, self.activeMode == .real, !self.isMacBridgeRunning else { return }
                    await self.startMacPresenceBridge()
                }
            }
            if icloudSyncEnabled && !coldSanctuaryMode {
                Task { [weak self] in
                    await self?.syncICloudDriveNow(silent: true)
                }
            }
        } catch {
            isFaceIdEnabled = keychain.isEnabled()
            ConnectionDiagnosticsLog.shared.record(
                category: "vault",
                level: .error,
                "unlock biometrics failed: \(error.localizedDescription)"
            )
            errorMessage = error.localizedDescription
        }
    }

    public func enableBiometrics() async {
        errorMessage = nil
        statusMessage = nil
        do {
            let rootKey = try await engine.exportRealRootKey()
            let kc = keychain
            try await Task.detached(priority: .userInitiated) {
                try kc.enableQuickUnlock(rootKey: rootKey)
            }.value
            isFaceIdEnabled = true
            statusMessage = "Biometric quick-unlock enabled (hardware-gated Keychain)."
        } catch {
            isFaceIdEnabled = keychain.isEnabled()
            errorMessage = error.localizedDescription
        }
    }

    public func disableBiometrics() {
        guard hasPassphrase else {
            errorMessage = VaultEngineError.passphraseRequiredForAction.localizedDescription
            return
        }
        keychain.purgeAll()
        isFaceIdEnabled = false
        statusMessage = "Biometric quick-unlock removed. Passphrase required on next unlock."
    }

    public func lock() async {
        stopMacPresenceBridge()
        stopLocalDeviceTransfer()
        await engine.lock()
        isUnlocked = false
        isFaceIdEnabled = keychain.isEnabled()
        activeMode = .real
        ConnectionDiagnosticsLog.shared.record(
            category: "vault",
            level: .info,
            "vault locked faceIdReady=\(isFaceIdEnabled)"
        )
        isMaxSecurityLinked = false
        companionServiceName = nil
        lastMacHeartbeatAt = nil
        lastApprovalFeedback = nil
        negotiatedPQTransportSummary = nil
        approvalFeedbackClearTask?.cancel()
        approvalFeedbackClearTask = nil
        showLinkMacOnboardingSheet = false
        chatStreamTask?.cancel()
        chatStreamTask = nil
        backgroundICloudSyncTask?.cancel()
        backgroundICloudSyncTask = nil
        isStreamingChat = false
        streamingChatText = ""
        streamingChatThreadId = nil
        journalEntries = []
        chatThreads = []
        ephemeralMessages = []
        ephemeralUseVaultMemory = false
        ephemeralPinnedRecordIds = []
        familyEntries = []
        homeBoxAIStatus = nil
        icloudSyncEnabled = false
        icloudLastSyncUTC = nil
        cloudBackupKeyMode = nil
        cloudBackupKeyId = nil
        cloudBackupKeyFingerprint = nil
        lastSplitPersonalHalfCode = nil
        searchQuery = ""
        errorMessage = nil
    }

    /// Emergency Lockdown: immediately stops the Mac Presence Bridge, deletes the hardware-gated
    /// Keychain KEK (`SecItemDelete`), and locks the vault so only your memorized passphrase opens it.
    /// Refuses to wipe biometrics if no Backup Passphrase has been set yet (prevents permanent self-lockout).
    public func emergencyLockdown() async {
        guard hasPassphrase else {
            errorMessage = VaultEngineError.passphraseRequiredForAction.localizedDescription
            return
        }
        keychain.purgeAll()
        isFaceIdEnabled = false
        await lock()
        statusMessage = "Emergency Lockdown complete. Biometric key wiped."
    }

    public func changePassphrase(current: String, updated: String) async -> Bool {
        errorMessage = nil
        statusMessage = nil
        do {
            try await engine.changePassphrase(current: current, updated: updated)
            statusMessage = "Password updated cleanly."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    public func configureTravelDecoy(realPassphrase: String, decoyPassphrase: String) async -> Bool {
        errorMessage = nil
        statusMessage = nil
        do {
            try await engine.configureTravelDecoy(
                realPassphrase: realPassphrase,
                decoyPassphrase: decoyPassphrase
            )
            statusMessage = "Travel Decoy password saved."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    public func saveQuickEntry(
        in chamber: VaultChamber,
        title: String,
        body: String,
        tags: [String] = []
    ) async {
        let trimmedTitle = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let trimmedBody = body.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedTitle.isEmpty || !trimmedBody.isEmpty else { return }

        let entry = JournalEntry(
            chamber: chamber,
            title: trimmedTitle.isEmpty ? "Untitled Note" : trimmedTitle,
            body: trimmedBody,
            tags: tags
        )
        await saveEntry(entry)
    }

    public func saveEntry(_ entry: JournalEntry) async {
        errorMessage = nil
        do {
            _ = try await engine.saveEntry(entry)
            syncStatus.pendingEncryptedFrames += 1
            await reloadChambers()
            if activeMode == .real && icloudSyncEnabled && !coldSanctuaryMode {
                Task { [weak self] in
                    await self?.syncICloudDriveNow(silent: true)
                }
            }
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func deleteEntry(_ entry: JournalEntry) async {
        errorMessage = nil
        do {
            try await engine.deleteEntry(id: entry.id, in: entry.chamber)
            await reloadChambers()
            if activeMode == .real && icloudSyncEnabled && !coldSanctuaryMode {
                Task { [weak self] in
                    await self?.syncICloudDriveNow(silent: true)
                }
            }
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func reloadChambers() async {
        guard isUnlocked else { return }
        do {
            let allJournal = try await engine.listEntries(in: .myJournal)
            if activeMode == .real {
                journalEntries = allJournal.filter { !ChatThreadCodec.isChatEntry($0) }
                chatThreads = allJournal
                    .compactMap { ChatThreadCodec.fromEntry($0) }
                    .sorted { $0.updatedAt > $1.updatedAt }
                appleFoundationAvailability = AppleFoundationChatEngine.checkAvailability()
            } else {
                journalEntries = allJournal
                chatThreads = []
            }
            familyEntries = try await engine.listEntries(in: .familyFolder)
            presenceSlotCount = await engine.presenceSlotCount()
            if activeMode == .real {
                if let savedRelay = await engine.getRelayURL(), relayURL.isEmpty {
                    relayURL = savedRelay
                }
                let ic = await engine.getICloudSyncConfig()
                icloudSyncEnabled = ic.enabled
                icloudLastSyncUTC = ic.lastSyncUTC
                cloudBackupKeyMode = ic.backupKeyMode
                cloudBackupKeyId = ic.backupKeyId
                cloudBackupKeyFingerprint = ic.backupKeyFingerprint
            } else {
                icloudSyncEnabled = false
                icloudLastSyncUTC = nil
                cloudBackupKeyMode = nil
                cloudBackupKeyId = nil
                cloudBackupKeyFingerprint = nil
            }
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func startMacPresenceBridge(port: UInt16 = 18771) async {
        autoStartBridgeTask?.cancel()
        autoStartBridgeTask = nil
        guard !coldSanctuaryMode else {
            errorMessage = "Blocked in Cold Sanctuary Mode. Keep all radios off and use Optical QR only."
            return
        }
        guard isUnlocked, activeMode == .real else {
            errorMessage = "Unlock your main vault before starting the Mac Presence Key."
            return
        }
        errorMessage = nil
        do {
            let cid = try await engine.getOrCreateCompanionId()
            let serviceName = "Vahren-\(cid)"
            let authKey = await engine.getPairingAuthKey()
            let boundPort = try await presenceServer.start(
                port: port,
                advertiseBonjour: true,
                serviceName: serviceName,
                pairingAuthKey: authKey,
                onSlotChange: { [weak self] in
                    Task { @MainActor [weak self] in
                        await self?.refreshPresenceSlotCount()
                    }
                },
                onMacActivity: { [weak self] _ in
                    Task { @MainActor [weak self] in
                        self?.lastMacHeartbeatAt = Date()
                    }
                },
                onPQNegotiated: { [weak self] alg in
                    Task { @MainActor [weak self] in
                        self?.negotiatedPQTransportSummary = alg.displaySummary
                    }
                },
                approvalHandler: { [weak self] slotHex in
                    await self?.requestPerNoteApproval(slotHex: slotHex) ?? .denied
                }
            )
            let ip = LocalPresenceServer.localWiFiIPv4Address()
            macBridgeURL = "http://\(ip):\(boundPort)"
            companionServiceName = serviceName
            isMaxSecurityLinked = (authKey != nil)
            isMacBridgeRunning = true
            negotiatedPQTransportSummary = HybridPQAlgorithm.bestSupportedOnThisDevice.displaySummary
            await refreshPresenceSlotCount()
        } catch {
            isMacBridgeRunning = false
            macBridgeURL = nil
            errorMessage = "Could not start local Mac Key bridge: \(error.localizedDescription)"
        }
    }

    public func stopMacPresenceBridge() {
        autoStartBridgeTask?.cancel()
        autoStartBridgeTask = nil
        resolvePendingPresenceApproval(.denied)
        presenceServer.stop()
        isMacBridgeRunning = false
        macBridgeURL = nil
        lastMacHeartbeatAt = nil
        negotiatedPQTransportSummary = nil
    }

    public func approvePendingPresenceRequest() {
        #if canImport(UIKit)
        UINotificationFeedbackGenerator().notificationOccurred(.success)
        #endif
        showApprovalFeedback("Released 1 key half to your Mac")
        resolvePendingPresenceApproval(.approved)
    }

    public func denyPendingPresenceRequest() {
        #if canImport(UIKit)
        UINotificationFeedbackGenerator().notificationOccurred(.error)
        #endif
        showApprovalFeedback("Blocked Mac request")
        resolvePendingPresenceApproval(.denied)
    }

    private func showApprovalFeedback(_ message: String) {
        approvalFeedbackClearTask?.cancel()
        lastApprovalFeedback = message
        approvalFeedbackClearTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(2.5))
            if !Task.isCancelled {
                self?.lastApprovalFeedback = nil
            }
        }
    }

    private func requestPerNoteApproval(slotHex: String) async -> PresenceApprovalDecision {
        guard isUnlocked, activeMode == .real else { return .denied }
        if !requirePerNoteApproval {
            return .approved
        }
        // Strict single-flight cap: blocks root spyware on Mac from flooding concurrent requests
        if pendingPresenceApproval != nil {
            return .busy
        }
        #if canImport(UIKit)
        UINotificationFeedbackGenerator().notificationOccurred(.warning)
        #endif
        let prefix = String(slotHex.prefix(8))
        let req = PendingPresenceApproval(slotPrefix: prefix)
        pendingPresenceApproval = req

        return await withCheckedContinuation { continuation in
            pendingApprovalContinuation = continuation
            pendingApprovalTimeoutTask?.cancel()
            pendingApprovalTimeoutTask = Task { @MainActor [weak self] in
                try? await Task.sleep(for: .seconds(25))
                if self?.pendingPresenceApproval?.id == req.id {
                    self?.resolvePendingPresenceApproval(.denied)
                }
            }
        }
    }

    private func resolvePendingPresenceApproval(_ decision: PresenceApprovalDecision) {
        pendingApprovalTimeoutTask?.cancel()
        pendingApprovalTimeoutTask = nil
        pendingPresenceApproval = nil
        if let cont = pendingApprovalContinuation {
            pendingApprovalContinuation = nil
            cont.resume(returning: decision)
        }
    }

    public func refreshPresenceSlotCount() async {
        presenceSlotCount = await engine.presenceSlotCount()
    }

    public func probeConfiguredRelay() async {
        guard !coldSanctuaryMode else {
            errorMessage = "Blocked in Cold Sanctuary Mode. Keep all radios off and use Optical QR only."
            return
        }
        errorMessage = nil
        isProbingRelay = true
        defer { isProbingRelay = false }
        do {
            relayHealth = try await relayClient.checkHealth(baseURL: relayURL)
            if activeMode == .real {
                try? await engine.setRelayURL(relayURL)
            }
        } catch {
            relayHealth = nil
            errorMessage = error.localizedDescription
        }
    }

    /// End-to-end encrypted blind-relay sync with a self-hosted `vahren-node` Home Box using
    /// byte-for-byte wire-compatible 4 KiB-padded `XChaCha20-Poly1305` `UniformSyncFrame`s.
    /// Travel Decoy vaults are structurally barred from syncing.
    public func syncWithHomeBox() async {
        guard !coldSanctuaryMode else {
            errorMessage = "Blocked in Cold Sanctuary Mode. Keep all radios off and use Optical QR only."
            return
        }
        guard isUnlocked, activeMode == .real else {
            errorMessage = "Unlock your main vault to sync with your Home Box."
            return
        }
        let target = relayURL.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !target.isEmpty else {
            errorMessage = "Enter your Home Box address first (e.g. http://192.168.1.50:18770)."
            return
        }
        errorMessage = nil
        statusMessage = nil
        isSyncingRelay = true
        defer { isSyncingRelay = false }

        do {
            let rootKey = try await engine.exportRealRootKey()
            let (syncKey, streamId) = try UniformSyncEnvelope.deriveInnerHearthStream(primaryRoot: rootKey)
            let streamHex = UniformSyncEnvelope.hexString(streamId)

            // 1. Pull and verify all new hash-chained frames from Home Box
            let pulledFrames = try await relayClient.pullFrames(
                baseURL: target,
                streamIdHex: streamHex,
                afterSeq: syncedInnerSeq
            )
            var expectedSeq = syncedInnerSeq + 1
            var expectedPrev = syncedInnerHeadHash
            var pulledCount = 0

            for frame in pulledFrames {
                let delta = try UniformSyncEnvelope.open(
                    frame: frame,
                    syncKey: syncKey,
                    expectedStreamId: streamId,
                    expectedSeq: expectedSeq,
                    expectedPrevHash: expectedPrev
                )
                expectedSeq += 1
                expectedPrev = frame.frameHash
                pulledCount += 1

                switch delta.op {
                case let .upsertEntry(title, body, tags, updatedAt):
                    let date = Date(timeIntervalSince1970: TimeInterval(updatedAt))
                    let merged = JournalEntry(
                        id: delta.recordId,
                        chamber: .myJournal,
                        title: title,
                        body: body,
                        tags: tags,
                        createdAt: date,
                        updatedAt: date
                    )
                    _ = try await engine.saveEntry(merged)
                    pushedEntryFingerprints[delta.recordId] = date
                case .softDelete:
                    try await engine.deleteEntry(id: delta.recordId, in: .myJournal)
                    pushedEntryFingerprints.removeValue(forKey: delta.recordId)
                }
            }
            syncedInnerSeq = expectedSeq - 1
            syncedInnerHeadHash = expectedPrev

            // 2. Push unsynced local notes as chained 4 KiB encrypted frames
            let localEntries = try await engine.listEntries(in: .myJournal)
            var pushedCount = 0
            for entry in localEntries {
                if pushedEntryFingerprints[entry.id] == entry.updatedAt {
                    continue
                }
                let nextSeq = syncedInnerSeq + 1
                let delta = SyncDeltaPayload(
                    deviceId: "vahren-ios",
                    recordId: entry.id,
                    lamportTs: nextSeq,
                    baseRevHash: nil,
                    op: .upsertEntry(
                        title: entry.title,
                        body: entry.body,
                        tags: entry.tags,
                        updatedAt: UInt64(max(0, Int64(entry.updatedAt.timeIntervalSince1970)))
                    )
                )
                let frame = try UniformSyncEnvelope.seal(
                    delta: delta,
                    syncKey: syncKey,
                    streamId: streamId,
                    seq: nextSeq,
                    prevFrameHash: syncedInnerHeadHash
                )
                _ = try await relayClient.pushFrame(baseURL: target, streamIdHex: streamHex, frame: frame)
                syncedInnerSeq = nextSeq
                syncedInnerHeadHash = frame.frameHash
                pushedEntryFingerprints[entry.id] = entry.updatedAt
                pushedCount += 1
            }

            syncStatus.lastSyncedAt = Date()
            syncStatus.pendingEncryptedFrames = 0
            try? await engine.setRelayURL(target)
            relayHealth = try? await relayClient.checkHealth(baseURL: target)
            await reloadChambers()
            statusMessage = "Encrypted sync complete (pulled \(pulledCount), pushed \(pushedCount))."
        } catch {
            errorMessage = "Home Box sync failed: \(error.localizedDescription)"
        }
    }

    // MARK: - Transferability (Encrypted Backup File, Live Local QR Transfer, 24-Word Home Box Restore)

    /// Exports an encrypted `.vahren-backup` (`VHRNBK01`) of the Real vault (Travel Decoy excluded).
    public func exportEncryptedBackupData(passphrase: String) async throws -> Data {
        guard isUnlocked, activeMode == .real else {
            throw VaultEngineError.decoyRestricted
        }
        let rootKey = try await engine.exportRealRootKey()
        let entries = try await engine.listEntries(in: .myJournal)
        let savedRelay = await engine.getRelayURL() ?? (relayURL.isEmpty ? nil : relayURL)
        let bundle = TransferredVaultBundle(
            primaryRoot: rootKey,
            relayURL: savedRelay,
            entries: entries
        )
        return try EncryptedBackupArchive.seal(bundle: bundle, passphrase: passphrase)
    }

    /// Seals 1 single Real-vault note under `primary_root` (`VHRNNT01`) for instant zero-radio
    /// `Cold iPhone <-> Mac` optical QR transfer (zero extra password prompt).
    public func exportSingleNoteOpticalData(_ entry: JournalEntry) async throws -> Data {
        guard isUnlocked, activeMode == .real else {
            throw VaultEngineError.decoyRestricted
        }
        let rootKey = try await engine.exportRealRootKey()
        return try OpticalNoteEnvelope.seal(entry: entry, primaryRoot: rootKey)
    }

    /// Decrypts and saves 1 incoming single-note optical QR (`VHRNNT01`) authenticated under this
    /// vault's `primary_root` (zero Wi-Fi, Bluetooth, or USB).
    @discardableResult
    public func importSingleNoteOpticalData(_ data: Data) async throws -> JournalEntry {
        guard isUnlocked, activeMode == .real else {
            throw VaultEngineError.decoyRestricted
        }
        let rootKey = try await engine.exportRealRootKey()
        let entry = try OpticalNoteEnvelope.open(data: data, primaryRoot: rootKey)
        _ = try await engine.saveEntry(entry)
        await reloadChambers()
        statusMessage = "Imported \"\(entry.title)\" via zero-radio optical QR."
        return entry
    }

    /// Imports an encrypted `.vahren-backup` file, preserving its `primary_root` + Home Box URL
    /// so ongoing sync works immediately on the new iPhone.
    public func importEncryptedBackupData(
        _ data: Data,
        passphrase: String,
        enableBiometrics: Bool = true
    ) async -> Bool {
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }
        do {
            let bundle = try EncryptedBackupArchive.open(data: data, passphrase: passphrase)
            let rootKey = try bundle.decodedPrimaryRoot()
            let entries = bundle.entries.map { $0.toJournalEntry() }
            try await engine.importVault(
                rootKey: rootKey,
                entries: entries,
                relayURL: bundle.relayURL,
                passphrase: passphrase
            )
            await finalizeImportedVault(
                rootKey: rootKey,
                importedRelayURL: bundle.relayURL,
                hasPassphrase: true,
                enableBiometrics: enableBiometrics
            )
            statusMessage = "Imported \(entries.count) encrypted notes cleanly."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    /// Starts a single-use 120-second local Wi-Fi transfer offer (QR code + copyable URI) to move
    /// or link this Real vault onto a new iPhone or Mac.
    public func startLocalDeviceTransfer() async {
        guard !coldSanctuaryMode else {
            errorMessage = "Blocked in Cold Sanctuary Mode. Use Optical Air-Gap QR instead of local Wi-Fi."
            return
        }
        guard isUnlocked, activeMode == .real else {
            errorMessage = "Unlock your main vault before starting a device transfer."
            return
        }
        errorMessage = nil
        transferCompletedBanner = nil
        do {
            let rootKey = try await engine.exportRealRootKey()
            let entries = try await engine.listEntries(in: .myJournal)
            let savedRelay = await engine.getRelayURL() ?? (relayURL.isEmpty ? nil : relayURL)
            let bundle = TransferredVaultBundle(
                primaryRoot: rootKey,
                relayURL: savedRelay,
                entries: entries
            )
            activeTransferOffer = try await transferServer.start(bundle: bundle, ttlSeconds: 120) { [weak self] in
                Task { @MainActor [weak self] in
                    self?.activeTransferOffer = nil
                    self?.transferCompletedBanner = "Transfer complete. The new device now shares your encrypted vault root."
                }
            }
        } catch {
            activeTransferOffer = nil
            errorMessage = "Could not start local device transfer: \(error.localizedDescription)"
        }
    }

    public func stopLocalDeviceTransfer() {
        transferServer.stop()
        activeTransferOffer = nil
    }

    /// Claims a single-use local Wi-Fi transfer from an existing iPhone or Mac `Vahren.app`.
    /// Automatically upgrades `vahren://pair-max?...` QR codes into full Max Security 2-of-2 linking.
    public func claimLocalDeviceTransfer(uri: String, enableBiometrics: Bool = true) async -> Bool {
        if LocalTransferClient.isPairMaxURI(uri) {
            return await claimMaxSecurityMacLink(uri: uri, enableBiometrics: enableBiometrics)
        }
        guard !coldSanctuaryMode else {
            errorMessage = "Blocked in Cold Sanctuary Mode. Use Optical Air-Gap QR instead of local Wi-Fi."
            return false
        }
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }
        do {
            let bundle = try await transferClient.claim(uriString: uri)
            let rootKey = try bundle.decodedPrimaryRoot()
            let entries = bundle.entries.map { $0.toJournalEntry() }
            if let secondaryRoot = bundle.decodedSecondaryRoot() {
                try await engine.importVaultWithRoots(
                    primaryRoot: rootKey,
                    secondaryRoot: secondaryRoot,
                    entries: entries,
                    relayURL: bundle.relayURL,
                    passphrase: nil
                )
            } else {
                try await engine.importVault(
                    rootKey: rootKey,
                    entries: entries,
                    relayURL: bundle.relayURL,
                    passphrase: nil
                )
            }
            await finalizeImportedVault(
                rootKey: rootKey,
                importedRelayURL: bundle.relayURL,
                hasPassphrase: await engine.hasPassphrase(),
                enableBiometrics: enableBiometrics
            )
            statusMessage = "Linked vault cleanly (\(entries.count) notes transferred)."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    /// Unified 1-scan Max Security Mac link (`vahren://pair-max?...`):
    /// starts the local presence listener first so Mac receives iPhone's live LAN endpoint,
    /// claims the encrypted vault + 32-byte keyed-BLAKE3 pairing secret, seals the vault behind
    /// biometrics, and activates authenticated 2-of-2 Mac Key presence in one atomic flow.
    public func claimMaxSecurityMacLink(
        uri: String,
        enableBiometrics: Bool = true,
        bridgePort: UInt16 = 18771,
        overrideHost: String? = nil
    ) async -> Bool {
        guard !coldSanctuaryMode else {
            errorMessage = "Blocked in Cold Sanctuary Mode. Use Optical Air-Gap QR instead of local Wi-Fi."
            return false
        }
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }

        do {
            let existingCid = await engine.currentCompanionId()
            let cid = existingCid ?? String(UUID().uuidString.replacingOccurrences(of: "-", with: "").prefix(12)).lowercased()
            let serviceName = "Vahren-\(cid)"

            // Start presence listener first so we can send Mac our exact bound port and Wi-Fi IP
            ConnectionDiagnosticsLog.shared.record(
                category: "pairing",
                level: .info,
                "pair-max start service=\(serviceName) requested_port=\(bridgePort)"
            )
            let boundPort = try await presenceServer.start(
                port: bridgePort,
                advertiseBonjour: true,
                serviceName: serviceName,
                pairingAuthKey: nil,
                onSlotChange: { [weak self] in
                    Task { @MainActor [weak self] in
                        await self?.refreshPresenceSlotCount()
                    }
                },
                onMacActivity: { [weak self] _ in
                    Task { @MainActor [weak self] in
                        self?.lastMacHeartbeatAt = Date()
                    }
                },
                approvalHandler: { [weak self] slotHex in
                    await self?.requestPerNoteApproval(slotHex: slotHex) ?? .denied
                }
            )
            let host = overrideHost ?? LocalPresenceServer.localWiFiIPv4Address()
            let presenceURL = "http://\(host):\(boundPort)"
            ConnectionDiagnosticsLog.shared.record(
                category: "pairing",
                level: .info,
                "pair-max bridge_listening url=\(presenceURL)"
            )

            let bundle: TransferredVaultBundle
            do {
                bundle = try await transferClient.claim(
                    uriString: uri,
                    companionId: cid,
                    companionName: serviceName,
                    presenceURL: presenceURL
                )
            } catch {
                ConnectionDiagnosticsLog.shared.record(
                    category: "pairing",
                    level: .error,
                    "pair-max claim failed: \(error.localizedDescription)"
                )
                presenceServer.stop()
                throw error
            }

            let rootKey = try bundle.decodedPrimaryRoot()
            let entries = bundle.entries.map { $0.toJournalEntry() }
            if let secondaryRoot = bundle.decodedSecondaryRoot() {
                try await engine.importVaultWithRoots(
                    primaryRoot: rootKey,
                    secondaryRoot: secondaryRoot,
                    entries: entries,
                    relayURL: bundle.relayURL,
                    passphrase: nil
                )
            } else {
                try await engine.importVault(
                    rootKey: rootKey,
                    entries: entries,
                    relayURL: bundle.relayURL,
                    passphrase: nil
                )
            }

            let authKey = bundle.decodedPairingAuthKey()
            try await engine.setCompanionId(cid)
            try await engine.setPairingAuthKey(authKey)
            presenceServer.updatePairingAuthKey(authKey)

            await finalizeImportedVault(
                rootKey: rootKey,
                importedRelayURL: bundle.relayURL,
                hasPassphrase: await engine.hasPassphrase(),
                enableBiometrics: enableBiometrics
            )
            protectionLevel = .pairedPhone
            requirePerNoteApproval = true
            companionServiceName = serviceName
            macBridgeURL = presenceURL
            isMacBridgeRunning = true
            isMaxSecurityLinked = (authKey != nil)
            showLinkMacOnboardingSheet = false
            await refreshPresenceSlotCount()
            ConnectionDiagnosticsLog.shared.record(
                category: "pairing",
                level: .info,
                "pair-max complete service=\(serviceName) url=\(presenceURL) slots=\(presenceSlotCount) faceId=\(isFaceIdEnabled)"
            )
            statusMessage = "Max Security Active · Linked to Your Mac"
            return true
        } catch {
            ConnectionDiagnosticsLog.shared.record(
                category: "pairing",
                level: .error,
                "pair-max error: \(error.localizedDescription)"
            )
            errorMessage = error.localizedDescription
            return false
        }
    }

    /// Generates a fresh 24-word checksummed Recovery Key, uploads an opaque `VHRNRC01` root
    /// capsule to the user's Home Box (`vahren-node`), and syncs all notes so a lost phone can
    /// be recovered cleanly without the old device.
    public func createHomeBoxRecoveryKey() async throws -> [String] {
        guard !coldSanctuaryMode else {
            throw VaultTransferError.transferRejected("Blocked in Cold Sanctuary Mode. Keep radios off and use Optical QR.")
        }
        guard isUnlocked, activeMode == .real else {
            throw VaultEngineError.decoyRestricted
        }
        let target = relayURL.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !target.isEmpty else {
            throw RelayClientError.invalidURL
        }
        let rootKey = try await engine.exportRealRootKey()
        let (words, entropy23) = HomeBoxRecoveryCapsule.generate24Words()
        let (capsuleIdHex, blob) = try HomeBoxRecoveryCapsule.sealCapsule(rootKey: rootKey, entropy23: entropy23)
        _ = try await relayClient.putBackup(baseURL: target, backupIdHex: capsuleIdHex, blob: blob)
        try? await engine.setRelayURL(target)
        await syncWithHomeBox()
        statusMessage = "24-word Home Box Recovery Key saved and synced."
        return words
    }

    /// Disaster restore onto a brand-new iPhone strictly from a 24-word Recovery Key and
    /// the user's own `vahren-node` Home Box address (zero old phone required).
    public func restoreFromHomeBox(
        wordsInput: String,
        relayURL rawRelayURL: String,
        enableBiometrics: Bool = true
    ) async -> Bool {
        guard !coldSanctuaryMode else {
            errorMessage = "Blocked in Cold Sanctuary Mode. Turn off Cold Phone Mode or restore via Optical Air-Gap QR."
            return false
        }
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }
        do {
            let target = try RelaySyncClient.normalizedBaseURL(rawRelayURL).absoluteString
            let entropy23 = try HomeBoxRecoveryCapsule.parse24Words(wordsInput)
            let (_, capsuleIdHex) = HomeBoxRecoveryCapsule.deriveCapsuleKeys(entropy23: entropy23)
            let blob = try await relayClient.getBackup(baseURL: target, backupIdHex: capsuleIdHex)
            let rootKey = try HomeBoxRecoveryCapsule.openCapsule(blob: blob, entropy23: entropy23)

            let (syncKey, streamId) = try UniformSyncEnvelope.deriveInnerHearthStream(primaryRoot: rootKey)
            let streamHex = UniformSyncEnvelope.hexString(streamId)
            let frames = try await relayClient.pullFrames(baseURL: target, streamIdHex: streamHex, afterSeq: 0)

            var expectedSeq: UInt64 = 1
            var expectedPrev = UniformSyncEnvelope.genesisChainHash
            var restoredById: [String: JournalEntry] = [:]
            for frame in frames {
                let delta = try UniformSyncEnvelope.open(
                    frame: frame,
                    syncKey: syncKey,
                    expectedStreamId: streamId,
                    expectedSeq: expectedSeq,
                    expectedPrevHash: expectedPrev
                )
                expectedSeq += 1
                expectedPrev = frame.frameHash
                switch delta.op {
                case let .upsertEntry(title, body, tags, updatedAt):
                    let date = Date(timeIntervalSince1970: TimeInterval(updatedAt))
                    restoredById[delta.recordId] = JournalEntry(
                        id: delta.recordId,
                        chamber: .myJournal,
                        title: title,
                        body: body,
                        tags: tags,
                        createdAt: date,
                        updatedAt: date
                    )
                case .softDelete:
                    restoredById.removeValue(forKey: delta.recordId)
                }
            }

            let entries = restoredById.values.sorted { $0.updatedAt > $1.updatedAt }
            try await engine.importVault(
                rootKey: rootKey,
                entries: entries,
                relayURL: target,
                passphrase: nil
            )
            syncedInnerSeq = expectedSeq - 1
            syncedInnerHeadHash = expectedPrev
            pushedEntryFingerprints = Dictionary(uniqueKeysWithValues: entries.map { ($0.id, $0.updatedAt) })

            await finalizeImportedVault(
                rootKey: rootKey,
                importedRelayURL: target,
                hasPassphrase: await engine.hasPassphrase(),
                enableBiometrics: enableBiometrics
            )
            statusMessage = "Restored \(entries.count) encrypted notes from your Home Box."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    private func finalizeImportedVault(
        rootKey: Data,
        importedRelayURL: String?,
        hasPassphrase: Bool,
        enableBiometrics: Bool
    ) async {
        isInitialized = true
        self.hasPassphrase = hasPassphrase
        isUnlocked = true
        activeMode = .real
        if let importedRelayURL, !importedRelayURL.isEmpty {
            relayURL = importedRelayURL
        }
        if enableBiometrics {
            let kc = keychain
            do {
                try await Task.detached(priority: .userInitiated) {
                    try kc.enableQuickUnlock(rootKey: rootKey)
                }.value
                isFaceIdEnabled = true
            } catch {
                ConnectionDiagnosticsLog.shared.record(
                    category: "keychain",
                    level: .warn,
                    "finalizeImportedVault enableQuickUnlock skipped/failed: \(error.localizedDescription)"
                )
                isFaceIdEnabled = keychain.isEnabled()
            }
        }
        await reloadChambers()
    }

    public func diagnosticEventsSnapshot() -> [ConnectionDiagnosticEvent] {
        ConnectionDiagnosticsLog.shared.snapshot()
    }

    public func clearDiagnostics() {
        ConnectionDiagnosticsLog.shared.clear()
    }

    public func copyableDiagnosticsReport() -> String {
        ConnectionDiagnosticsLog.shared.formattedReport(headerMetadata: [
            "initialized": "\(isInitialized)",
            "unlocked": "\(isUnlocked)",
            "has_passphrase": "\(hasPassphrase)",
            "face_id_enabled": "\(isFaceIdEnabled)",
            "protection_level": protectionLevel.rawValue,
            "max_security_linked": "\(isMaxSecurityLinked)",
            "mac_bridge_running": "\(isMacBridgeRunning)",
            "mac_bridge_url": macBridgeURL ?? "none",
            "companion_service": companionServiceName ?? "none",
            "held_pbee_slots": "\(presenceSlotCount)",
        ])
    }

    // MARK: - Shared Native iCloud Drive Container (Mac <-> iPhone E2EE Sync + Backup Key)

    /// Mode A (Default): Enables shared `iCloud Drive / Vahren` E2EE sync + Apple iCloud Keychain
    /// E2EE Backup Key (`VHRNICBK1`) so Mac and iPhone share encrypted notes seamlessly.
    /// Structurally barred in Travel Decoy and Offline Phone modes.
    @discardableResult
    public func enableICloudDriveSyncWithKeychain() async -> Bool {
        guard !coldSanctuaryMode else {
            errorMessage = ICloudFolderSyncError.offlineModeForbidden.localizedDescription
            return false
        }
        guard isUnlocked, activeMode == .real else {
            errorMessage = ICloudFolderSyncError.decoyForbidden.localizedDescription
            return false
        }
        errorMessage = nil
        statusMessage = nil
        isSyncingICloud = true
        defer { isSyncingICloud = false }

        do {
            guard let folderURL = await ICloudDriveFolderSync.resolveContainerDocumentsURL(
                overrideFolderURL: icloudFolderOverrideURL
            ) else {
                throw ICloudFolderSyncError.icloudDriveUnavailable
            }
            let primaryRoot = try await engine.exportRealRootKey()
            let secondaryRoot = try await engine.exportRealSecondaryRootKey()
            var ic = await engine.getICloudSyncConfig()
            let oldKeyId = ic.backupKeyId

            let (env, kek32) = try CloudBackupKeyService.sealKeychainBackupKey(
                primaryRoot: primaryRoot,
                secondaryRoot: secondaryRoot
            )
            try await cloudKeychain.storeKEK(
                keyId: env.keyId,
                kek32: kek32,
                reason: "Save your Vahren Backup Key to Apple iCloud Keychain"
            )

            ic.enabled = true
            ic.backupKeyMode = .icloudKeychainE2ee
            ic.backupKeyId = env.keyId
            ic.backupKeyFingerprint = env.vaultFingerprint
            try await engine.saveICloudSyncConfig(ic)

            let nowUTC = CloudBackupKeyService.iso8601UTC(Date())
            do {
                try ICloudDriveFolderSync.ensureFolderLayout(folderURL)
                try CloudBackupKeyService.writeEnvelopeAndTrustCard(
                    in: folderURL,
                    envelope: env,
                    lastVerifiedUTC: nowUTC
                )
            } catch {
                cloudKeychain.deleteKEK(keyId: env.keyId)
                throw error
            }
            if let oldKeyId, oldKeyId != env.keyId {
                cloudKeychain.deleteKEK(keyId: oldKeyId)
            }
            lastSplitPersonalHalfCode = nil

            let report = try await runICloudDriveSyncPass(folderURL: folderURL)
            await reloadChambers()
            await refreshICloudProbe()
            statusMessage = "iCloud Drive sync & Backup Key active (pushed \(report.pushedInnerFrames + report.pushedFamilyFrames), pulled \(report.pulledInnerFrames + report.pulledFamilyFrames))."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    /// Mode B (Zero Apple Keychain Dependency): Enables shared `iCloud Drive / Vahren` E2EE sync
    /// protected by a 2-of-2 Split Backup Key (`VHRN-K2-...`). Purges any prior Apple iCloud Keychain
    /// wrapping key so Apple holds zero unlock keys.
    public func enableICloudDriveSyncWithSplitKey() async -> String? {
        guard !coldSanctuaryMode else {
            errorMessage = ICloudFolderSyncError.offlineModeForbidden.localizedDescription
            return nil
        }
        guard isUnlocked, activeMode == .real else {
            errorMessage = ICloudFolderSyncError.decoyForbidden.localizedDescription
            return nil
        }
        errorMessage = nil
        statusMessage = nil
        isSyncingICloud = true
        defer { isSyncingICloud = false }

        do {
            guard let folderURL = await ICloudDriveFolderSync.resolveContainerDocumentsURL(
                overrideFolderURL: icloudFolderOverrideURL
            ) else {
                throw ICloudFolderSyncError.icloudDriveUnavailable
            }
            let primaryRoot = try await engine.exportRealRootKey()
            let secondaryRoot = try await engine.exportRealSecondaryRootKey()
            var ic = await engine.getICloudSyncConfig()
            let oldKeyId = ic.backupKeyId

            let (env, code) = try CloudBackupKeyService.sealSplitBackupKey(
                primaryRoot: primaryRoot,
                secondaryRoot: secondaryRoot
            )
            ic.enabled = true
            ic.backupKeyMode = .split2Of2ZeroApple
            ic.backupKeyId = env.keyId
            ic.backupKeyFingerprint = env.vaultFingerprint
            try await engine.saveICloudSyncConfig(ic)

            let nowUTC = CloudBackupKeyService.iso8601UTC(Date())
            try ICloudDriveFolderSync.ensureFolderLayout(folderURL)
            try CloudBackupKeyService.writeEnvelopeAndTrustCard(
                in: folderURL,
                envelope: env,
                lastVerifiedUTC: nowUTC
            )
            if let oldKeyId {
                cloudKeychain.deleteKEK(keyId: oldKeyId)
            }
            lastSplitPersonalHalfCode = code

            _ = try await runICloudDriveSyncPass(folderURL: folderURL)
            await reloadChambers()
            await refreshICloudProbe()
            statusMessage = "2-of-2 Split Backup Key active. Save your VHRN-K2 code outside iCloud Drive."
            return code
        } catch {
            errorMessage = error.localizedDescription
            return nil
        }
    }

    /// Runs a bidirectional encrypted frame sync pass against the shared `iCloud Drive / Vahren`
    /// container for both My Vault and Shared Folder.
    public func syncICloudDriveNow(silent: Bool = false) async {
        guard !coldSanctuaryMode else {
            if !silent { errorMessage = ICloudFolderSyncError.offlineModeForbidden.localizedDescription }
            return
        }
        guard isUnlocked, activeMode == .real else {
            if !silent { errorMessage = ICloudFolderSyncError.decoyForbidden.localizedDescription }
            return
        }
        guard icloudSyncEnabled else { return }
        if !silent, let pending = backgroundICloudSyncTask {
            await pending.value
        }
        if isSyncingICloud { return }

        if !silent {
            errorMessage = nil
            statusMessage = nil
        }
        isSyncingICloud = true
        defer { isSyncingICloud = false }

        do {
            guard let folderURL = await ICloudDriveFolderSync.resolveContainerDocumentsURL(
                overrideFolderURL: icloudFolderOverrideURL
            ) else {
                throw ICloudFolderSyncError.icloudDriveUnavailable
            }
            let report = try await runICloudDriveSyncPass(folderURL: folderURL)
            await reloadChambers()
            if !silent {
                let pulled = report.pulledInnerFrames + report.pulledFamilyFrames
                let pushed = report.pushedInnerFrames + report.pushedFamilyFrames
                if pulled > 0 || pushed > 0 {
                    statusMessage = "iCloud Drive synced (pulled \(pulled), pushed \(pushed))."
                } else {
                    statusMessage = "iCloud Drive up to date."
                }
            }
        } catch {
            if !silent {
                errorMessage = error.localizedDescription
            }
        }
    }

    public func disableICloudDriveSync() async {
        guard isUnlocked, activeMode == .real else { return }
        errorMessage = nil
        do {
            var ic = await engine.getICloudSyncConfig()
            ic.enabled = false
            try await engine.saveICloudSyncConfig(ic)
            icloudSyncEnabled = false
            statusMessage = "iCloud Drive sync turned off on this iPhone. Your local notes remain intact."
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func revokeICloudBackupKey() async -> Bool {
        guard isUnlocked, activeMode == .real else {
            errorMessage = ICloudFolderSyncError.decoyForbidden.localizedDescription
            return false
        }
        guard hasPassphrase else {
            errorMessage = "Add a Backup Passphrase before removing your iCloud Backup Key so you cannot lose access."
            return false
        }
        errorMessage = nil
        do {
            var ic = await engine.getICloudSyncConfig()
            if let oldId = ic.backupKeyId {
                cloudKeychain.deleteKEK(keyId: oldId)
            }
            if let folderURL = await ICloudDriveFolderSync.resolveContainerDocumentsURL(
                overrideFolderURL: icloudFolderOverrideURL
            ) {
                CloudBackupKeyService.removeEnvelopeAndTrustCard(in: folderURL)
            }
            ic.backupKeyMode = nil
            ic.backupKeyId = nil
            ic.backupKeyFingerprint = nil
            try await engine.saveICloudSyncConfig(ic)
            lastSplitPersonalHalfCode = nil
            await reloadChambers()
            await refreshICloudProbe()
            statusMessage = "iCloud Backup Key removed from iCloud Keychain and iCloud Drive."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    /// 1-tap Welcome/Lock restore using Apple iCloud Keychain E2EE (`Vahren-Backup-Key.vahren-key`),
    /// unwrapping `(primaryRoot, secondaryRoot)` from Mac/iCloud and immediately pulling all synced
    /// `.vframe` notes across both chambers.
    @discardableResult
    public func restoreFromICloudKeychain(enableBiometrics: Bool = true) async -> Bool {
        await restoreFromICloudInner(personalHalfCode: nil, enableBiometrics: enableBiometrics)
    }

    /// Welcome/Lock restore using a 2-of-2 Split Backup Key (`VHRN-K2-...`) paired with the Cloud Half
    /// inside `Vahren-Backup-Key.vahren-key` (zero Apple Keychain dependency).
    @discardableResult
    public func restoreFromICloudSplitKey(
        personalHalfCode: String,
        enableBiometrics: Bool = true
    ) async -> Bool {
        await restoreFromICloudInner(personalHalfCode: personalHalfCode, enableBiometrics: enableBiometrics)
    }

    private func restoreFromICloudInner(
        personalHalfCode: String?,
        enableBiometrics: Bool
    ) async -> Bool {
        guard !coldSanctuaryMode else {
            errorMessage = ICloudFolderSyncError.offlineModeForbidden.localizedDescription
            return false
        }
        errorMessage = nil
        statusMessage = nil
        isAuthenticating = true
        defer { isAuthenticating = false }

        do {
            guard let folderURL = await ICloudDriveFolderSync.resolveContainerDocumentsURL(
                overrideFolderURL: icloudFolderOverrideURL
            ) else {
                throw ICloudFolderSyncError.icloudDriveUnavailable
            }
            guard let env = try CloudBackupKeyService.readEnvelope(in: folderURL) else {
                throw CloudBackupKeyError.corruptEnvelope("No Vahren-Backup-Key.vahren-key found in iCloud Drive / Vahren.")
            }

            // 1. Authenticate & unwrap BOTH 32B roots FIRST before mutating local disk!
            let roots: (primaryRoot: Data, secondaryRoot: Data)
            switch env.mode {
            case .icloudKeychainE2ee:
                let kek = try await cloudKeychain.readKEK(
                    keyId: env.keyId,
                    reason: "Unlock your Vahren iCloud Backup Key"
                )
                roots = try CloudBackupKeyService.openKeychainBackupKey(envelope: env, kek32: kek)
            case .split2Of2ZeroApple:
                let trimmed = personalHalfCode?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
                guard !trimmed.isEmpty else {
                    throw CloudBackupKeyError.invalidSplitCode(
                        "Enter your saved VHRN-K2-... Personal Half code to unlock this 2-of-2 Split Backup Key."
                    )
                }
                roots = try CloudBackupKeyService.openSplitBackupKey(envelope: env, personalHalfCode: trimmed)
            }

            // 2. If vault already exists locally on this iPhone with matching root, just unlock;
            //    otherwise initialize the local encrypted vault with the verified roots from Mac/iCloud.
            if await engine.isInitialized() {
                do {
                    try await engine.unlockWithRootKey(roots.primaryRoot)
                } catch {
                    try await engine.importVaultWithRoots(
                        primaryRoot: roots.primaryRoot,
                        secondaryRoot: roots.secondaryRoot,
                        entries: [],
                        relayURL: nil,
                        passphrase: nil
                    )
                }
            } else {
                try await engine.importVaultWithRoots(
                    primaryRoot: roots.primaryRoot,
                    secondaryRoot: roots.secondaryRoot,
                    entries: [],
                    relayURL: nil,
                    passphrase: nil
                )
            }

            var ic = await engine.getICloudSyncConfig()
            ic.enabled = true
            ic.backupKeyMode = env.mode
            ic.backupKeyId = env.keyId
            ic.backupKeyFingerprint = env.vaultFingerprint
            try await engine.saveICloudSyncConfig(ic)

            // 3. Immediately pull all encrypted `.vframe` notes across both chambers from iCloud Drive
            let report = try await runICloudDriveSyncPass(folderURL: folderURL)

            await finalizeImportedVault(
                rootKey: roots.primaryRoot,
                importedRelayURL: nil,
                hasPassphrase: await engine.hasPassphrase(),
                enableBiometrics: enableBiometrics
            )
            await refreshICloudProbe()
            let totalNotes = journalEntries.count + familyEntries.count
            statusMessage = "Restored & synced \(totalNotes) encrypted note\(totalNotes == 1 ? "" : "s") from iCloud Drive (pulled \(report.pulledInnerFrames + report.pulledFamilyFrames) frame\(report.pulledInnerFrames + report.pulledFamilyFrames == 1 ? "" : "s"))."
            return true
        } catch {
            errorMessage = error.localizedDescription
            return false
        }
    }

    private func runICloudDriveSyncPass(folderURL: URL) async throws -> ICloudFolderSyncReport {
        let primaryRoot = try await engine.exportRealRootKey()
        let secondaryRoot = try await engine.exportRealSecondaryRootKey()
        let (ihKey, ihStream) = try UniformSyncEnvelope.deriveInnerHearthStream(primaryRoot: primaryRoot)
        let (feKey, feStream) = try UniformSyncEnvelope.deriveFamilyEstateStream(estateRoot: secondaryRoot)
        let deviceId = try ICloudDriveFolderSync.ensureLocalDeviceId(
            primaryRoot: primaryRoot,
            localSupportDirectory: localSupportDirectory
        )

        var ic = await engine.getICloudSyncConfig()
        var cursors = ic.deviceCursors
        let localJournal = try await engine.listEntries(in: .myJournal)
        let localFamily = try await engine.listEntries(in: .familyFolder)

        let ihOutcome = try ICloudDriveFolderSync.syncChamberFolder(
            folderURL: folderURL,
            deviceId: deviceId,
            chamber: .myJournal,
            syncKey: ihKey,
            baseStreamId: ihStream,
            localActive: localJournal,
            localTrashed: ic.trashedEntryIds,
            deviceCursors: &cursors
        )
        let feOutcome = try ICloudDriveFolderSync.syncChamberFolder(
            folderURL: folderURL,
            deviceId: deviceId,
            chamber: .familyFolder,
            syncKey: feKey,
            baseStreamId: feStream,
            localActive: localFamily,
            localTrashed: ic.trashedEntryIds,
            deviceCursors: &cursors
        )

        for entry in ihOutcome.updatedEntries {
            try await engine.saveSyncedEntry(entry)
        }
        for delId in ihOutcome.deletedIds {
            try await engine.deleteSyncedEntry(id: delId, in: .myJournal)
        }
        for entry in feOutcome.updatedEntries {
            try await engine.saveSyncedEntry(entry)
        }
        for delId in feOutcome.deletedIds {
            try await engine.deleteSyncedEntry(id: delId, in: .familyFolder)
        }

        let nowUTC = CloudBackupKeyService.iso8601UTC(Date())
        ic = await engine.getICloudSyncConfig()
        ic.enabled = true
        ic.lastSyncUTC = nowUTC
        ic.deviceCursors = cursors
        try await engine.saveICloudSyncConfig(ic)

        CloudBackupKeyService.refreshTrustCardIfPresent(in: folderURL, lastVerifiedUTC: nowUTC)

        syncStatus.lastSyncedAt = Date()
        syncStatus.pendingEncryptedFrames = 0

        let report = ICloudFolderSyncReport(
            folderPath: folderURL.path(percentEncoded: false),
            deviceId: deviceId,
            pulledInnerFrames: ihOutcome.pulledFrames,
            pushedInnerFrames: ihOutcome.pushedFrames,
            pulledFamilyFrames: feOutcome.pulledFrames,
            pushedFamilyFrames: feOutcome.pushedFrames,
            conflictsCreated: ihOutcome.conflictsCreated + feOutcome.conflictsCreated,
            pendingICloudStubs: ihOutcome.pendingStubs + feOutcome.pendingStubs,
            syncedAtUTC: nowUTC
        )
        lastICloudSyncReport = report
        return report
    }

    // MARK: - Private Encrypted Multi-Turn AI Chat (VHRNCHAT1)

    public func chatThread(id: String) -> ChatThread? {
        chatThreads.first(where: { $0.id == id })
    }

    @discardableResult
    public func createChatThread(
        title: String = "New Private Chat",
        useVaultMemory: Bool = false
    ) async -> ChatThread? {
        guard isUnlocked, activeMode == .real else {
            errorMessage = LocalChatError.decoyModeForbidden.localizedDescription
            return nil
        }
        errorMessage = nil
        let now = Date()
        let cleanTitle = title.trimmingCharacters(in: .whitespacesAndNewlines)
        let thread = ChatThread(
            id: ChatThreadCodec.newThreadId(),
            title: cleanTitle.isEmpty ? "New Private Chat" : cleanTitle,
            createdAt: now,
            updatedAt: now,
            tags: [ChatThreadCodec.tag],
            payload: ChatThreadPayload(useVaultMemory: useVaultMemory)
        )
        do {
            let entry = try ChatThreadCodec.toEntry(thread)
            _ = try await engine.saveEntry(entry)
            await reloadChambers()
            return chatThread(id: thread.id) ?? thread
        } catch {
            errorMessage = error.localizedDescription
            return nil
        }
    }

    public func updateChatThreadSettings(
        threadId: String,
        title: String? = nil,
        useVaultMemory: Bool? = nil,
        pinnedRecordIds: [String]? = nil
    ) async {
        guard isUnlocked, activeMode == .real, var thread = chatThread(id: threadId) else { return }
        errorMessage = nil
        if let t = title?.trimmingCharacters(in: .whitespacesAndNewlines), !t.isEmpty {
            thread.title = t
        }
        if let v = useVaultMemory {
            thread.payload.useVaultMemory = v
        }
        if let pins = pinnedRecordIds {
            thread.payload.pinnedRecordIds = pins
        }
        thread.updatedAt = Date()
        do {
            let entry = try ChatThreadCodec.toEntry(thread)
            _ = try await engine.saveEntry(entry)
            await reloadChambers()
            triggerBackgroundICloudSyncIfEnabled()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    public func deleteChatThread(id: String) async {
        guard isUnlocked, activeMode == .real else { return }
        if streamingChatThreadId == id {
            stopChatStreaming()
        }
        errorMessage = nil
        do {
            try await engine.deleteEntry(id: id, in: .myJournal)
            await reloadChambers()
            triggerBackgroundICloudSyncIfEnabled()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    @discardableResult
    public func promoteChatMessageToNote(threadId: String, messageId: String) async -> JournalEntry? {
        guard isUnlocked, activeMode == .real,
              let thread = chatThread(id: threadId),
              let msg = thread.payload.messages.first(where: { $0.id == messageId })
        else { return nil }
        let note = JournalEntry(
            chamber: .myJournal,
            title: "From Chat: \(thread.title)",
            body: msg.content,
            tags: ["from-chat"]
        )
        await saveEntry(note)
        statusMessage = "Saved reply to My Vault."
        return note
    }

    public func probeHomeBoxAI() async {
        guard isUnlocked, activeMode == .real else { return }
        guard !coldSanctuaryMode else {
            errorMessage = LocalChatError.homeBoxBlockedInOfflineMode.localizedDescription
            homeBoxAIStatus = nil
            return
        }
        isProbingHomeBoxAI = true
        defer { isProbingHomeBoxAI = false }
        errorMessage = nil
        do {
            let status = try await homeBoxAIClient.probe(baseURL: relayURL)
            homeBoxAIStatus = status
            statusMessage = status.available
                ? "Home Box GPU ready (\(status.activeModel ?? "local model"))."
                : "Home Box reachable, but no local LLM is running on it yet."
        } catch {
            homeBoxAIStatus = nil
            errorMessage = error.localizedDescription
        }
    }

    public func stopChatStreaming() {
        chatStreamTask?.cancel()
        chatStreamTask = nil
        backgroundICloudSyncTask?.cancel()
        backgroundICloudSyncTask = nil
        isStreamingChat = false
        streamingChatText = ""
        streamingChatThreadId = nil
    }

    /// Sends a user prompt inside an encrypted `VHRNCHAT1` thread, builds volatile-RAM Vault RAG
    /// context and citations, streams the response from on-device Apple Foundation Models (works
    /// even in Offline Phone mode) or Home Box LAN GPU, persists both turns, and triggers E2EE sync.
    public func sendChatMessage(
        threadId: String,
        prompt: String,
        customProvider: (@Sendable (String, [ChatTurnInput], @Sendable (String) async -> Void) async throws -> LocalChatCompletion)? = nil
    ) async {
        guard isUnlocked, activeMode == .real else {
            errorMessage = LocalChatError.decoyModeForbidden.localizedDescription
            return
        }
        let trimmed = prompt.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !isStreamingChat else { return }

        if selectedChatTier == .homeBoxLan && coldSanctuaryMode && customProvider == nil {
            errorMessage = LocalChatError.homeBoxBlockedInOfflineMode.localizedDescription
            return
        }

        guard var thread = chatThread(id: threadId) else { return }
        errorMessage = nil
        statusMessage = nil

        // 1. Persist user message immediately (auto-deriving title on first turn)
        let shouldRetitle = thread.payload.messages.isEmpty
            && (thread.title == "New Private Chat" || thread.title == "Private Chat" || thread.title.isEmpty)
        if shouldRetitle {
            thread.title = ChatThreadCodec.deriveTitle(from: trimmed)
        }
        let userMsg = ChatMessage(role: .user, content: trimmed)
        thread.payload.messages.append(userMsg)
        thread.updatedAt = Date()

        do {
            let userEntry = try ChatThreadCodec.toEntry(thread)
            _ = try await engine.saveEntry(userEntry)
            await reloadChambers()
        } catch {
            errorMessage = error.localizedDescription
            return
        }

        // 2. Build volatile-RAM Vault RAG context + citations (zero disk index)
        let (ragBlock, citations) = InRAMVaultRetriever.buildContext(
            entries: journalEntries,
            pinnedRecordIds: thread.payload.pinnedRecordIds,
            query: trimmed,
            useVaultMemory: thread.payload.useVaultMemory
        )
        var systemPrompt = "You are Vahren Private AI, running privately on the user's own hardware with zero cloud logging or training. Be direct, clear, accurate, and grounded. Do not invent facts or claim legal or medical privilege. When private vault excerpts are provided below, cite their note titles naturally."
        if !ragBlock.isEmpty {
            systemPrompt += "\n\n--- PRIVATE VAULT CONTEXT (LOCAL RAM ONLY) ---\n" + ragBlock
        }

        let recentTurns: [ChatTurnInput] = thread.payload.messages.suffix(20).map {
            ChatTurnInput(role: $0.role.rawValue, content: $0.content)
        }

        // 3. Stream from selected tier
        isStreamingChat = true
        streamingChatText = ""
        streamingChatThreadId = thread.id
        let chosenTier = selectedChatTier
        let currentRelayURL = relayURL
        let client = homeBoxAIClient

        let task = Task<Void, Never> { [weak self] in
            guard let self else { return }
            do {
                let onSnapshot: @Sendable (String) async -> Void = { [weak self] partial in
                    await MainActor.run {
                        self?.streamingChatText = partial
                    }
                }
                let completion: LocalChatCompletion
                if let customProvider {
                    completion = try await customProvider(systemPrompt, recentTurns, onSnapshot)
                } else {
                    switch chosenTier {
                    case .homeBoxLan:
                        completion = try await client.streamChat(
                            baseURL: currentRelayURL,
                            systemPrompt: systemPrompt,
                            turns: recentTurns,
                            preferredModel: nil,
                            onSnapshot: onSnapshot
                        )
                    default:
                        completion = try await AppleFoundationChatEngine.streamChat(
                            systemPrompt: systemPrompt,
                            turns: recentTurns,
                            onSnapshot: onSnapshot
                        )
                    }
                }

                await MainActor.run {
                    self.isStreamingChat = false
                    self.streamingChatText = ""
                    self.streamingChatThreadId = nil
                }
                await self.commitAssistantReply(
                    threadId: thread.id,
                    completion: completion,
                    citations: citations
                )
            } catch is CancellationError {
                let partial = await MainActor.run { () -> String in
                    let p = self.streamingChatText.trimmingCharacters(in: .whitespacesAndNewlines)
                    self.isStreamingChat = false
                    self.streamingChatText = ""
                    self.streamingChatThreadId = nil
                    return p
                }
                if !partial.isEmpty {
                    let stopped = LocalChatCompletion(
                        response: partial,
                        model: chosenTier == .homeBoxLan ? "home-box-llm" : "Apple On-Device Model",
                        tier: chosenTier == .homeBoxLan ? .homeBoxLan : .appleFoundation,
                        engine: "cancelled"
                    )
                    await self.commitAssistantReply(
                        threadId: thread.id,
                        completion: stopped,
                        citations: citations
                    )
                }
            } catch {
                await MainActor.run {
                    self.isStreamingChat = false
                    self.streamingChatText = ""
                    self.streamingChatThreadId = nil
                    self.errorMessage = error.localizedDescription
                }
            }
        }
        chatStreamTask = task
        await task.value
    }

    /// Immediately wipes the RAM-only Ephemeral Chat buffer and cancels any active ephemeral stream.
    public func burnEphemeralChat() {
        if streamingChatThreadId == Self.ephemeralStreamId {
            chatStreamTask?.cancel()
            chatStreamTask = nil
            isStreamingChat = false
            streamingChatText = ""
            streamingChatThreadId = nil
        }
        ephemeralMessages = []
        ephemeralUseVaultMemory = false
        ephemeralPinnedRecordIds = []
    }

    /// Sends a turn inside RAM-only Ephemeral Chat. Performs zero disk writes and zero iCloud sync
    /// frames, while optionally reading unlocked Vault Notes in volatile RAM for citations.
    public func sendEphemeralMessage(
        prompt: String,
        customProvider: (@Sendable (String, [ChatTurnInput], @Sendable (String) async -> Void) async throws -> LocalChatCompletion)? = nil
    ) async {
        guard isUnlocked, activeMode == .real else {
            errorMessage = LocalChatError.decoyModeForbidden.localizedDescription
            return
        }
        let trimmed = prompt.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !isStreamingChat else { return }

        if selectedChatTier == .homeBoxLan && coldSanctuaryMode && customProvider == nil {
            errorMessage = LocalChatError.homeBoxBlockedInOfflineMode.localizedDescription
            return
        }

        errorMessage = nil
        statusMessage = nil

        let userMsg = ChatMessage(role: .user, content: trimmed)
        ephemeralMessages.append(userMsg)

        let (ragBlock, citations) = InRAMVaultRetriever.buildContext(
            entries: journalEntries,
            pinnedRecordIds: ephemeralPinnedRecordIds,
            query: trimmed,
            useVaultMemory: ephemeralUseVaultMemory
        )
        var systemPrompt = "You are Vahren Ephemeral Private AI, running strictly in volatile RAM with zero disk logging, zero sync, and zero cloud training. Be direct, clear, accurate, and grounded. Do not invent facts or claim legal or medical privilege. When private vault excerpts are provided below, cite their note titles naturally."
        if !ragBlock.isEmpty {
            systemPrompt += "\n\n--- PRIVATE VAULT CONTEXT (LOCAL RAM ONLY) ---\n" + ragBlock
        }

        let recentTurns: [ChatTurnInput] = ephemeralMessages.suffix(20).map {
            ChatTurnInput(role: $0.role.rawValue, content: $0.content)
        }

        isStreamingChat = true
        streamingChatText = ""
        streamingChatThreadId = Self.ephemeralStreamId
        let chosenTier = selectedChatTier
        let currentRelayURL = relayURL
        let client = homeBoxAIClient

        let task = Task<Void, Never> { [weak self] in
            guard let self else { return }
            do {
                let onSnapshot: @Sendable (String) async -> Void = { [weak self] partial in
                    await MainActor.run {
                        self?.streamingChatText = partial
                    }
                }
                let completion: LocalChatCompletion
                if let customProvider {
                    completion = try await customProvider(systemPrompt, recentTurns, onSnapshot)
                } else {
                    switch chosenTier {
                    case .homeBoxLan:
                        completion = try await client.streamChat(
                            baseURL: currentRelayURL,
                            systemPrompt: systemPrompt,
                            turns: recentTurns,
                            preferredModel: nil,
                            onSnapshot: onSnapshot
                        )
                    default:
                        completion = try await AppleFoundationChatEngine.streamChat(
                            systemPrompt: systemPrompt,
                            turns: recentTurns,
                            onSnapshot: onSnapshot
                        )
                    }
                }
                await MainActor.run {
                    self.isStreamingChat = false
                    self.streamingChatText = ""
                    self.streamingChatThreadId = nil
                    guard self.isUnlocked, self.activeMode == .real else { return }
                    let replyMsg = ChatMessage(
                        role: .assistant,
                        content: completion.response,
                        model: completion.model,
                        tier: completion.tier,
                        citations: citations
                    )
                    self.ephemeralMessages.append(replyMsg)
                }
            } catch is CancellationError {
                await MainActor.run {
                    self.isStreamingChat = false
                    self.streamingChatText = ""
                    self.streamingChatThreadId = nil
                }
            } catch {
                await MainActor.run {
                    self.isStreamingChat = false
                    self.streamingChatText = ""
                    self.streamingChatThreadId = nil
                    self.errorMessage = error.localizedDescription
                }
            }
        }
        chatStreamTask = task
        await task.value
    }

    private func commitAssistantReply(
        threadId: String,
        completion: LocalChatCompletion,
        citations: [ChatCitation]
    ) async {
        guard isUnlocked, activeMode == .real, var thread = chatThread(id: threadId) else { return }
        let replyMsg = ChatMessage(
            role: .assistant,
            content: completion.response,
            model: completion.model,
            tier: completion.tier,
            citations: citations
        )
        thread.payload.messages.append(replyMsg)
        thread.updatedAt = Date()
        do {
            let entry = try ChatThreadCodec.toEntry(thread)
            _ = try await engine.saveEntry(entry)
            syncStatus.pendingEncryptedFrames += 1
            await reloadChambers()
            triggerBackgroundICloudSyncIfEnabled()
        } catch {
            errorMessage = error.localizedDescription
        }
    }

    private func triggerBackgroundICloudSyncIfEnabled() {
        if activeMode == .real && icloudSyncEnabled && !coldSanctuaryMode {
            let previous = backgroundICloudSyncTask
            backgroundICloudSyncTask = Task { [weak self] in
                await previous?.value
                await self?.syncICloudDriveNow(silent: true)
            }
        }
    }

    public func markdownExportText() -> String {
        var lines = ["# Vahren Export", ""]
        for entry in journalEntries {
            lines.append("## \(entry.title)")
            if !entry.tags.isEmpty {
                lines.append("Tags: " + entry.tags.map { "#\($0)" }.joined(separator: " "))
            }
            lines.append("Updated: \(entry.updatedAt.ISO8601Format())")
            lines.append("")
            lines.append(entry.body)
            lines.append("")
            lines.append("---")
            lines.append("")
        }
        return lines.joined(separator: "\n")
    }
}
