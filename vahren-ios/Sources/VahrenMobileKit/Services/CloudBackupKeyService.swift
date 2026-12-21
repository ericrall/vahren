import Foundation
import LocalAuthentication
import Security

/// Wire-compatible Backup Key protection mode matching Rust `vahren_vault::store::CloudBackupKeyMode`.
public enum CloudBackupKeyMode: String, Codable, Sendable, Equatable {
    case icloudKeychainE2ee = "icloud_keychain_e2ee"
    case split2Of2ZeroApple = "split_2_of_2_zero_apple"

    public init(from decoder: Decoder) throws {
        let raw = try decoder.singleValueContainer().decode(String.self)
        switch raw {
        case "icloud_keychain_e2ee":
            self = .icloudKeychainE2ee
        case "split_2_of_2_zero_apple", "split2_of2_zero_apple":
            self = .split2Of2ZeroApple
        default:
            throw DecodingError.dataCorrupted(
                DecodingError.Context(
                    codingPath: decoder.codingPath,
                    debugDescription: "Unknown CloudBackupKeyMode: \(raw)"
                )
            )
        }
    }
}

/// Wire-compatible `VHRNICBK1` encrypted Backup Key envelope stored as
/// `Vahren-Backup-Key.vahren-key` inside the shared `iCloud.digital.rall.vahren/Documents`
/// container so Mac and iPhone share 100% identical Backup Keys and vault fingerprints.
public struct CloudBackupKeyEnvelope: Codable, Sendable, Equatable {
    public let format: String
    public let mode: CloudBackupKeyMode
    public let keyId: String
    public let vaultFingerprint: String
    public let createdAtUtc: String
    public let cloudHalfHex: String?
    public let nonceHex: String
    public let wrappedRootsHex: String

    enum CodingKeys: String, CodingKey {
        case format
        case mode
        case keyId = "key_id"
        case vaultFingerprint = "vault_fingerprint"
        case createdAtUtc = "created_at_utc"
        case cloudHalfHex = "cloud_half_hex"
        case nonceHex = "nonce_hex"
        case wrappedRootsHex = "wrapped_roots_hex"
    }

    public init(
        format: String,
        mode: CloudBackupKeyMode,
        keyId: String,
        vaultFingerprint: String,
        createdAtUtc: String,
        cloudHalfHex: String? = nil,
        nonceHex: String,
        wrappedRootsHex: String
    ) {
        self.format = format
        self.mode = mode
        self.keyId = keyId
        self.vaultFingerprint = vaultFingerprint
        self.createdAtUtc = createdAtUtc
        self.cloudHalfHex = cloudHalfHex
        self.nonceHex = nonceHex
        self.wrappedRootsHex = wrappedRootsHex
    }
}

public enum CloudBackupKeyError: LocalizedError, Sendable, Equatable {
    case invalidRootLength
    case unsupportedFormat(String)
    case modeMismatch
    case corruptEnvelope(String)
    case authenticationFailed
    case fingerprintMismatch
    case invalidSplitCode(String)
    case splitChecksumMismatch
    case keychainAuthCancelled
    case keychainNotFound
    case keychainFailure(OSStatus)
    case fileTooLarge

    public var errorDescription: String? {
        switch self {
        case .invalidRootLength:
            return "Vault root keys must be 32 bytes each."
        case let .unsupportedFormat(fmt):
            return "Unsupported Backup Key format: \(fmt)."
        case .modeMismatch:
            return "Backup Key protection mode did not match the unlock method."
        case let .corruptEnvelope(msg):
            return "Corrupt Backup Key file: \(msg)"
        case .authenticationFailed:
            return "Backup Key authentication failed (wrong unlock key or tampered key file)."
        case .fingerprintMismatch:
            return "Backup Key vault fingerprint verification failed."
        case let .invalidSplitCode(msg):
            return msg
        case .splitChecksumMismatch:
            return "Personal Half checksum mismatch. Please double-check for a typo in your VHRN-K2 code."
        case .keychainAuthCancelled:
            return "Face ID or passcode confirmation was cancelled."
        case .keychainNotFound:
            return "iCloud Backup Key has not synced to Apple iCloud Keychain on this iPhone yet. Make sure Settings -> Apple Account -> iCloud -> Passwords & Keychain is turned on."
        case let .keychainFailure(status):
            return "Apple iCloud Keychain returned status \(status)."
        case .fileTooLarge:
            return "Backup Key file exceeds the maximum allowed size."
        }
    }
}

