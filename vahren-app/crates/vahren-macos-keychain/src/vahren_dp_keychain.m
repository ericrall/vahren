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
static NSString *const kServiceICloudBackupV1 = @"digital.rall.vahren.icloud.backup.kek.v1";
static NSString *const kServiceICloudDiag = @"digital.rall.vahren.icloud.backup.diag";

// Explicit positive return codes shared with Rust KeychainAuthError (negative codes remain OSStatus).
static const int32_t kDpkcOk = 0;
static const int32_t kDpkcCancelled = 1;
static const int32_t kDpkcUserFallback = 2;
static const int32_t kDpkcBiometryLockout = 3;
static const int32_t kDpkcAuthFailed = 4;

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
    int32_t *out_locked_out,
    int32_t *out_user_presence,
    int32_t *out_entitled,
    int32_t *out_enabled,
    char *detail_buf,
    size_t detail_cap
) {
    @autoreleasepool {
        NSString *acct = account ? [NSString stringWithUTF8String:account] : @"default";
        if (!acct) {
            write_cstr(detail_buf, detail_cap, @"Invalid vault account identifier.");
            return -1;
        }
        LAContext *ctx = [[LAContext alloc] init];
        NSError *laErr = nil;
        BOOL enrolled = [ctx canEvaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics error:&laErr];
        BOOL lockedOut = (!enrolled && laErr != nil && laErr.code == LAErrorBiometryLockout);
        BOOL hardware = (ctx.biometryType != LABiometryTypeNone);

        LAContext *upCtx = [[LAContext alloc] init];
        BOOL userPresence = [upCtx canEvaluatePolicy:LAPolicyDeviceOwnerAuthentication error:nil];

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
        BOOL canAuth = enrolled || lockedOut || userPresence;

        if (out_supported) *out_supported = hardware ? 1 : 0;
        if (out_enrolled) *out_enrolled = (enrolled || lockedOut) ? 1 : 0;
        if (out_locked_out) *out_locked_out = lockedOut ? 1 : 0;
        if (out_user_presence) *out_user_presence = userPresence ? 1 : 0;
        if (out_entitled) *out_entitled = entitled ? 1 : 0;
        if (out_enabled) *out_enabled = (canAuth && entitled && itemPresent) ? 1 : 0;

        NSString *detail;
        if (!entitled) {
            detail = @"Touch ID requires the signed Vahren app bundle from the official download.";
        } else if (lockedOut) {
            detail = @"Touch ID is temporarily locked by macOS after too many attempts. Lock and unlock your Mac, or enter your vault password.";
        } else if (itemPresent && enrolled) {
            detail = @"Uses your Mac's Touch ID to unlock Vahren in a second without storing your password.";
        } else if (itemPresent && userPresence) {
            detail = @"Using your Mac password to unlock until Touch ID is set up in System Settings.";
        } else if (enrolled) {
            detail = @"Touch ID is ready. Uses your Mac's Touch ID to unlock in a second without storing your password.";
        } else if (userPresence) {
            detail = hardware
                ? @"Touch ID is not set up in macOS System Settings yet. Vahren can use your Mac password now and switch to Touch ID once set up."
                : @"Mac Unlock is ready on this Mac without storing your vault password.";
        } else if (!hardware) {
            detail = @"Touch ID hardware is not present on this Mac.";
        } else {
            detail = laErr.localizedDescription ?: @"Touch ID is not set up in macOS System Settings.";
        }
        write_cstr(detail_buf, detail_cap, detail);
        return kDpkcOk;
    }
}

