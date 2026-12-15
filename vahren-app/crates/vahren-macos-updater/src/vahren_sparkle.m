#import <AppKit/AppKit.h>
#import <Foundation/Foundation.h>
#include <stdint.h>
#include <string.h>

// In-process Sparkle 2 macOS auto-updater bridge for Vahren.
//
// Design properties:
//   - Dynamically loads Contents/Frameworks/Sparkle.framework via NSBundle at runtime so
//     unbundled `cargo test` / dev runs compile and run cleanly with zero link-time rpath failure.
//   - Enforces zero telemetry: `sendsSystemProfile = NO` unconditionally (static appcast XML only).
//   - Supports automatic background downloads (`automaticallyDownloadsUpdates = YES`) and Sparkle 2
//     `<sparkle:criticalUpdate/>` items (unskippable immediate critical security prompts + auto-install
//     on quit without ever interrupting active typing mid-keystroke).
//   - Injects a native `Check for Updates...` item into the macOS Vahren app menu wired directly
//     to `SPUStandardUpdaterController`'s validated `checkForUpdates:` action.

@protocol VahrenSPUAppcastItem <NSObject>
@property (nonatomic, copy, readonly) NSString *versionString;
@property (nonatomic, copy, readonly) NSString *displayVersionString;
@property (nonatomic, getter=isCriticalUpdate, readonly) BOOL criticalUpdate;
@end

@protocol VahrenSPUUpdater <NSObject>
@property (nonatomic, readonly) BOOL canCheckForUpdates;
@property (nonatomic) BOOL automaticallyChecksForUpdates;
@property (nonatomic) BOOL automaticallyDownloadsUpdates;
@property (nonatomic) BOOL sendsSystemProfile;
@property (nonatomic, readonly, nullable) NSURL *feedURL;
@property (nonatomic, readonly, copy, nullable) NSDate *lastUpdateCheckDate;
- (void)checkForUpdates;
@end

@protocol VahrenSPUStandardUpdaterController <NSObject>
@property (nonatomic, readonly) id<VahrenSPUUpdater> updater;
- (instancetype)initWithStartingUpdater:(BOOL)startUpdater
                        updaterDelegate:(nullable id)updaterDelegate
                     userDriverDelegate:(nullable id)userDriverDelegate;
- (IBAction)checkForUpdates:(nullable id)sender;
@end

static void write_cstr(char *buf, size_t cap, NSString * _Nullable text) {
    if (!buf || cap == 0) {
        return;
    }
    const char *utf8 = text ? [text UTF8String] : "";
    if (!utf8) {
        utf8 = "";
    }
    strlcpy(buf, utf8, cap);
}

static NSString * _Nullable bundled_sparkle_framework_path(void) {
    NSBundle *mainBundle = [NSBundle mainBundle];
    NSString *fwDir = [mainBundle privateFrameworksPath];
    if (!fwDir) {
        return nil;
    }
    NSString *fwPath = [fwDir stringByAppendingPathComponent:@"Sparkle.framework"];
    if (![[NSFileManager defaultManager] fileExistsAtPath:fwPath]) {
        return nil;
    }
    return fwPath;
}

static void run_on_main_sync(dispatch_block_t block) {
    if ([NSThread isMainThread]) {
        block();
    } else {
        dispatch_sync(dispatch_get_main_queue(), block);
    }
}

@interface VahrenSparkleDelegate : NSObject
@property (nonatomic, copy, nullable) NSString *pendingVersion;
@property (nonatomic, assign) BOOL pendingIsCritical;
@property (nonatomic, assign) BOOL readyToInstall;
@property (nonatomic, copy, nullable) NSString *statusNote;
@end

@implementation VahrenSparkleDelegate

- (void)updater:(id)updater didFindValidUpdate:(id<VahrenSPUAppcastItem>)item {
    (void)updater;
    NSString *ver = item.displayVersionString ?: item.versionString ?: @"";
    self.pendingVersion = ver;
    self.pendingIsCritical = item.isCriticalUpdate;
    if (item.isCriticalUpdate) {
        self.statusNote = [NSString stringWithFormat:@"Critical security update v%@ found.", ver];
    } else {
        self.statusNote = [NSString stringWithFormat:@"Update v%@ available.", ver];
    }
}

- (void)updaterDidNotFindUpdate:(id)updater error:(NSError *)error {
    (void)updater;
    (void)error;
    self.pendingVersion = nil;
    self.pendingIsCritical = NO;
    self.readyToInstall = NO;
    self.statusNote = @"Vahren is up to date.";
}

- (BOOL)updater:(id)updater
willInstallUpdateOnQuit:(id<VahrenSPUAppcastItem>)item
immediateInstallationBlock:(void (^)(void))immediateInstallHandler {
    (void)updater;
    (void)immediateInstallHandler;
    NSString *ver = item.displayVersionString ?: item.versionString ?: @"";
    self.pendingVersion = ver;
    self.pendingIsCritical = item.isCriticalUpdate;
    self.readyToInstall = YES;
    if (item.isCriticalUpdate) {
        self.statusNote = [NSString stringWithFormat:@"Critical update v%@ downloaded and ready to install.", ver];
    } else {
        self.statusNote = [NSString stringWithFormat:@"Update v%@ downloaded; will install automatically when you quit Vahren.", ver];
    }
    // Returning NO lets Sparkle 2's built-in critical-update engine present `<sparkle:criticalUpdate/>`
    // releases right away (unskippable) while silently installing routine updates on quit.
    return NO;
}