/// Abstract synchronizable Apple iCloud Keychain KEK store so production uses real
/// `kSecAttrSynchronizable = true` Keychain while `swift test` can run deterministic unit tests.
public protocol CloudKeychainKEKStoring: Sendable {
    func hasKEK(keyId: String) -> Bool
    func storeKEK(keyId: String, kek32: Data, reason: String) async throws
    func readKEK(keyId: String, reason: String) async throws -> Data
    func deleteKEK(keyId: String)
}

/// Production Apple iCloud Keychain E2EE bridge sharing the EXACT same Keychain service name
/// (`digital.rall.vahren.icloud.backup.kek.v1`) and bundle access group
/// (`DMB6NPW4DS.digital.rall.vahren`) as macOS `Vahren.app`.
public struct ICloudKeychainKEKStore: CloudKeychainKEKStoring, Sendable {
    public static let service = "digital.rall.vahren.icloud.backup.kek.v1"

    public init() {}

    public func hasKEK(keyId: String) -> Bool {
        let probeCtx = LAContext()
        probeCtx.interactionNotAllowed = true
        var query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Self.service,
            kSecAttrAccount as String: keyId,
            kSecAttrSynchronizable as String: kCFBooleanTrue as Any,
            kSecMatchLimit as String: kSecMatchLimitOne,
            kSecReturnAttributes as String: kCFBooleanTrue as Any,
            kSecUseAuthenticationContext as String: probeCtx,
        ]
        #if os(macOS)
        query[kSecUseDataProtectionKeychain as String] = kCFBooleanTrue as Any
        #endif
        var result: CFTypeRef?
        let st = SecItemCopyMatching(query as CFDictionary, &result)
        return st == errSecSuccess || st == errSecInteractionNotAllowed
    }

    public func storeKEK(keyId: String, kek32: Data, reason: String) async throws {
        guard kek32.count == 32 else { throw CloudBackupKeyError.invalidRootLength }
        try await evaluateOwnerPresence(reason: reason)
        deleteKEK(keyId: keyId)

        var addQuery: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Self.service,
            kSecAttrAccount as String: keyId,
            kSecAttrLabel as String: "Vahren iCloud Backup Key",
            kSecAttrSynchronizable as String: kCFBooleanTrue as Any,
            kSecAttrAccessible as String: kSecAttrAccessibleWhenUnlocked,
            kSecValueData as String: kek32,
        ]
        #if os(macOS)
        addQuery[kSecUseDataProtectionKeychain as String] = kCFBooleanTrue as Any
        #endif
        let status = SecItemAdd(addQuery as CFDictionary, nil)
        guard status == errSecSuccess else {
            throw CloudBackupKeyError.keychainFailure(status)
        }
    }

    public func readKEK(keyId: String, reason: String) async throws -> Data {
        try await evaluateOwnerPresence(reason: reason)
        var query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Self.service,
            kSecAttrAccount as String: keyId,
            kSecAttrSynchronizable as String: kCFBooleanTrue as Any,
            kSecReturnData as String: kCFBooleanTrue as Any,
            kSecMatchLimit as String: kSecMatchLimitOne,
        ]
        #if os(macOS)
        query[kSecUseDataProtectionKeychain as String] = kCFBooleanTrue as Any
        #endif
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecItemNotFound {
            throw CloudBackupKeyError.keychainNotFound
        }
        guard status == errSecSuccess, let data = result as? Data, data.count == 32 else {
            throw CloudBackupKeyError.keychainFailure(status)
        }
        return data
    }

    public func deleteKEK(keyId: String) {
        var query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Self.service,
            kSecAttrAccount as String: keyId,
            kSecAttrSynchronizable as String: kCFBooleanTrue as Any,
        ]
        #if os(macOS)
        query[kSecUseDataProtectionKeychain as String] = kCFBooleanTrue as Any
        #endif
        SecItemDelete(query as CFDictionary)
    }

    private func evaluateOwnerPresence(reason: String) async throws {
        let context = LAContext()
        var err: NSError?
        guard context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &err) else {
            throw CloudBackupKeyError.keychainAuthCancelled
        }
        let ok: Bool = await withCheckedContinuation { continuation in
            context.evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason) { success, _ in
                continuation.resume(returning: success)
            }
        }
        if !ok {
            throw CloudBackupKeyError.keychainAuthCancelled
        }
    }
}