int32_t vahren_dpkc_store_kek(
    const char *account,
    const uint8_t *kek_32,
    const char *reason,
    const char *fallback_title,
    char *err_buf,
    size_t err_cap
) {
    @autoreleasepool {
        if (!account || !kek_32) {
            write_cstr(err_buf, err_cap, @"Invalid arguments for Touch ID setup.");
            return -1;
        }
        NSString *acct = [NSString stringWithUTF8String:account];
        NSString *prompt = reason ? [NSString stringWithUTF8String:reason] : @"turn on Touch ID unlock for Vahren";
        NSString *fbTitle = fallback_title ? [NSString stringWithUTF8String:fallback_title] : @"";
        if (!acct || !prompt) {
            write_cstr(err_buf, err_cap, @"Invalid UTF-8 arguments for Touch ID setup.");
            return -1;
        }

        // Prefer strict .biometryCurrentSet when Touch ID is enrolled; otherwise use
        // .userPresence so onboarding works immediately even before a fingerprint is enrolled or in clamshell mode.
        LAContext *ctx = [[LAContext alloc] init];
        NSError *laErr = nil;
        BOOL useStrictBiometry = [ctx canEvaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics error:&laErr];
        if (!useStrictBiometry && laErr != nil && laErr.code == LAErrorBiometryLockout) {
            write_cstr(err_buf, err_cap, @"Touch ID is temporarily locked by macOS after too many attempts. Lock and unlock your Mac, then try again.");
            return kDpkcBiometryLockout;
        }
        LAPolicy policy = LAPolicyDeviceOwnerAuthenticationWithBiometrics;
        SecAccessControlCreateFlags acFlags = kSecAccessControlBiometryCurrentSet;

        if (useStrictBiometry) {
            ctx.localizedFallbackTitle = fbTitle ?: @"";
        } else {
            LAContext *fallbackCtx = [[LAContext alloc] init];
            NSError *upErr = nil;
            if (![fallbackCtx canEvaluatePolicy:LAPolicyDeviceOwnerAuthentication error:&upErr]) {
                write_cstr(err_buf, err_cap, laErr.localizedDescription ?: upErr.localizedDescription ?: @"Touch ID and Mac Unlock are unavailable on this Mac.");
                return -2;
            }
            ctx = fallbackCtx;
            policy = LAPolicyDeviceOwnerAuthentication;
            acFlags = kSecAccessControlUserPresence;
        }

        dispatch_semaphore_t sem = dispatch_semaphore_create(0);
        __block BOOL authOk = NO;
        __block NSError *authErr = nil;
        [ctx evaluatePolicy:policy
            localizedReason:prompt
                      reply:^(BOOL success, NSError * _Nullable error) {
            authOk = success;
            authErr = error;
            dispatch_semaphore_signal(sem);
        }];
        dispatch_semaphore_wait(sem, DISPATCH_TIME_FOREVER);

        if (!authOk) {
            if (authErr.code == LAErrorUserCancel || authErr.code == LAErrorSystemCancel || authErr.code == LAErrorAppCancel) {
                write_cstr(err_buf, err_cap, @"Touch ID cancelled.");
                return kDpkcCancelled;
            }
            if (authErr.code == LAErrorUserFallback) {
                write_cstr(err_buf, err_cap, @"Use Password");
                return kDpkcUserFallback;
            }
            if (authErr.code == LAErrorBiometryLockout) {
                write_cstr(err_buf, err_cap, @"Touch ID is temporarily locked by macOS after too many attempts. Lock and unlock your Mac, then try again.");
                return kDpkcBiometryLockout;
            }
            if (authErr.code == LAErrorAuthenticationFailed) {
                write_cstr(err_buf, err_cap, @"Touch ID did not recognize your fingerprint. Try again or use a password.");
                return kDpkcAuthFailed;
            }
            write_cstr(err_buf, err_cap, authErr.localizedDescription ?: @"Could not verify Touch ID.");
            return -3;
        }

        CFErrorRef acErr = NULL;
        SecAccessControlRef ac = SecAccessControlCreateWithFlags(
            kCFAllocatorDefault,
            kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
            acFlags,
            &acErr
        );
        if (!ac) {
            NSString *msg = acErr ? [(__bridge NSError *)acErr localizedDescription] : @"Could not configure macOS Keychain access control.";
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
            (__bridge id)kSecAttrComment : useStrictBiometry ? @"ac:bio" : @"ac:up",
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecAttrAccessControl : (__bridge id)ac,
            (__bridge id)kSecValueData : secretData,
        };
        OSStatus status = SecItemAdd((__bridge CFDictionaryRef)addQuery, NULL);
        memset_s(secretData.mutableBytes, secretData.length, 0, secretData.length);
        CFRelease(ac);

        if (status == errSecMissingEntitlement) {
            write_cstr(err_buf, err_cap, @"Touch ID requires the signed Vahren app bundle from the official download.");
            return (int32_t)status;
        }
        if (status != errSecSuccess) {
            write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"Could not save Touch ID key to macOS Keychain (code %d).", (int)status]);
            return (int32_t)status;
        }
        return kDpkcOk;
    }
}

