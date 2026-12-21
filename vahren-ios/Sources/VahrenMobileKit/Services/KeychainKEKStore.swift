import CryptoKit
import Foundation
import LocalAuthentication
import Security

public enum KeychainKEKError: LocalizedError, Sendable {
    case biometryUnavailable
    case keychainFailure(OSStatus)
    case wrapMissing
    case unwrapFailed

    public var errorDescription: String? {
        switch self {
        case .biometryUnavailable:
            "Face ID or Touch ID is not enrolled on this device."
        case let .keychainFailure(status):
            switch status {
            case errSecItemNotFound:
                "Face ID key was reset or unavailable (OSStatus -25300). Re-link with your Mac or unlock with your passphrase."
            case errSecUserCanceled:
                "Face ID unlock was cancelled."
            case errSecAuthFailed:
                "Face ID did not match. Please try again."
            default:
                "Apple Keychain returned status \(status)."
            }
        case .wrapMissing:
            "Biometric quick-unlock is not enabled yet."
        case .unwrapFailed:
            "Could not unwrap the vault key with biometrics. Enter your password instead."
        }
    }
}

/// Hardware-gated iOS Keychain wrapper storing a random 32-byte KEK behind `.biometryCurrentSet`.
/// The user's memorized passphrase is never stored anywhere on disk or in Keychain.
public struct KeychainKEKStore: Sendable {
    private let service = "digital.rall.vahren.biokek"
    private let account = "vahren-ios-root-kek-v1"
    private let wrapFileURL: URL

    public init(directoryURL: URL? = nil) {
        let baseDir = directoryURL ?? KeychainKEKStore.defaultDirectory()
        self.wrapFileURL = baseDir.appending(path: "vahren-biowrap.vhrn")
    }

    public static func defaultDirectory() -> URL {
        let support = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? FileManager.default.temporaryDirectory
        return support.appending(path: "Vahren", directoryHint: .isDirectory)
    }

    public func isEnabled() -> Bool {
        FileManager.default.fileExists(atPath: wrapFileURL.path(percentEncoded: false))
    }

    public func enableQuickUnlock(rootKey: Data) throws {
        guard rootKey.count == 32 else { throw KeychainKEKError.unwrapFailed }
        let context = LAContext()
        var authError: NSError?
        guard context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &authError) else {
            throw KeychainKEKError.biometryUnavailable
        }

        var accessError: Unmanaged<CFError>?
        guard let accessControl = SecAccessControlCreateWithFlags(
            nil,
            kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
            .biometryCurrentSet,
            &accessError
        ) else {
            throw KeychainKEKError.biometryUnavailable
        }

        // Generate a fresh random 32-byte KEK and wrap the vault root key under it
        let kek = SymmetricKey(size: .bits256)
        let kekData = kek.withUnsafeBytes { Data($0) }
        let aad = Data("VAHREN-IOS-BIOWRAP-v1".utf8)
        let sealed = try ChaChaPoly.seal(rootKey, using: kek, authenticating: aad)

        // Delete any stale KEK before inserting the new biometry-gated item
        let deleteQuery: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
        ]
        SecItemDelete(deleteQuery as CFDictionary)

        let addQuery: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecValueData as String: kekData,
            kSecAttrAccessControl as String: accessControl,
        ]
        let status = SecItemAdd(addQuery as CFDictionary, nil)
        guard status == errSecSuccess else {
            ConnectionDiagnosticsLog.shared.record(
                category: "keychain",
                level: .error,
                "enableQuickUnlock SecItemAdd failed status=\(status)"
            )
            throw KeychainKEKError.keychainFailure(status)
        }

        var dir = wrapFileURL.deletingLastPathComponent()
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        var dirValues = URLResourceValues()
        dirValues.isExcludedFromBackup = true
        try? dir.setResourceValues(dirValues)

        try sealed.combined.write(to: wrapFileURL, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
        var wrapCopy = wrapFileURL
        var fileValues = URLResourceValues()
        fileValues.isExcludedFromBackup = true
        try? wrapCopy.setResourceValues(fileValues)
        ConnectionDiagnosticsLog.shared.record(
            category: "keychain",
            level: .info,
            "enableQuickUnlock wrote biowrap ok"
        )
    }

    public func unwrapRootKey(reason: String = "Unlock Vahren") throws -> Data {
        guard FileManager.default.fileExists(atPath: wrapFileURL.path(percentEncoded: false)) else {
            ConnectionDiagnosticsLog.shared.record(
                category: "keychain",
                level: .warn,
                "unwrapRootKey wrap file missing"
            )
            throw KeychainKEKError.wrapMissing
        }
        let combined = try Data(contentsOf: wrapFileURL)

        let context = LAContext()
        context.localizedReason = reason

        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne,
            kSecUseAuthenticationContext as String: context,
        ]

        var item: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &item)
        guard status == errSecSuccess, let kekData = item as? Data, kekData.count == 32 else {
            ConnectionDiagnosticsLog.shared.record(
                category: "keychain",
                level: status == errSecUserCanceled ? .info : .error,
                "unwrapRootKey SecItemCopyMatching failed status=\(status)"
            )
            throw KeychainKEKError.keychainFailure(status)
        }

        let kek = SymmetricKey(data: kekData)
        let box = try ChaChaPoly.SealedBox(combined: combined)
        let aad = Data("VAHREN-IOS-BIOWRAP-v1".utf8)
        let unwrapped = try ChaChaPoly.open(box, using: kek, authenticating: aad)
        guard unwrapped.count == 32 else {
            throw KeychainKEKError.unwrapFailed
        }
        return unwrapped
    }

    public func purgeAll() {
        let deleteQuery: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: account,
        ]
        SecItemDelete(deleteQuery as CFDictionary)
        try? FileManager.default.removeItem(at: wrapFileURL)
    }
}