/// Pure-Swift, byte-for-byte wire-compatible implementation of Rust `vahren_sync::backup_key`:
/// - `VHRNICBK1` XChaCha20-Poly1305 envelope with BLAKE3 vault fingerprint & domain AAD
/// - Mode A (`icloud_keychain_e2ee`): random 256-bit `K_kc` synced via Apple E2EE iCloud Keychain
/// - Mode B (`split_2_of_2_zero_apple`): 256-bit Cloud Half + 160-bit Crockford Base32 `VHRN-K2-...`
/// - Zero-secret offline `Vahren-Backup-Key.html` Trust & Recovery Card
public enum CloudBackupKeyService {
    public static let backupKeyFilename = "Vahren-Backup-Key.vahren-key"
    public static let trustCardFilename = "Vahren-Backup-Key.html"
    public static let formatV1 = "VHRNICBK1"
    public static let splitCodePrefix = "VHRN-K2-"
    private static let maxKeyFileBytes = 64 * 1024
    private static let crockfordAlphabet: [UInt8] = Array("0123456789ABCDEFGHJKMNPQRSTVWXYZ".utf8)

    public static func computeVaultFingerprint(primaryRoot: Data, secondaryRoot: Data) throws -> String {
        guard primaryRoot.count == 32, secondaryRoot.count == 32 else {
            throw CloudBackupKeyError.invalidRootLength
        }
        var input = Data("VAHREN-VAULT-FP-v1|".utf8)
        input.append(primaryRoot)
        input.append(secondaryRoot)
        let digest = Blake3.hash(input)
        return hexEncode(digest.prefix(6))
    }

    public static func buildEnvelopeAAD(
        mode: CloudBackupKeyMode,
        keyId: String,
        vaultFingerprint: String
    ) -> Data {
        Data("vahren-cloud-backup-key-v1|\(mode.rawValue)|\(keyId)|\(vaultFingerprint)".utf8)
    }

    public static func computeSplitChecksum(personalHalf20: Data) -> (UInt8, UInt8) {
        var input = Data("VAHREN-SPLIT-HALF-CHK-v1|".utf8)
        input.append(personalHalf20)
        let digest = Blake3.hash(input)
        return (digest[0], digest[1])
    }

    public static func deriveSplitWrappingKey(cloudHalf32: Data, personalHalf20: Data) -> Data {
        var msg = Data("VAHREN-SPLIT-BACKUP-KEY-v1|".utf8)
        msg.append(personalHalf20)
        return Blake3.keyedHash(key: cloudHalf32, data: msg)
    }