int32_t vahren_dpkc_read_kek(
    const char *account,
    const char *reason,
    const char *fallback_title,
    uint8_t *out_kek_32,
    char *err_buf,
    size_t err_cap
) {
    @autoreleasepool {
        if (!account || !out_kek_32) {
            write_cstr(err_buf, err_cap, @"Invalid arguments for Touch ID unlock.");
            return -1;
        }
        NSString *acct = [NSString stringWithUTF8String:account];
        NSString *prompt = reason ? [NSString stringWithUTF8String:reason] : @"unlock your Vahren vault";
        NSString *fbTitle = fallback_title ? [NSString stringWithUTF8String:fallback_title] : @"";
        if (!acct || !prompt) {
            write_cstr(err_buf, err_cap, @"Invalid UTF-8 arguments for Touch ID unlock.");
            return -1;
        }

        // When Touch ID is enrolled on this Mac, evaluate LAPolicyDeviceOwnerAuthenticationWithBiometrics
        // explicitly first so macOS presents the native Touch ID sheet (never defaulting to Mac password)
        // and pass that evaluated LAContext to SecItemCopyMatching with zero double-prompting.
        LAContext *ctx = [[LAContext alloc] init];
        ctx.localizedReason = prompt;
        ctx.localizedFallbackTitle = fbTitle ?: @"";

        NSError *bioCapErr = nil;
        BOOL bioEnrolled = [ctx canEvaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics error:&bioCapErr];
        if (!bioEnrolled && bioCapErr != nil && bioCapErr.code == LAErrorBiometryLockout) {
            write_cstr(err_buf, err_cap, @"Touch ID is temporarily locked after too many attempts. Enter your vault password, or lock and unlock your Mac to re-enable Touch ID.");
            return kDpkcBiometryLockout;
        }
        if (bioEnrolled) {
            dispatch_semaphore_t sem = dispatch_semaphore_create(0);
            __block BOOL authOk = NO;
            __block NSError *authErr = nil;
            [ctx evaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics
                localizedReason:prompt
                          reply:^(BOOL success, NSError * _Nullable error) {
                authOk = success;
                authErr = error;
                dispatch_semaphore_signal(sem);
            }];
            dispatch_semaphore_wait(sem, DISPATCH_TIME_FOREVER);
            if (!authOk) {
                if (authErr.code == LAErrorUserCancel || authErr.code == LAErrorSystemCancel || authErr.code == LAErrorAppCancel) {
                    write_cstr(err_buf, err_cap, @"Touch ID cancelled.");
                    return kDpkcCancelled;
                }
                if (authErr.code == LAErrorUserFallback) {
                    write_cstr(err_buf, err_cap, @"Use Password");
                    return kDpkcUserFallback;
                }
                if (authErr.code == LAErrorBiometryLockout) {
                    write_cstr(err_buf, err_cap, @"Touch ID is temporarily locked after too many attempts. Enter your vault password, or lock and unlock your Mac to re-enable Touch ID.");
                    return kDpkcBiometryLockout;
                }
                if (authErr.code == LAErrorAuthenticationFailed) {
                    write_cstr(err_buf, err_cap, @"Touch ID did not recognize your fingerprint. Try again or enter your password.");
                    return kDpkcAuthFailed;
                }
                write_cstr(err_buf, err_cap, authErr.localizedDescription ?: @"Touch ID could not verify your identity.");
                return kDpkcAuthFailed;
            }
        }

        NSDictionary *query = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kServiceV2,
            (__bridge id)kSecAttrAccount : acct,
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecUseAuthenticationContext : ctx,
            (__bridge id)kSecReturnData : @YES,
            (__bridge id)kSecReturnAttributes : @YES,
            (__bridge id)kSecMatchLimit : (__bridge id)kSecMatchLimitOne,
        };

        CFTypeRef result = NULL;
        OSStatus status = SecItemCopyMatching((__bridge CFDictionaryRef)query, &result);
        if (status != errSecSuccess || result == NULL) {
            if (result != NULL) CFRelease(result);
            if (status == errSecUserCanceled) {
                write_cstr(err_buf, err_cap, @"Touch ID cancelled.");
                return kDpkcCancelled;
            } else if (status == errSecItemNotFound) {
                write_cstr(err_buf, err_cap, @"Touch ID needs to be set up again. Unlock with your password, then turn Touch ID back on in Settings.");
            } else if (status == errSecAuthFailed) {
                write_cstr(err_buf, err_cap, @"Touch ID fingerprints changed or could not be verified. Unlock with your password, then turn Touch ID back on in Settings.");
            } else if (status == errSecMissingEntitlement) {
                write_cstr(err_buf, err_cap, @"Touch ID requires the signed Vahren app bundle from the official download.");
            } else {
                write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"Could not read Touch ID unlock key (code %d).", (int)status]);
            }
            return (int32_t)(status == errSecSuccess ? -5 : status);
        }

        id obj = (__bridge_transfer id)result;
        NSData *data = nil;
        NSString *comment = nil;
        if ([obj isKindOfClass:[NSDictionary class]]) {
            NSDictionary *dict = (NSDictionary *)obj;
            id val = dict[(__bridge id)kSecValueData];
            if ([val isKindOfClass:[NSData class]]) {
                data = (NSData *)val;
            }
            id cmt = dict[(__bridge id)kSecAttrComment];
            if ([cmt isKindOfClass:[NSString class]]) {
                comment = (NSString *)cmt;
            }
        } else if ([obj isKindOfClass:[NSData class]]) {
            data = (NSData *)obj;
        }
        if (!data || data.length != 32) {
            write_cstr(err_buf, err_cap, @"Keychain KEK entry has unexpected byte length.");
            return -6;
        }
        memcpy(out_kek_32, data.bytes, 32);

        // Auto-upgrade any prior .userPresence Keychain item to strict .biometryCurrentSet
        // the moment Touch ID is enrolled and verified on this Mac.
        if (bioEnrolled && ![comment isEqualToString:@"ac:bio"]) {
            CFErrorRef acErr = NULL;
            SecAccessControlRef bioAc = SecAccessControlCreateWithFlags(
                kCFAllocatorDefault,
                kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
                kSecAccessControlBiometryCurrentSet,
                &acErr
            );
            if (bioAc) {
                delete_dp_v2(acct);
                NSMutableData *reSeal = [NSMutableData dataWithBytes:out_kek_32 length:32];
                NSDictionary *reAdd = @{
                    (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
                    (__bridge id)kSecAttrService : kServiceV2,
                    (__bridge id)kSecAttrAccount : acct,
                    (__bridge id)kSecAttrComment : @"ac:bio",
                    (__bridge id)kSecUseDataProtectionKeychain : @YES,
                    (__bridge id)kSecAttrAccessControl : (__bridge id)bioAc,
                    (__bridge id)kSecValueData : reSeal,
                };
                OSStatus reStatus = SecItemAdd((__bridge CFDictionaryRef)reAdd, NULL);
                CFRelease(bioAc);
                if (reStatus != errSecSuccess) {
                    // Restore .userPresence item if strict biometry re-seal failed transiently.
                    CFErrorRef fbErr = NULL;
                    SecAccessControlRef upAc = SecAccessControlCreateWithFlags(
                        kCFAllocatorDefault,
                        kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
                        kSecAccessControlUserPresence,
                        &fbErr
                    );
                    if (upAc) {
                        NSDictionary *restoreAdd = @{
                            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
                            (__bridge id)kSecAttrService : kServiceV2,
                            (__bridge id)kSecAttrAccount : acct,
                            (__bridge id)kSecAttrComment : @"ac:up",
                            (__bridge id)kSecUseDataProtectionKeychain : @YES,
                            (__bridge id)kSecAttrAccessControl : (__bridge id)upAc,
                            (__bridge id)kSecValueData : reSeal,
                        };
                        SecItemAdd((__bridge CFDictionaryRef)restoreAdd, NULL);
                        CFRelease(upAc);
                    } else if (fbErr) {
                        CFRelease(fbErr);
                    }
                }
                memset_s(reSeal.mutableBytes, reSeal.length, 0, reSeal.length);
            } else if (acErr) {
                CFRelease(acErr);
            }
        }
        return 0;
    }
}

