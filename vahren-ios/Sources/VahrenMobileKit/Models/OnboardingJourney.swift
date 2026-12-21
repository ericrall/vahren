import Foundation

/// Pure progressive onboarding model deriving every UI visibility gate from real vault state.
/// Day 1 opens directly to primary Chat + Vault; secondary features unlock strictly after
/// completing the preceding primary action or opting in via Settings -> Advanced & High-Security.
public struct OnboardingJourney: Equatable, Sendable {
    public let isInitialized: Bool
    public let chatCount: Int
    public let noteCount: Int
    public let hasBackup: Bool
    public let protectionLevel: ProtectionLevel
    public let isMacBridgeRunning: Bool
    public let isMaxSecurityLinked: Bool
    public let hasHomeBox: Bool
    public let dismissedSafetyNudge: Bool

    public init(
        isInitialized: Bool,
        chatCount: Int,
        noteCount: Int,
        hasBackup: Bool,
        protectionLevel: ProtectionLevel,
        isMacBridgeRunning: Bool = false,
        isMaxSecurityLinked: Bool = false,
        hasHomeBox: Bool,
        dismissedSafetyNudge: Bool
    ) {
        self.isInitialized = isInitialized
        self.chatCount = chatCount
        self.noteCount = noteCount
        self.hasBackup = hasBackup
        self.protectionLevel = protectionLevel
        self.isMacBridgeRunning = isMacBridgeRunning
        self.isMaxSecurityLinked = isMaxSecurityLinked
        self.hasHomeBox = hasHomeBox
        self.dismissedSafetyNudge = dismissedSafetyNudge
    }

    public var hasAnyContent: Bool {
        chatCount + noteCount > 0
    }

    public var showSafetyNudge: Bool {
        isInitialized && hasAnyContent && !hasBackup && !dismissedSafetyNudge
    }

    public var showVaultContextInChat: Bool {
        noteCount > 0
    }

    public var showEngineSwitcher: Bool {
        hasHomeBox
    }

    public var showMacKeyTab: Bool {
        protectionLevel == .pairedPhone || isMacBridgeRunning || isMaxSecurityLinked
    }

    public var showOpticalQRControls: Bool {
        protectionLevel != .everyday
    }

    public var stage: Int {
        if !isInitialized { return 0 }
        if !hasAnyContent { return 1 }
        if !hasBackup { return 3 }
        if !showVaultContextInChat { return 2 }
        return 4
    }
}