    /// Encodes 20 random bytes (160 bits) + 2-byte BLAKE3 checksum into
    /// `VHRN-K2-XXXXXX-XXXXXX-XXXXXX-XXXXXX-XXXXXX-XXXXXX`.
    public static func encodePersonalHalfCode(_ personalHalf20: Data) throws -> String {
        guard personalHalf20.count == 20 else {
            throw CloudBackupKeyError.invalidSplitCode("Personal Half must be 20 bytes.")
        }
        let (c0, c1) = computeSplitChecksum(personalHalf20: personalHalf20)
        var raw22 = Array(personalHalf20)
        raw22.append(c0)
        raw22.append(c1)

        var chars: [Character] = []
        chars.reserveCapacity(36)
        var bitBuf: UInt32 = 0
        var bitsInBuf: UInt32 = 0
        for byte in raw22 {
            bitBuf = (bitBuf << 8) | UInt32(byte)
            bitsInBuf += 8
            while bitsInBuf >= 5 {
                bitsInBuf -= 5
                let idx = Int((bitBuf >> bitsInBuf) & 0x1F)
                chars.append(Character(UnicodeScalar(crockfordAlphabet[idx])))
            }
        }
        if bitsInBuf > 0 {
            let idx = Int((bitBuf << (5 - bitsInBuf)) & 0x1F)
            chars.append(Character(UnicodeScalar(crockfordAlphabet[idx])))
        }

        var out = splitCodePrefix
        for (i, ch) in chars.enumerated() {
            if i > 0 && i % 6 == 0 {
                out.append("-")
            }
            out.append(ch)
        }
        return out
    }

    /// Validates and decodes a `VHRN-K2-...` Personal Half code, rejecting typos via 16-bit BLAKE3 checksum.
    public static func parsePersonalHalfCode(_ input: String) throws -> Data {
        let filtered = input.unicodeScalars.filter { scalar in
            !CharacterSet.whitespacesAndNewlines.contains(scalar)
                && scalar != "-" && scalar != "_" && scalar != ":"
        }
        var alnum = String(String.UnicodeScalarView(filtered)).uppercased()
        if alnum.hasPrefix("VHRNK2") {
            alnum.removeFirst(6)
        }
        let chars = Array(alnum)
        guard chars.count == 36 else {
            throw CloudBackupKeyError.invalidSplitCode(
                "Personal Half code should have 36 characters after VHRN-K2- (received \(chars.count))."
            )
        }

        var raw22 = [UInt8](repeating: 0, count: 22)
        var bitBuf: UInt32 = 0
        var bitsInBuf: UInt32 = 0
        var byteIdx = 0

        for (pos, ch) in chars.enumerated() {
            guard let val = crockfordDecodeChar(ch) else {
                throw CloudBackupKeyError.invalidSplitCode(
                    "Unrecognized character '\(ch)' at position \(pos + 1) of Personal Half code."
                )
            }
            bitBuf = (bitBuf << 5) | UInt32(val)
            bitsInBuf += 5
            if bitsInBuf >= 8 {
                bitsInBuf -= 8
                if byteIdx < 22 {
                    raw22[byteIdx] = UInt8((bitBuf >> bitsInBuf) & 0xFF)
                    byteIdx += 1
                }
            }
        }

        let padMask: UInt32 = (1 << bitsInBuf) - 1
        guard byteIdx == 22, (bitBuf & padMask) == 0 else {
            throw CloudBackupKeyError.invalidSplitCode(
                "Personal Half code framing is invalid. Please double-check every character."
            )
        }

        let personalHalf = Data(raw22[0..<20])
        let (exp0, exp1) = computeSplitChecksum(personalHalf20: personalHalf)
        guard raw22[20] == exp0 && raw22[21] == exp1 else {
            throw CloudBackupKeyError.splitChecksumMismatch
        }
        return personalHalf
    }

    public static func sealKeychainBackupKey(
        primaryRoot: Data,
        secondaryRoot: Data
    ) throws -> (envelope: CloudBackupKeyEnvelope, kek32: Data) {
        let fp = try computeVaultFingerprint(primaryRoot: primaryRoot, secondaryRoot: secondaryRoot)
        let kek = randomBytes(count: 32)
        let env = try sealEnvelope(
            mode: .icloudKeychainE2ee,
            vaultFingerprint: fp,
            cloudHalfHex: nil,
            wrappingKey32: kek,
            primaryRoot: primaryRoot,
            secondaryRoot: secondaryRoot
        )
        return (env, kek)
    }