// ---------------------------------------------------------------------------
// Synchronizable Apple iCloud Keychain E2EE Backup Key Bridge (v0.10.0)
//
// Stores ONLY a random 32-byte wrapping key K_kc under kSecUseDataProtectionKeychain = @YES
// and kSecAttrSynchronizable = @YES inside this signed bundle's keychain-access-groups.
// Because Apple prohibits combining .biometryCurrentSet with kSecAttrSynchronizable,
// both write and read explicitly enforce LAContext (LAPolicyDeviceOwnerAuthentication)
// owner presence before accessing the Data Protection Keychain item.
// ---------------------------------------------------------------------------

static BOOL evaluate_owner_presence(NSString *prompt, NSString **outErrMsg) {
    // Use LAPolicyDeviceOwnerAuthentication directly so macOS prefers Touch ID when enrolled
    // AND natively switches to Mac login password if the user taps "Use Password" or hits lockout.
    LAContext *ctx = [[LAContext alloc] init];
    NSError *capErr = nil;
    if (![ctx canEvaluatePolicy:LAPolicyDeviceOwnerAuthentication error:&capErr]) {
        if (outErrMsg) {
            *outErrMsg = capErr.localizedDescription ?: @"macOS owner authentication is unavailable.";
        }
        return NO;
    }
    dispatch_semaphore_t sem = dispatch_semaphore_create(0);
    __block BOOL authOk = NO;
    __block NSError *authErr = nil;
    [ctx evaluatePolicy:LAPolicyDeviceOwnerAuthentication
        localizedReason:prompt
                  reply:^(BOOL success, NSError * _Nullable error) {
        authOk = success;
        authErr = error;
        dispatch_semaphore_signal(sem);
    }];
    dispatch_semaphore_wait(sem, DISPATCH_TIME_FOREVER);
    if (!authOk && outErrMsg) {
        if (authErr.code == LAErrorUserCancel || authErr.code == LAErrorSystemCancel || authErr.code == LAErrorAppCancel) {
            *outErrMsg = @"Authentication cancelled.";
        } else {
            *outErrMsg = authErr.localizedDescription ?: @"Could not verify your Mac identity.";
        }
    }
    return authOk;
}

