#import <Foundation/Foundation.h>
#import <LocalAuthentication/LocalAuthentication.h>
#import <Security/Security.h>
#include <stdint.h>
#include <string.h>

// In-process macOS Data Protection Keychain (.biometryCurrentSet) KEK bridge for Vahren.
//
// Security properties:
//   - Stores ONLY a random 32-byte KEK (never the user's memorized passphrase).
//   - Enforces kSecUseDataProtectionKeychain = @YES + kSecAccessControlBiometryCurrentSet
//     so macOS secd / Secure Enclave itself gates read access on current-set Touch ID and
//     isolates the item to this signed bundle's keychain access group.
//   - NEVER falls back to the unguarded legacy login Keychain when entitlements are absent.
//   - Purge calls SecItemDelete on both the v2 Data Protection KEK and any legacy v1 item.

static NSString *const kServiceV2 = @"digital.rall.vahren.touchid.kek.v2";
static NSString *const kLegacyServiceV1 = @"digital.rall.vahren.touchid";

static void write_cstr(char *buf, size_t cap, NSString *text) {
    if (!buf || cap == 0) {
        return;
    }
    const char *utf8 = text ? [text UTF8String] : "";
    if (!utf8) {
        utf8 = "";
    }
    strlcpy(buf, utf8, cap);
}