    public static func openKeychainBackupKey(
        envelope: CloudBackupKeyEnvelope,
        kek32: Data
    ) throws -> (primaryRoot: Data, secondaryRoot: Data) {
        try openEnvelope(envelope: envelope, expectedMode: .icloudKeychainE2ee, wrappingKey32: kek32)
    }

    public static func sealSplitBackupKey(
        primaryRoot: Data,
        secondaryRoot: Data
    ) throws -> (envelope: CloudBackupKeyEnvelope, personalHalfCode: String) {
        let fp = try computeVaultFingerprint(primaryRoot: primaryRoot, secondaryRoot: secondaryRoot)
        let cloudHalf = randomBytes(count: 32)
        let personalHalf = randomBytes(count: 20)
        let wrapKey = deriveSplitWrappingKey(cloudHalf32: cloudHalf, personalHalf20: personalHalf)
        let code = try encodePersonalHalfCode(personalHalf)
        let env = try sealEnvelope(
            mode: .split2Of2ZeroApple,
            vaultFingerprint: fp,
            cloudHalfHex: hexEncode(cloudHalf),
            wrappingKey32: wrapKey,
            primaryRoot: primaryRoot,
            secondaryRoot: secondaryRoot
        )
        return (env, code)
    }

    public static func openSplitBackupKey(
        envelope: CloudBackupKeyEnvelope,
        personalHalfCode: String
    ) throws -> (primaryRoot: Data, secondaryRoot: Data) {
        guard envelope.mode == .split2Of2ZeroApple else {
            throw CloudBackupKeyError.modeMismatch
        }
        guard let cloudHex = envelope.cloudHalfHex,
              let cloudHalf = hexDecode(cloudHex),
              cloudHalf.count == 32 else {
            throw CloudBackupKeyError.corruptEnvelope("Missing or invalid Cloud Half.")
        }
        let personalHalf = try parsePersonalHalfCode(personalHalfCode)
        let wrapKey = deriveSplitWrappingKey(cloudHalf32: cloudHalf, personalHalf20: personalHalf)
        return try openEnvelope(envelope: envelope, expectedMode: .split2Of2ZeroApple, wrappingKey32: wrapKey)
    }

    public static func readEnvelope(in folderURL: URL) throws -> CloudBackupKeyEnvelope? {
        let path = folderURL.appending(path: backupKeyFilename)
        guard FileManager.default.fileExists(atPath: path.path(percentEncoded: false)) else {
            return nil
        }
        let attrs = try FileManager.default.attributesOfItem(atPath: path.path(percentEncoded: false))
        if let size = attrs[.size] as? Int, size > maxKeyFileBytes {
            throw CloudBackupKeyError.fileTooLarge
        }
        let raw = try Data(contentsOf: path)
        do {
            return try JSONDecoder().decode(CloudBackupKeyEnvelope.self, from: raw)
        } catch {
            throw CloudBackupKeyError.corruptEnvelope(error.localizedDescription)
        }
    }