int32_t vahren_dpkc_icloud_has_kek(
    const char *key_id,
    int32_t *out_entitled,
    int32_t *out_present
) {
    @autoreleasepool {
        NSString *acct = key_id ? [NSString stringWithUTF8String:key_id] : @"probe";
        if (!acct) {
            if (out_entitled) *out_entitled = 0;
            if (out_present) *out_present = 0;
            return -1;
        }
        LAContext *probeCtx = [[LAContext alloc] init];
        probeCtx.interactionNotAllowed = YES;
        NSDictionary *query = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kServiceICloudBackupV1,
            (__bridge id)kSecAttrAccount : acct,
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecAttrSynchronizable : @YES,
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
        BOOL present = (st == errSecSuccess || st == errSecInteractionNotAllowed);
        if (out_entitled) *out_entitled = entitled ? 1 : 0;
        if (out_present) *out_present = present ? 1 : 0;
        return (int32_t)st;
    }
}

int32_t vahren_dpkc_icloud_delete_kek(const char *key_id) {
    @autoreleasepool {
        if (!key_id) {
            return -1;
        }
        NSString *acct = [NSString stringWithUTF8String:key_id];
        if (!acct) {
            return -1;
        }
        NSDictionary *query = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kServiceICloudBackupV1,
            (__bridge id)kSecAttrAccount : acct,
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecAttrSynchronizable : @YES,
        };
        OSStatus st = SecItemDelete((__bridge CFDictionaryRef)query);
        if (st == errSecSuccess || st == errSecItemNotFound) {
            return 0;
        }
        return (int32_t)st;
    }
}

