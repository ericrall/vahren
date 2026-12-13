import Foundation

/// Wire magic matching `vahren-vault/src/pbee_remote.rs` (`VHRNTK01 || mac_key[32] || pad_share`).
public let vahrenTokenShareMagic = Data("VHRNTK01".utf8)

public enum ProximityPresenceError: Error, LocalizedError, Sendable, Equatable {
    case locked
    case outOfRange
    case invalidSlotId
    case invalidTokenHeader
    case slotNotFound
    case lengthMismatch

    public var errorDescription: String? {
        switch self {
        case .locked:
            return "Unlock your iPhone companion with Face ID or Touch ID before releasing presence shares."
        case .outOfRange:
            return "iPhone is outside arm's-reach proximity range; Mac holds 0 bits alone."
        case .invalidSlotId:
            return "Presence slot identifier must be 16 to 128 ASCII hex characters."
        case .invalidTokenHeader:
            return "Token share payload must begin with the VHRNTK01 header and 32-byte MAC key."
        case .slotNotFound:
            return "Matching second-half presence share not found on this iPhone."
        case .lengthMismatch:
            return "Node share and token pad lengths do not match."
        }
    }
}

/// Zero-dongle iPhone second-half holder (`S_token`) for Vahren two-half physical splitting.
///
/// Holds opaque `VHRNTK01` one-time-pad shares on the user's iPhone (gated by biometric unlock
/// and arm's-reach UWB / BLE proximity range) and speaks the same `/v1/pbee/{slot_hex}` wire
/// payload format as `vahren-vault` and `vahren-node`.
public actor ProximityPresenceKey {
    public let maxRangeMeters: Double
    private var sessionUnlocked: Bool = false
    private var slots: [String: Data] = [:]

    public init(maxRangeMeters: Double = 1.5) {
        self.maxRangeMeters = maxRangeMeters
    }

    public func isSessionUnlocked() -> Bool {
        sessionUnlocked
    }

    public func slotCount() -> Int {
        slots.count
    }

    public func unlockSession(biometricVerified: Bool) throws {
        guard biometricVerified else {
            sessionUnlocked = false
            throw ProximityPresenceError.locked
        }
        sessionUnlocked = true
    }

    public func lockSession() {
        sessionUnlocked = false
    }

    public func storeSlot(slotHex: String, tokenBlob: Data) throws {
        guard sessionUnlocked else { throw ProximityPresenceError.locked }
        try Self.validateSlotHex(slotHex)
        try Self.validateTokenBlob(tokenBlob)
        slots[slotHex.lowercased()] = tokenBlob
    }

    /// Releases an `S_token` share to a paired Mac ONLY when biometrically unlocked and within
    /// finite arm's-reach proximity (`0 <= distanceMeters <= maxRangeMeters`).
    public func releaseSlot(slotHex: String, distanceMeters: Double) throws -> Data {
        guard sessionUnlocked else { throw ProximityPresenceError.locked }
        guard distanceMeters.isFinite, distanceMeters >= 0.0, distanceMeters <= maxRangeMeters else {
            throw ProximityPresenceError.outOfRange
        }
        try Self.validateSlotHex(slotHex)
        guard let blob = slots[slotHex.lowercased()] else {
            throw ProximityPresenceError.slotNotFound
        }
        return blob
    }

    public func deleteSlot(slotHex: String) throws -> Bool {
        guard sessionUnlocked else { throw ProximityPresenceError.locked }
        try Self.validateSlotHex(slotHex)
        return slots.removeValue(forKey: slotHex.lowercased()) != nil
    }

    public static func validateSlotHex(_ slotHex: String) throws {
        guard slotHex.count >= 16, slotHex.count <= 128 else {
            throw ProximityPresenceError.invalidSlotId
        }
        for scalar in slotHex.unicodeScalars {
            let v = scalar.value
            let isHex = (v >= 48 && v <= 57) || (v >= 65 && v <= 70) || (v >= 97 && v <= 102)
            if !isHex {
                throw ProximityPresenceError.invalidSlotId
            }
        }
    }

    public static func validateTokenBlob(_ blob: Data) throws {
        guard blob.count > 40, blob.prefix(8) == vahrenTokenShareMagic else {
            throw ProximityPresenceError.invalidTokenHeader
        }
    }

    /// Combines a Mac `S_node` ciphertext share with a `VHRNTK01` `S_token` blob in volatile RAM.
    public static func xorCombine(nodeShare: Data, tokenBlob: Data) throws -> Data {
        try validateTokenBlob(tokenBlob)
        let padShare = tokenBlob.subdata(in: 40..<tokenBlob.count)
        guard padShare.count == nodeShare.count else {
            throw ProximityPresenceError.lengthMismatch
        }
        var out = Data(count: nodeShare.count)
        for i in 0..<nodeShare.count {
            out[i] = nodeShare[i] ^ padShare[i]
        }
        return out
    }
}
