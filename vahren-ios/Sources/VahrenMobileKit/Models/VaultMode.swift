import Foundation

/// Active cryptographic slot unlocked on device (Real Sanctuary vs. Travel Decoy).
public enum VaultMode: String, Codable, Sendable, Equatable {
    case real
    case decoy
}