int32_t vahren_dpkc_icloud_store_kek(
    const char *key_id,
    const uint8_t *kek_32,
    const char *reason,
    char *err_buf,
    size_t err_cap
) {
    @autoreleasepool {
        if (!key_id || !kek_32) {
            write_cstr(err_buf, err_cap, @"Invalid arguments for iCloud Keychain backup key storage.");
            return -1;
        }
        NSString *acct = [NSString stringWithUTF8String:key_id];
        NSString *prompt = reason ? [NSString stringWithUTF8String:reason] : @"Save your Vahren Backup Key to Apple iCloud Keychain";
        if (!acct || !prompt) {
            write_cstr(err_buf, err_cap, @"Invalid UTF-8 arguments for iCloud Keychain backup key storage.");
            return -1;
        }

        NSString *authErr = nil;
        if (!evaluate_owner_presence(prompt, &authErr)) {
            write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"Authentication cancelled or failed: %@", authErr ?: @""]);
            return -3;
        }

        vahren_dpkc_icloud_delete_kek(key_id);

        NSMutableData *secretData = [NSMutableData dataWithBytes:kek_32 length:32];
        NSDictionary *addQuery = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kServiceICloudBackupV1,
            (__bridge id)kSecAttrAccount : acct,
            (__bridge id)kSecAttrLabel : @"Vahren iCloud Backup Key",
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecAttrSynchronizable : @YES,
            (__bridge id)kSecAttrAccessible : (__bridge id)kSecAttrAccessibleWhenUnlocked,
            (__bridge id)kSecValueData : secretData,
        };
        OSStatus status = SecItemAdd((__bridge CFDictionaryRef)addQuery, NULL);
        memset_s(secretData.mutableBytes, secretData.length, 0, secretData.length);

        if (status == errSecMissingEntitlement) {
            write_cstr(err_buf, err_cap, @"Data Protection Keychain entitlement missing (-34018). Launch the signed Vahren.app bundle to use iCloud Keychain.");
            return (int32_t)status;
        }
        if (status != errSecSuccess) {
            write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"iCloud Keychain store failed (OSStatus %d).", (int)status]);
            return (int32_t)status;
        }
        return 0;
    }
}

int32_t vahren_dpkc_icloud_read_kek(
    const char *key_id,
    const char *reason,
    uint8_t *out_kek_32,
    char *err_buf,
    size_t err_cap
) {
    @autoreleasepool {
        if (!key_id || !out_kek_32) {
            write_cstr(err_buf, err_cap, @"Invalid arguments for iCloud Keychain backup key read.");
            return -1;
        }
        NSString *acct = [NSString stringWithUTF8String:key_id];
        NSString *prompt = reason ? [NSString stringWithUTF8String:reason] : @"Unlock your Vahren iCloud Backup Key";
        if (!acct || !prompt) {
            write_cstr(err_buf, err_cap, @"Invalid UTF-8 arguments for iCloud Keychain backup key read.");
            return -1;
        }

        NSString *authErr = nil;
        if (!evaluate_owner_presence(prompt, &authErr)) {
            write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"Authentication cancelled or failed: %@", authErr ?: @""]);
            return -3;
        }

        NSDictionary *query = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kServiceICloudBackupV1,
            (__bridge id)kSecAttrAccount : acct,
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecAttrSynchronizable : @YES,
            (__bridge id)kSecReturnData : @YES,
            (__bridge id)kSecMatchLimit : (__bridge id)kSecMatchLimitOne,
        };
        CFTypeRef result = NULL;
        OSStatus status = SecItemCopyMatching((__bridge CFDictionaryRef)query, &result);
        if (status != errSecSuccess || result == NULL) {
            if (result != NULL) CFRelease(result);
            if (status == errSecItemNotFound) {
                write_cstr(err_buf, err_cap, @"iCloud Backup Key not found in iCloud Keychain yet. Ensure Passwords & Keychain is enabled in macOS iCloud Settings.");
            } else if (status == errSecMissingEntitlement) {
                write_cstr(err_buf, err_cap, @"Data Protection Keychain entitlement missing (-34018).");
            } else {
                write_cstr(err_buf, err_cap, [NSString stringWithFormat:@"iCloud Keychain read failed (OSStatus %d).", (int)status]);
            }
            return (int32_t)(status == errSecSuccess ? -5 : status);
        }

        id obj = (__bridge_transfer id)result;
        if (![obj isKindOfClass:[NSData class]]) {
            write_cstr(err_buf, err_cap, @"iCloud Keychain entry returned unexpected object type.");
            return -6;
        }
        NSData *data = (NSData *)obj;
        if (data.length != 32) {
            write_cstr(err_buf, err_cap, @"iCloud Keychain entry has unexpected byte length.");
            return -6;
        }
        memcpy(out_kek_32, data.bytes, 32);
        return 0;
    }
}