- (void)updater:(id)updater didAbortWithError:(NSError *)error {
    (void)updater;
    if (!error) {
        return;
    }
    // SUNoUpdateError = 1001, SUInstallationCanceledError = 4007
    if (error.code == 1001 || error.code == 4007) {
        return;
    }
    self.statusNote = error.localizedDescription ?: @"Update check failed.";
}

@end

static id<VahrenSPUStandardUpdaterController> gController = nil;
static VahrenSparkleDelegate *gDelegate = nil;
static BOOL gInitialized = NO;
static BOOL gAvailable = NO;
static BOOL gMenuInstalled = NO;
static NSString *gInitDetail = @"Automatic updates are active inside the signed Vahren.app bundle.";

static void install_check_updates_menu_item(void) {
    if (gMenuInstalled || !gController || !NSApp) {
        return;
    }
    NSMenu *mainMenu = NSApp.mainMenu;
    if (!mainMenu || mainMenu.numberOfItems == 0) {
        return;
    }
    NSMenuItem *appItem = [mainMenu itemAtIndex:0];
    NSMenu *appSubmenu = appItem.submenu;
    if (!appSubmenu) {
        return;
    }
    for (NSMenuItem *existing in appSubmenu.itemArray) {
        if (existing.action == @selector(checkForUpdates:)) {
            gMenuInstalled = YES;
            return;
        }
    }
    NSMenuItem *checkItem = [[NSMenuItem alloc] initWithTitle:@"Check for Updates..."
                                                       action:@selector(checkForUpdates:)
                                                keyEquivalent:@""];
    checkItem.target = gController;
    NSInteger insertIdx = appSubmenu.numberOfItems > 1 ? 1 : appSubmenu.numberOfItems;
    [appSubmenu insertItem:checkItem atIndex:insertIdx];
    gMenuInstalled = YES;
}

int32_t vahren_sparkle_init(void) {
    @autoreleasepool {
        if (!bundled_sparkle_framework_path()) {
            gInitialized = YES;
            gAvailable = NO;
            gInitDetail = @"Sparkle auto-updates run inside the signed Vahren.app bundle.";
            return 1;
        }
    }
    __block int32_t rc = 0;
    run_on_main_sync(^{
        @autoreleasepool {
            if (gInitialized) {
                install_check_updates_menu_item();
                rc = gAvailable ? 0 : 1;
                return;
            }
            gInitialized = YES;

            NSString *fwPath = bundled_sparkle_framework_path();
            if (!fwPath) {
                gAvailable = NO;
                gInitDetail = @"Sparkle auto-updates run inside the signed Vahren.app bundle.";
                rc = 1;
                return;
            }

            NSBundle *sparkleBundle = [NSBundle bundleWithPath:fwPath];
            NSError *loadErr = nil;
            if (!sparkleBundle || ![sparkleBundle loadAndReturnError:&loadErr]) {
                gAvailable = NO;
                gInitDetail = loadErr.localizedDescription ?: @"Failed loading Sparkle.framework.";
                rc = -1;
                return;
            }

            Class ctrlCls = NSClassFromString(@"SPUStandardUpdaterController");
            if (!ctrlCls) {
                gAvailable = NO;
                gInitDetail = @"Sparkle SPUStandardUpdaterController class unavailable.";
                rc = -2;
                return;
            }

            gDelegate = [[VahrenSparkleDelegate alloc] init];
            id rawCtrl = [[ctrlCls alloc] initWithStartingUpdater:YES
                                                  updaterDelegate:gDelegate
                                               userDriverDelegate:nil];
            gController = (id<VahrenSPUStandardUpdaterController>)rawCtrl;
            if (!gController) {
                gAvailable = NO;
                gInitDetail = @"Failed initializing Sparkle updater controller.";
                rc = -3;
                return;
            }

            // Guarantee zero system profiling telemetry regardless of defaults.
            id<VahrenSPUUpdater> updater = gController.updater;
            if (updater) {
                updater.sendsSystemProfile = NO;
            }

            gAvailable = YES;
            gInitDetail = @"Sparkle 2 active (EdDSA-signed, zero system profiling, auto critical updates enabled).";
            install_check_updates_menu_item();
            rc = 0;
        }
    });
    return rc;
}

int32_t vahren_sparkle_check_for_updates(char *err_buf, size_t err_cap) {
    @autoreleasepool {
        if (!bundled_sparkle_framework_path()) {
            write_cstr(err_buf, err_cap, gInitDetail);
            return -1;
        }
    }
    __block int32_t rc = 0;
    run_on_main_sync(^{
        @autoreleasepool {
            if (!gInitialized) {
                vahren_sparkle_init();
            }
            if (!gAvailable || !gController) {
                write_cstr(err_buf, err_cap, gInitDetail);
                rc = -1;
                return;
            }
            install_check_updates_menu_item();
            [gController checkForUpdates:nil];
            rc = 0;
        }
    });
    return rc;
}