static void delete_legacy_v1(NSString *acct) {
    NSDictionary *legacyQuery = @{
        (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
        (__bridge id)kSecAttrService : kLegacyServiceV1,
        (__bridge id)kSecAttrAccount : acct,
    };
    SecItemDelete((__bridge CFDictionaryRef)legacyQuery);
}

static OSStatus delete_dp_v2(NSString *acct) {
    NSDictionary *dpQuery = @{
        (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
        (__bridge id)kSecAttrService : kServiceV2,
        (__bridge id)kSecAttrAccount : acct,
        (__bridge id)kSecUseDataProtectionKeychain : @YES,
    };
    return SecItemDelete((__bridge CFDictionaryRef)dpQuery);
}

int32_t vahren_dpkc_purge(const char *account) {
    @autoreleasepool {
        NSString *acct = account ? [NSString stringWithUTF8String:account] : @"default";
        if (!acct) {
            return -1;
        }
        OSStatus st = delete_dp_v2(acct);
        delete_legacy_v1(acct);
        if (st == errSecSuccess || st == errSecItemNotFound) {
            return 0;
        }
        return (int32_t)st;
    }
}

int32_t vahren_dpkc_status(
    const char *account,
    int32_t *out_supported,
    int32_t *out_enrolled,
    int32_t *out_entitled,
    int32_t *out_enabled,
    char *detail_buf,
    size_t detail_cap
) {
    @autoreleasepool {
        NSString *acct = account ? [NSString stringWithUTF8String:account] : @"default";
        if (!acct) {
            write_cstr(detail_buf, detail_cap, @"Invalid UTF-8 vault account identifier.");
            return -1;
        }
        LAContext *ctx = [[LAContext alloc] init];
        NSError *laErr = nil;
        BOOL enrolled = [ctx canEvaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics error:&laErr];
        BOOL hardware = (ctx.biometryType != LABiometryTypeNone);

        // Non-interactive probe of the Data Protection Keychain (never shows Touch ID UI).
        LAContext *probeCtx = [[LAContext alloc] init];
        probeCtx.interactionNotAllowed = YES;
        NSDictionary *query = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kServiceV2,
            (__bridge id)kSecAttrAccount : acct,
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecMatchLimit : (__bridge id)kSecMatchLimitOne,
            (__bridge id)kSecReturnAttributes : @YES,
            (__bridge id)kSecUseAuthenticationContext : probeCtx,
        };
        CFTypeRef attrs = NULL;
        OSStatus st = SecItemCopyMatching((__bridge CFDictionaryRef)query, &attrs);
        if (attrs != NULL) {
            CFRelease(attrs);
        }

        BOOL entitled = (st == errSecSuccess || st == errSecItemNotFound || st == errSecInteractionNotAllowed);
        BOOL itemPresent = (st == errSecSuccess || st == errSecInteractionNotAllowed);

        if (out_supported) *out_supported = hardware ? 1 : 0;
        if (out_enrolled) *out_enrolled = enrolled ? 1 : 0;
        if (out_entitled) *out_entitled = entitled ? 1 : 0;
        if (out_enabled) *out_enabled = (enrolled && entitled && itemPresent) ? 1 : 0;

        NSString *detail;
        if (!hardware) {
            detail = @"Touch ID hardware is not present on this Mac.";
        } else if (!enrolled) {
            detail = laErr.localizedDescription ?: @"Touch ID is not enrolled in macOS System Settings.";
        } else if (!entitled) {
            detail = @"Touch ID requires a signed macOS Vahren.app bundle with Data Protection Keychain entitlements (refusing insecure login Keychain fallback).";
        } else if (itemPresent) {
            detail = @"Biometry-gated Keychain KEK active (.biometryCurrentSet; revoked via SecItemDelete on Lockdown).";
        } else {
            detail = @"Touch ID ready (stores a random 32-byte KEK behind .biometryCurrentSet; raw passphrase is never stored).";
        }
        write_cstr(detail_buf, detail_cap, detail);
        return 0;
    }
}

int32_t vahren_dpkc_store_kek(
    const char *account,
    const uint8_t *kek_32,
    const char *reason,
    char *err_buf,
    size_t err_cap
) {
    @autoreleasepool {
        if (!account || !kek_32) {
            write_cstr(err_buf, err_cap, @"Invalid arguments for Keychain KEK storage.");
            return -1;
        }
        NSString *acct = [NSString stringWithUTF8String:account];
        NSString *prompt = reason ? [NSString stringWithUTF8String:reason] : @"Enable Touch ID Quick-Unlock for Vahren";
        if (!acct || !prompt) {
            write_cstr(err_buf, err_cap, @"Invalid UTF-8 arguments for Keychain KEK storage.");
            return -1;
        }

        // Confirm current biometric enrollment interactively before enrolling the KEK.
        LAContext *ctx = [[LAContext alloc] init];
        ctx.localizedFallbackTitle = @"Use Passphrase";
        NSError *laErr = nil;
        if (![ctx canEvaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics error:&laErr]) {
            write_cstr(err_buf, err_cap, laErr.localizedDescription ?: @"Touch ID is unavailable on this Mac.");
            return -2;
        }

        dispatch_semaphore_t sem = dispatch_semaphore_create(0);
        __block BOOL authOk = NO;
        __block NSString *authMsg = @"";
        [ctx evaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics
            localizedReason:prompt
                      reply:^(BOOL success, NSError * _Nullable error) {
            authOk = success;
            authMsg = error.localizedDescription ?: @"";
            dispatch_semaphore_signal(sem);
        }];
        dispatch_semaphore_wait(sem, DISPATCH_TIME_FOREVER);

        if (!authOk) {
            write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"Touch ID cancelled or failed: %@", authMsg]);
            return -3;
        }

        CFErrorRef acErr = NULL;
        SecAccessControlRef ac = SecAccessControlCreateWithFlags(
            kCFAllocatorDefault,
            kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
            kSecAccessControlBiometryCurrentSet,
            &acErr
        );
        if (!ac) {
            NSString *msg = acErr ? [(__bridge NSError *)acErr localizedDescription] : @"Failed creating .biometryCurrentSet access control.";
            if (acErr) CFRelease(acErr);
            write_cstr(err_buf, err_cap, msg);
            return -4;
        }

        // Remove any prior v2 KEK or legacy v1 plaintext login-keychain entry only after ac succeeds.
        delete_dp_v2(acct);
        delete_legacy_v1(acct);

        NSMutableData *secretData = [NSMutableData dataWithBytes:kek_32 length:32];
        NSDictionary *addQuery = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kServiceV2,
            (__bridge id)kSecAttrAccount : acct,
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecAttrAccessControl : (__bridge id)ac,
            (__bridge id)kSecValueData : secretData,
        };
        OSStatus status = SecItemAdd((__bridge CFDictionaryRef)addQuery, NULL);
        memset_s(secretData.mutableBytes, secretData.length, 0, secretData.length);
        CFRelease(ac);

        if (status == errSecMissingEntitlement) {
            write_cstr(err_buf, err_cap, @"Data Protection Keychain entitlement missing (-34018). Launch the signed Vahren.app bundle to enable Touch ID.");
            return (int32_t)status;
        }
        if (status != errSecSuccess) {
            write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"macOS Data Protection Keychain store failed (OSStatus %d).", (int)status]);
            return (int32_t)status;
        }
        return 0;
    }
}