int32_t vahren_dpkc_icloud_diag_roundtrip(char *detail_buf, size_t detail_cap) {
    @autoreleasepool {
        NSString *acct = @"vahren-diag-sync-probe";
        uint8_t sample[32];
        for (int i = 0; i < 32; i++) {
            sample[i] = (uint8_t)(0xA5 ^ i);
        }
        NSDictionary *delQuery = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kServiceICloudDiag,
            (__bridge id)kSecAttrAccount : acct,
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecAttrSynchronizable : @YES,
        };
        SecItemDelete((__bridge CFDictionaryRef)delQuery);

        NSData *data = [NSData dataWithBytes:sample length:32];
        NSDictionary *addQuery = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kServiceICloudDiag,
            (__bridge id)kSecAttrAccount : acct,
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecAttrSynchronizable : @YES,
            (__bridge id)kSecAttrAccessible : (__bridge id)kSecAttrAccessibleWhenUnlocked,
            (__bridge id)kSecValueData : data,
        };
        OSStatus addSt = SecItemAdd((__bridge CFDictionaryRef)addQuery, NULL);
        if (addSt != errSecSuccess) {
            write_cstr(detail_buf, detail_cap, [NSString stringWithFormat:@"SecItemAdd(synchronizable) failed: OSStatus %d", (int)addSt]);
            return (int32_t)addSt;
        }

        NSDictionary *readQuery = @{
            (__bridge id)kSecClass : (__bridge id)kSecClassGenericPassword,
            (__bridge id)kSecAttrService : kServiceICloudDiag,
            (__bridge id)kSecAttrAccount : acct,
            (__bridge id)kSecUseDataProtectionKeychain : @YES,
            (__bridge id)kSecAttrSynchronizable : @YES,
            (__bridge id)kSecReturnData : @YES,
            (__bridge id)kSecMatchLimit : (__bridge id)kSecMatchLimitOne,
        };
        CFTypeRef outRef = NULL;
        OSStatus readSt = SecItemCopyMatching((__bridge CFDictionaryRef)readQuery, &outRef);
        OSStatus cleanSt = SecItemDelete((__bridge CFDictionaryRef)delQuery);
        if (readSt != errSecSuccess || outRef == NULL) {
            if (outRef != NULL) CFRelease(outRef);
            write_cstr(detail_buf, detail_cap, [NSString stringWithFormat:@"SecItemCopyMatching(synchronizable) failed: OSStatus %d (delete=%d)", (int)readSt, (int)cleanSt]);
            return (int32_t)(readSt == errSecSuccess ? -5 : readSt);
        }
        NSData *readData = (__bridge_transfer NSData *)outRef;
        BOOL eq = [readData isKindOfClass:[NSData class]] && readData.length == 32 && memcmp(readData.bytes, sample, 32) == 0;
        if (!eq) {
            write_cstr(detail_buf, detail_cap, @"SecItemCopyMatching returned mismatched probe bytes");
            return -7;
        }
        write_cstr(detail_buf, detail_cap, [NSString stringWithFormat:@"OK: SecItemAdd=0, SecItemCopyMatching=0 (32B exact), SecItemDelete=%d (kSecAttrSynchronizable=YES, DataProtectionKeychain=YES)", (int)cleanSt]);
        return 0;
    }
}

// ---------------------------------------------------------------------------
// Shared Native iCloud Drive Ubiquity Container (iCloud.digital.rall.vahren)
//
// Resolves Apple's shared Mac <-> iPhone Ubiquity Container Documents directory
// (`~/Library/Mobile Documents/iCloud~digital~rall~vahren/Documents`) so both
// macOS Vahren.app and iOS Vahren automatically read/write the exact same
// zero-trust encrypted folder visible as "iCloud Drive / Vahren".
// ---------------------------------------------------------------------------

static NSString *const kICloudUbiquityContainerID = @"iCloud.digital.rall.vahren";

int32_t vahren_icloud_ubiquity_documents_path(char *path_buf, size_t path_cap) {
    @autoreleasepool {
        if (!path_buf || path_cap == 0) {
            return -1;
        }
        NSFileManager *fm = [NSFileManager defaultManager];
        NSURL *containerURL = [fm URLForUbiquityContainerIdentifier:kICloudUbiquityContainerID];
        if (!containerURL) {
            write_cstr(path_buf, path_cap, @"");
            return -2;
        }
        NSURL *docsURL = [containerURL URLByAppendingPathComponent:@"Documents" isDirectory:YES];
        NSError *err = nil;
        if (![fm fileExistsAtPath:docsURL.path]) {
            [fm createDirectoryAtURL:docsURL
                withIntermediateDirectories:YES
                                 attributes:nil
                                      error:&err];
        }
        if (!docsURL.path || docsURL.path.length == 0) {
            write_cstr(path_buf, path_cap, @"");
            return -3;
        }
        write_cstr(path_buf, path_cap, docsURL.path);
        return 0;
    }
}