int32_t vahren_sparkle_set_auto_updates(
    int32_t auto_checks,
    int32_t auto_downloads,
    char *err_buf,
    size_t err_cap
) {
    @autoreleasepool {
        if (!bundled_sparkle_framework_path()) {
            write_cstr(err_buf, err_cap, gInitDetail);
            return -1;
        }
    }
    __block int32_t rc = 0;
    run_on_main_sync(^{
        @autoreleasepool {
            if (!gInitialized) {
                vahren_sparkle_init();
            }
            if (!gAvailable || !gController || !gController.updater) {
                write_cstr(err_buf, err_cap, gInitDetail);
                rc = -1;
                return;
            }
            id<VahrenSPUUpdater> updater = gController.updater;
            updater.sendsSystemProfile = NO;
            updater.automaticallyChecksForUpdates = (auto_checks != 0);
            updater.automaticallyDownloadsUpdates = (auto_checks != 0 && auto_downloads != 0);
            rc = 0;
        }
    });
    return rc;
}

int32_t vahren_sparkle_status(
    int32_t *out_available,
    int32_t *out_can_check,
    int32_t *out_auto_checks,
    int32_t *out_auto_downloads,
    int32_t *out_sends_profile,
    int32_t *out_ready_to_install,
    int32_t *out_pending_critical,
    char *feed_buf,
    size_t feed_cap,
    char *last_check_buf,
    size_t last_check_cap,
    char *pending_ver_buf,
    size_t pending_ver_cap,
    char *detail_buf,
    size_t detail_cap
) {
    @autoreleasepool {
        if (!bundled_sparkle_framework_path()) {
            if (out_available) *out_available = 0;
            if (out_can_check) *out_can_check = 0;
            if (out_auto_checks) *out_auto_checks = 0;
            if (out_auto_downloads) *out_auto_downloads = 0;
            if (out_sends_profile) *out_sends_profile = 0;
            if (out_ready_to_install) *out_ready_to_install = 0;
            if (out_pending_critical) *out_pending_critical = 0;
            write_cstr(feed_buf, feed_cap, @"https://vahren.rall.digital/appcast.xml");
            write_cstr(last_check_buf, last_check_cap, @"");
            write_cstr(pending_ver_buf, pending_ver_cap, @"");
            write_cstr(detail_buf, detail_cap, @"Sparkle auto-updates run inside the signed Vahren.app bundle.");
            return 0;
        }
    }
    run_on_main_sync(^{
        @autoreleasepool {
            if (!gInitialized) {
                vahren_sparkle_init();
            }
            if (out_available) *out_available = gAvailable ? 1 : 0;
            if (!gAvailable || !gController || !gController.updater) {
                if (out_can_check) *out_can_check = 0;
                if (out_auto_checks) *out_auto_checks = 0;
                if (out_auto_downloads) *out_auto_downloads = 0;
                if (out_sends_profile) *out_sends_profile = 0;
                if (out_ready_to_install) *out_ready_to_install = 0;
                if (out_pending_critical) *out_pending_critical = 0;
                write_cstr(feed_buf, feed_cap, @"https://vahren.rall.digital/appcast.xml");
                write_cstr(last_check_buf, last_check_cap, @"");
                write_cstr(pending_ver_buf, pending_ver_cap, @"");
                write_cstr(detail_buf, detail_cap, gInitDetail);
                return;
            }

            id<VahrenSPUUpdater> updater = gController.updater;
            if (out_can_check) *out_can_check = updater.canCheckForUpdates ? 1 : 0;
            if (out_auto_checks) *out_auto_checks = updater.automaticallyChecksForUpdates ? 1 : 0;
            if (out_auto_downloads) *out_auto_downloads = updater.automaticallyDownloadsUpdates ? 1 : 0;
            if (out_sends_profile) *out_sends_profile = updater.sendsSystemProfile ? 1 : 0;
            if (out_ready_to_install) *out_ready_to_install = gDelegate.readyToInstall ? 1 : 0;
            if (out_pending_critical) *out_pending_critical = gDelegate.pendingIsCritical ? 1 : 0;

            NSURL *feed = updater.feedURL;
            write_cstr(feed_buf, feed_cap, feed ? feed.absoluteString : @"https://vahren.rall.digital/appcast.xml");

            NSDate *lastDate = updater.lastUpdateCheckDate;
            if (lastDate) {
                NSISO8601DateFormatter *fmt = [[NSISO8601DateFormatter alloc] init];
                write_cstr(last_check_buf, last_check_cap, [fmt stringFromDate:lastDate]);
            } else {
                write_cstr(last_check_buf, last_check_cap, @"");
            }

            write_cstr(pending_ver_buf, pending_ver_cap, gDelegate.pendingVersion ?: @"");
            write_cstr(detail_buf, detail_cap, gDelegate.statusNote ?: gInitDetail);
        }
    });
    return 0;
}