int32_t vahren_dpkc_read_kek(
    const char *account,
    const char *reason,
    uint8_t *out_kek_32,
    char *err_buf,
    size_t err_cap
) {
    @autoreleasepool {
        if (!account || !out_kek_32) {
            write_cstr(err_buf, err_cap, @"Invalid arguments for Keychain KEK read.");
            return -1;
        }
        NSString *acct = [NSString stringWithUTF8String:account];
        NSString *prompt = reason ? [NSString stringWithUTF8String:reason] : @"Unlock your Vahren sanctuary";
        if (!acct || !prompt) {
            write_cstr(err_buf, err_cap, @"Invalid UTF-8 arguments for Keychain KEK read.");
            return -1;
        }

        // Pass LAContext directly into SecItemCopyMatching so macOS secd enforces
        // .biometryCurrentSet hardware gating before decrypting kSecValueData.
        LAContext *ctx = [[LAContext alloc] init];
        ctx.localizedReason = prompt;
        ctx.localizedFallbackTitle = @"Use Passphrase";

        NSDictionary *query = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kServiceV2,
            (__bridge id)kSecAttrAccount : acct,
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecUseAuthenticationContext : ctx,
            (__bridge id)kSecReturnData : @YES,
            (__bridge id)kSecMatchLimit : (__bridge id)kSecMatchLimitOne,
        };

        CFTypeRef result = NULL;
        OSStatus status = SecItemCopyMatching((__bridge CFDictionaryRef)query, &result);
        if (status != errSecSuccess || result == NULL) {
            if (result != NULL) CFRelease(result);
            if (status == errSecUserCanceled) {
                write_cstr(err_buf, err_cap, @"Touch ID authentication cancelled.");
            } else if (status == errSecItemNotFound) {
                write_cstr(err_buf, err_cap, @"Touch ID KEK not found (re-enable Touch ID in Settings or unlock with passphrase).");
            } else if (status == errSecAuthFailed) {
                write_cstr(err_buf, err_cap, @"Touch ID authentication failed or biometric set changed.");
            } else if (status == errSecMissingEntitlement) {
                write_cstr(err_buf, err_cap, @"Data Protection Keychain entitlement missing (-34018).");
            } else {
                write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"Keychain KEK read failed (OSStatus %d).", (int)status]);
            }
            return (int32_t)(status == errSecSuccess ? -5 : status);
        }

        id obj = (__bridge_transfer id)result;
        if (![obj isKindOfClass:[NSData class]]) {
            write_cstr(err_buf, err_cap, @"Keychain KEK entry returned unexpected object type.");
            return -6;
        }
        NSData *data = (NSData *)obj;
        if (data.length != 32) {
            write_cstr(err_buf, err_cap, @"Keychain KEK entry has unexpected byte length.");
            return -6;
        }
        memcpy(out_kek_32, data.bytes, 32);
        return 0;
    }
}
