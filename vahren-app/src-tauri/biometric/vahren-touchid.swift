import Foundation
import LocalAuthentication
import Security

// Native macOS Touch ID + Keychain helper for Vahren v0.2.
// Constitutional Lockdown (Cmd+Shift+L) calls `purge <account>` to immediately delete
// the Keychain entry via SecItemDelete so memorized-passphrase protection holds.

let serviceName = "digital.rall.vahren.touchid"

func jsonOut(_ dict: [String: Any]) {
    if let data = try? JSONSerialization.data(withJSONObject: dict, options: []),
       let str = String(data: data, encoding: .utf8) {
        print(str)
    }
}

func keychainExists(account: String) -> Bool {
    let query: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: serviceName,
        kSecAttrAccount as String: account,
        kSecMatchLimit as String: kSecMatchLimitOne,
        kSecReturnAttributes as String: true,
    ]
    return SecItemCopyMatching(query as CFDictionary, nil) == errSecSuccess
}

func keychainDelete(account: String) {
    let query: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: serviceName,
        kSecAttrAccount as String: account,
    ]
    SecItemDelete(query as CFDictionary)
}

func keychainStore(account: String, secret: Data) -> OSStatus {
    keychainDelete(account: account)
    let query: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: serviceName,
        kSecAttrAccount as String: account,
        kSecValueData as String: secret,
        kSecAttrAccessible as String: kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
    ]
    return SecItemAdd(query as CFDictionary, nil)
}

func keychainRead(account: String) -> String? {
    let query: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: serviceName,
        kSecAttrAccount as String: account,
        kSecReturnData as String: true,
        kSecMatchLimit as String: kSecMatchLimitOne,
    ]
    var item: CFTypeRef?
    let status = SecItemCopyMatching(query as CFDictionary, &item)
    guard status == errSecSuccess, let data = item as? Data else { return nil }
    return String(data: data, encoding: .utf8)
}

func evaluateBiometrics(reason: String) -> (Bool, String) {
    let ctx = LAContext()
    ctx.localizedFallbackTitle = "Use Passphrase"
    var err: NSError?
    guard ctx.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &err) else {
        return (false, err?.localizedDescription ?? "Touch ID is unavailable on this Mac.")
    }
    let sem = DispatchSemaphore(value: 0)
    var ok = false
    var msg = ""
    ctx.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: reason) { success, evalErr in
        ok = success
        msg = evalErr?.localizedDescription ?? ""
        sem.signal()
    }
    sem.wait()
    return (ok, msg)
}

let args = CommandLine.arguments
let cmd = args.count > 1 ? args[1] : "status"
let account = args.count > 2 ? args[2] : "default"

switch cmd {
case "status":
    let ctx = LAContext()
    var err: NSError?
    let enrolled = ctx.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &err)
    let enabled = keychainExists(account: account)
    let hardware = ctx.biometryType != .none
    let detail = enrolled
        ? (enabled ? "Touch ID Quick-Unlock active (hardware-purged on Lockdown)." : "Touch ID ready to enable.")
        : (err?.localizedDescription ?? "Touch ID not enrolled in macOS System Settings.")
    jsonOut([
        "supported": hardware,
        "enrolled": enrolled,
        "enabled": enabled && enrolled,
        "detail": detail,
    ])

case "enable":
    let stdinData = FileHandle.standardInput.readDataToEndOfFile()
    let trimmed = String(data: stdinData, encoding: .utf8)?.trimmingCharacters(in: .newlines) ?? ""
    guard !trimmed.isEmpty, let secretData = trimmed.data(using: .utf8) else {
        fputs("Empty passphrase received on stdin\n", stderr)
        exit(2)
    }
    let (ok, msg) = evaluateBiometrics(reason: "Enable Touch ID Quick-Unlock for Vahren")
    guard ok else {
        fputs("Touch ID cancelled or failed: \(msg)\n", stderr)
        exit(3)
    }
    let status = keychainStore(account: account, secret: secretData)
    guard status == errSecSuccess else {
        fputs("macOS Keychain store failed (OSStatus \(status))\n", stderr)
        exit(4)
    }
    jsonOut(["ok": true])

case "unlock":
    guard keychainExists(account: account) else {
        fputs("Touch ID is not enabled for this vault.\n", stderr)
        exit(5)
    }
    let (ok, msg) = evaluateBiometrics(reason: "Unlock your Vahren sanctuary")
    guard ok else {
        fputs("Touch ID verification failed: \(msg)\n", stderr)
        exit(6)
    }
    guard let secret = keychainRead(account: account) else {
        fputs("Keychain entry missing or locked.\n", stderr)
        exit(7)
    }
    print(secret, terminator: "")

case "purge":
    keychainDelete(account: account)
    jsonOut(["purged": true])

default:
    fputs("Unknown command: \(cmd)\n", stderr)
    exit(1)
}
