import Testing
@testable import VahrenMobileKit

@Suite("Strict 5-Stage Progressive Onboarding Journey")
struct OnboardingJourneyTests {
    @Test("Stage 0 and Stage 1 hide all secondary chrome until first primary action")
    func stage0AndStage1Defaults() {
        let s0 = OnboardingJourney(
            isInitialized: false,
            chatCount: 0,
            noteCount: 0,
            hasBackup: false,
            protectionLevel: .everyday,
            hasHomeBox: false,
            dismissedSafetyNudge: false
        )
        #expect(s0.stage == 0)
        #expect(!s0.showSafetyNudge)
        #expect(!s0.showVaultContextInChat)
        #expect(!s0.showEngineSwitcher)
        #expect(!s0.showMacKeyTab)
        #expect(!s0.showOpticalQRControls)

        let s1 = OnboardingJourney(
            isInitialized: true,
            chatCount: 0,
            noteCount: 0,
            hasBackup: false,
            protectionLevel: .everyday,
            hasHomeBox: false,
            dismissedSafetyNudge: false
        )
        #expect(s1.stage == 1)
        #expect(!s1.showSafetyNudge)
        #expect(!s1.showVaultContextInChat)
        #expect(!s1.showMacKeyTab)
    }

    @Test("First chat unlocks Stage 3 safety nudge without prematurely unlocking Vault context")
    func firstChatUnlocksSafetyNudgeOnly() {
        let s3 = OnboardingJourney(
            isInitialized: true,
            chatCount: 1,
            noteCount: 0,
            hasBackup: false,
            protectionLevel: .everyday,
            hasHomeBox: false,
            dismissedSafetyNudge: false
        )
        #expect(s3.stage == 3)
        #expect(s3.showSafetyNudge)
        #expect(!s3.showVaultContextInChat)

        let dismissed = OnboardingJourney(
            isInitialized: true,
            chatCount: 1,
            noteCount: 0,
            hasBackup: false,
            protectionLevel: .everyday,
            hasHomeBox: false,
            dismissedSafetyNudge: true
        )
        #expect(!dismissed.showSafetyNudge)
    }

    @Test("First saved note plus backup reaches Stage 4 and unlocks Vault-aware AI")
    func firstNoteAndBackupUnlockStage4() {
        let s4 = OnboardingJourney(
            isInitialized: true,
            chatCount: 1,
            noteCount: 1,
            hasBackup: true,
            protectionLevel: .everyday,
            hasHomeBox: false,
            dismissedSafetyNudge: false
        )
        #expect(s4.stage == 4)
        #expect(!s4.showSafetyNudge)
        #expect(s4.showVaultContextInChat)
        #expect(!s4.showMacKeyTab)
    }

    @Test("Opting into Paired Phone, Offline Phone, or Home Box reveals only the matching tools")
    func highSecurityAndHomeBoxOptIns() {
        let paired = OnboardingJourney(
            isInitialized: true,
            chatCount: 0,
            noteCount: 0,
            hasBackup: true,
            protectionLevel: .pairedPhone,
            hasHomeBox: false,
            dismissedSafetyNudge: false
        )
        #expect(paired.showMacKeyTab)
        #expect(paired.showOpticalQRControls)
        #expect(!paired.showEngineSwitcher)

        let offline = OnboardingJourney(
            isInitialized: true,
            chatCount: 0,
            noteCount: 0,
            hasBackup: true,
            protectionLevel: .offlinePhone,
            hasHomeBox: true,
            dismissedSafetyNudge: false
        )
        #expect(!offline.showMacKeyTab)
        #expect(offline.showOpticalQRControls)
        #expect(offline.showEngineSwitcher)
    }
}