    public static func writeEnvelopeAndTrustCard(
        in folderURL: URL,
        envelope: CloudBackupKeyEnvelope,
        lastVerifiedUTC: String
    ) throws {
        try FileManager.default.createDirectory(at: folderURL, withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        let json = try encoder.encode(envelope)
        try json.write(to: folderURL.appending(path: backupKeyFilename), options: .atomic)

        let html = renderTrustCardHTML(envelope: envelope, lastVerifiedUTC: lastVerifiedUTC)
        try Data(html.utf8).write(to: folderURL.appending(path: trustCardFilename), options: .atomic)
    }

    public static func refreshTrustCardIfPresent(in folderURL: URL, lastVerifiedUTC: String) {
        guard let env = try? readEnvelope(in: folderURL) else { return }
        let html = renderTrustCardHTML(envelope: env, lastVerifiedUTC: lastVerifiedUTC)
        try? Data(html.utf8).write(to: folderURL.appending(path: trustCardFilename), options: .atomic)
    }

    public static func removeEnvelopeAndTrustCard(in folderURL: URL) {
        try? FileManager.default.removeItem(at: folderURL.appending(path: backupKeyFilename))
        try? FileManager.default.removeItem(at: folderURL.appending(path: trustCardFilename))
    }

    /// Renders a self-contained, zero-network, zero-secret offline Trust & Recovery Card
    /// (`Vahren-Backup-Key.html`) matching macOS `vahren-sync`.
    public static func renderTrustCardHTML(
        envelope: CloudBackupKeyEnvelope,
        lastVerifiedUTC: String
    ) -> String {
        let isKeychain = envelope.mode == .icloudKeychainE2ee
        let badgeClass = isKeychain ? "badge-emerald" : "badge-gold"
        let badgeLabel = isKeychain ? "iCloud Keychain E2EE · Verified" : "2-of-2 Split Key · Zero Apple Keychain"
        let modeTitle = isKeychain
            ? "Locked with Apple iCloud Keychain (End-to-End Encrypted)"
            : "Locked with 2-of-2 Split Key (Zero Apple Keychain Dependency)"
        let modeDesc = isKeychain
            ? "This folder holds your encrypted vault and your locked Backup Key (<code>Vahren-Backup-Key.vahren-key</code>) for Mac and iPhone. Standard iCloud Drive holds zero readable notes and zero unlock keys. Your random 256-bit unlock key lives separately in Apple's end-to-end encrypted iCloud Keychain, protected by your Mac or iPhone passcode."
            : "This folder holds your encrypted vault and only the 256-bit Cloud Half inside <code>Vahren-Backup-Key.vahren-key</code> for Mac and iPhone. By itself, this folder reveals zero readable notes and is missing your 160-bit Personal Half (<code>VHRN-K2-...</code>)."
        let step3 = isKeychain
            ? "Click or tap <strong>Restore &amp; Unlock with iCloud Keychain</strong> and confirm with Face ID, Touch ID, or your device passcode. Make sure <strong>Settings &rarr; Apple Account &rarr; iCloud &rarr; Passwords &amp; Keychain</strong> is turned on."
            : "Click or tap <strong>Restore from iCloud Drive (2-of-2 Split Key)</strong> and paste your saved <code>VHRN-K2-...</code> Personal Half from Apple Passwords, 1Password, or your printed wallet card."

        return """
        <!DOCTYPE html>
        <html lang="en">
        <head>
        <meta charset="UTF-8" />
        <meta name="viewport" content="width=device-width, initial-scale=1.0" />
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:;" />
        <title>Vahren Backup Key · Trust &amp; Recovery Card</title>
        <style>
          body { margin: 0; background: #f6f2ea; color: #1a1815; font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif; line-height: 1.6; padding: 32px 18px 56px; }
          .card { max-width: 740px; margin: 0 auto; background: #fff; border: 1px solid #dfd6c7; border-radius: 18px; padding: 30px; }
          .top { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 12px; border-bottom: 1px solid #dfd6c7; padding-bottom: 18px; margin-bottom: 20px; }
          h1 { margin: 0; font-family: "New York", Georgia, serif; font-size: 24px; }
          .sub { margin: 2px 0 0; font-size: 13px; color: #6e665a; }
          .badge { padding: 6px 12px; border-radius: 999px; font-size: 12.5px; font-weight: 600; }
          .badge-emerald { background: #ecfdf5; color: #0f766e; border: 1px solid rgba(15,118,110,0.25); }
          .badge-gold { background: #fdf6e4; color: #9a6b16; border: 1px solid rgba(154,107,22,0.28); }
          .box { background: #faf7f1; border: 1px solid #dfd6c7; border-radius: 12px; padding: 16px 18px; margin-bottom: 20px; }
          .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 10px; margin-bottom: 22px; }
          .cell { background: #faf7f1; border: 1px solid #dfd6c7; border-radius: 10px; padding: 10px 12px; }
          .lbl { font-size: 11px; text-transform: uppercase; letter-spacing: 0.06em; color: #6e665a; }
          .val { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 13px; font-weight: 600; word-break: break-all; }
          code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12.5px; background: #efeae0; padding: 2px 5px; border-radius: 4px; }
          .notice { font-size: 13px; color: #6e665a; border-top: 1px solid #dfd6c7; padding-top: 14px; }
        </style>
        </head>
        <body>
          <main class="card">
            <div class="top">
              <div>
                <h1>Vahren Backup Key</h1>
                <p class="sub">Zero-Trust Offline Trust &amp; Recovery Card</p>
              </div>
              <span class="badge \(badgeClass)">\(badgeLabel)</span>
            </div>
            <section class="box">
              <h2 style="margin:0 0 8px;font-size:16px;">\(modeTitle)</h2>
              <p style="margin:0;font-size:14px;color:#4c463d;">\(modeDesc)</p>
            </section>
            <div class="grid">
              <div class="cell"><div class="lbl">Vault Fingerprint</div><div class="val">\(htmlEsc(envelope.vaultFingerprint))</div></div>
              <div class="cell"><div class="lbl">Backup Key ID</div><div class="val">\(htmlEsc(envelope.keyId))</div></div>
              <div class="cell"><div class="lbl">Last Verified Sync (UTC)</div><div class="val">\(htmlEsc(lastVerifiedUTC))</div></div>
            </div>
            <h3 style="margin:0 0 10px;font-family:'New York',Georgia,serif;">How to Restore on a Mac or iPhone</h3>
            <ol style="margin:0 0 20px;padding-left:20px;color:#4c463d;font-size:14.5px;">
              <li><strong>Install Vahren</strong> on your Mac from <a href="https://vahren.rall.digital">vahren.rall.digital</a> or open Vahren on your iPhone.</li>
              <li><strong>Open Vahren</strong> while signed into iCloud Drive. Vahren automatically detects this shared folder (<code>Vahren-Backup-Key.vahren-key</code> and encrypted sync frames).</li>
              <li>\(step3)</li>
            </ol>
            <div class="notice">
              <strong>Zero Plaintext Secrets in This File:</strong> This HTML card contains no passwords, no recovery words, and no decryption keys. It makes zero network requests.<br/>
              Envelope: <code>\(htmlEsc(envelope.format))</code> · Cipher: <code>XChaCha20-Poly1305</code> + <code>BLAKE3</code> AAD · Key Created: <code>\(htmlEsc(envelope.createdAtUtc))</code>
            </div>
          </main>
        </body>
        </html>
        """
    }

    // MARK: - Internal Helpers

    private static func sealEnvelope(
        mode: CloudBackupKeyMode,
        vaultFingerprint: String,
        cloudHalfHex: String?,
        wrappingKey32: Data,
        primaryRoot: Data,
        secondaryRoot: Data
    ) throws -> CloudBackupKeyEnvelope {
        guard primaryRoot.count == 32, secondaryRoot.count == 32, wrappingKey32.count == 32 else {
            throw CloudBackupKeyError.invalidRootLength
        }
        let keyId = hexEncode(randomBytes(count: 8))
        let nonce = randomBytes(count: 24)
        var roots64 = Data(capacity: 64)
        roots64.append(primaryRoot)
        roots64.append(secondaryRoot)

        let aad = buildEnvelopeAAD(mode: mode, keyId: keyId, vaultFingerprint: vaultFingerprint)
        let wrapped = try XChaCha20Poly1305Cipher.seal(
            plaintext: roots64,
            key: wrappingKey32,
            nonce24: nonce,
            authenticating: aad
        )

        return CloudBackupKeyEnvelope(
            format: formatV1,
            mode: mode,
            keyId: keyId,
            vaultFingerprint: vaultFingerprint,
            createdAtUtc: iso8601UTC(Date()),
            cloudHalfHex: cloudHalfHex,
            nonceHex: hexEncode(nonce),
            wrappedRootsHex: hexEncode(wrapped)
        )
    }

    private static func openEnvelope(
        envelope: CloudBackupKeyEnvelope,
        expectedMode: CloudBackupKeyMode,
        wrappingKey32: Data
    ) throws -> (primaryRoot: Data, secondaryRoot: Data) {
        guard envelope.format == formatV1 else {
            throw CloudBackupKeyError.unsupportedFormat(envelope.format)
        }
        guard envelope.mode == expectedMode else {
            throw CloudBackupKeyError.modeMismatch
        }
        guard wrappingKey32.count == 32 else {
            throw CloudBackupKeyError.invalidRootLength
        }
        guard let nonce = hexDecode(envelope.nonceHex), nonce.count == 24 else {
            throw CloudBackupKeyError.corruptEnvelope("Invalid nonce.")
        }
        guard let ct = hexDecode(envelope.wrappedRootsHex), ct.count == 64 + 16 else {
            throw CloudBackupKeyError.corruptEnvelope("Invalid ciphertext length.")
        }

        let aad = buildEnvelopeAAD(
            mode: envelope.mode,
            keyId: envelope.keyId,
            vaultFingerprint: envelope.vaultFingerprint
        )
        let plain: Data
        do {
            plain = try XChaCha20Poly1305Cipher.open(
                ciphertextWithTag: ct,
                key: wrappingKey32,
                nonce24: nonce,
                authenticating: aad
            )
        } catch {
            throw CloudBackupKeyError.authenticationFailed
        }
        guard plain.count == 64 else {
            throw CloudBackupKeyError.corruptEnvelope("Unexpected unwrapped root length.")
        }
        let primary = Data(plain[0..<32])
        let secondary = Data(plain[32..<64])
        let actualFP = try computeVaultFingerprint(primaryRoot: primary, secondaryRoot: secondary)
        guard actualFP == envelope.vaultFingerprint else {
            throw CloudBackupKeyError.fingerprintMismatch
        }
        return (primary, secondary)
    }

    private static func crockfordDecodeChar(_ ch: Character) -> UInt8? {
        let norm: Character
        switch ch {
        case "O": norm = "0"
        case "I", "L": norm = "1"
        default: norm = ch
        }
        guard let ascii = norm.asciiValue,
              let idx = crockfordAlphabet.firstIndex(of: ascii) else {
            return nil
        }
        return UInt8(idx)
    }

    private static func randomBytes(count: Int) -> Data {
        var bytes = Data(count: count)
        let status = bytes.withUnsafeMutableBytes { ptr in
            SecRandomCopyBytes(kSecRandomDefault, count, ptr.baseAddress!)
        }
        precondition(status == errSecSuccess, "CSPRNG unavailable")
        return bytes
    }

    public static func hexEncode(_ data: Data) -> String {
        data.map { String(format: "%02x", $0) }.joined()
    }

    public static func hexDecode(_ hex: String) -> Data? {
        let chars = Array(hex.utf8)
        guard chars.count % 2 == 0 else { return nil }
        var out = Data(capacity: chars.count / 2)
        var i = 0
        while i < chars.count {
            guard let hi = hexNibble(chars[i]), let lo = hexNibble(chars[i + 1]) else {
                return nil
            }
            out.append((hi << 4) | lo)
            i += 2
        }
        return out
    }

    private static func hexNibble(_ c: UInt8) -> UInt8? {
        switch c {
        case 48...57: return c - 48
        case 65...70: return c - 65 + 10
        case 97...102: return c - 97 + 10
        default: return nil
        }
    }

    public static func iso8601UTC(_ date: Date) -> String {
        let fmt = ISO8601DateFormatter()
        fmt.formatOptions = [.withInternetDateTime]
        fmt.timeZone = TimeZone(secondsFromGMT: 0)
        return fmt.string(from: date)
    }

    private static func htmlEsc(_ s: String) -> String {
        s.replacingOccurrences(of: "&", with: "&amp;")
            .replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;")
            .replacingOccurrences(of: "\"", with: "&quot;")
    }
}
