// Native host for the single preview surface declared by Blood. All routing,
// source selection and layout are owned by the conversation view.
#import <AppKit/AppKit.h>
#import <AVFoundation/AVFoundation.h>
#import <Carbon/Carbon.h>
#import <CommonCrypto/CommonDigest.h>
#import <Foundation/Foundation.h>
#import <PDFKit/PDFKit.h>
#import <Speech/Speech.h>
#import <UserNotifications/UserNotifications.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <Vision/Vision.h>
#import <WebKit/WebKit.h>
#include <fcntl.h>
#include <stdint.h>
#include <sys/stat.h>
#include <sys/statvfs.h>
#include <unistd.h>

extern void *blood_mac_nswindow(uint64_t host);

@interface TrellisPreview : NSView <WKNavigationDelegate>
@property(nonatomic, strong) WKWebView *web;
@property(nonatomic, copy) NSString *block;
@property(nonatomic, copy) NSString *page;
@property(nonatomic, strong) NSTextField *error;
@property(nonatomic, weak) NSView *owner;
@property(nonatomic, strong) id keyMonitor;
@property(nonatomic) BOOL fullscreen;
- (BOOL)ownsFocus;
- (void)returnFocus;
@end

@implementation TrellisPreview
- (BOOL)isFlipped { return YES; }
- (instancetype)initWithFrame:(NSRect)frame {
    if (!(self = [super initWithFrame:frame])) return nil;
    self.wantsLayer = YES;
    self.layer.masksToBounds = YES;
    WKWebViewConfiguration *config = [WKWebViewConfiguration new];
    config.websiteDataStore = [WKWebsiteDataStore nonPersistentDataStore];
    config.preferences.javaScriptCanOpenWindowsAutomatically = NO;
    config.mediaTypesRequiringUserActionForPlayback = WKAudiovisualMediaTypeAll;
    _web = [[WKWebView alloc] initWithFrame:self.bounds configuration:config];
    _web.navigationDelegate = self;
    _web.allowsMagnification = NO;
    _web.allowsLinkPreview = NO;
    [self addSubview:_web];
    __weak TrellisPreview *weak = self;
    _keyMonitor = [NSEvent addLocalMonitorForEventsMatchingMask:NSEventMaskKeyDown
        handler:^NSEvent *(NSEvent *event) {
            TrellisPreview *view = weak;
            NSEventModifierFlags mods = NSEventModifierFlagCommand | NSEventModifierFlagOption |
                                       NSEventModifierFlagControl | NSEventModifierFlagShift;
            if (!view || view.hidden || event.window != view.window || event.keyCode != 53 ||
                (event.modifierFlags & mods) || ![view ownsFocus]) return event;
            if (event.isARepeat) return nil;
            // Blood sends hosted keys straight to AppKit. Release focus first,
            // then let Blood route this Escape to its normal full-screen action.
            [view returnFocus];
            if (view.fullscreen && ![view ownsFocus]) [NSApp postEvent:event atStart:YES];
            return nil;
        }];
    return self;
}
- (BOOL)ownsFocus {
    NSResponder *current = self.window.firstResponder;
    return [current isKindOfClass:NSView.class] && [(NSView *)current isDescendantOf:self];
}
- (void)returnFocus {
    if (![self ownsFocus]) return;
    if (!self.owner || ![self.window makeFirstResponder:self.owner])
        [self.window makeFirstResponder:nil];
}
- (void)disconnect {
    [self returnFocus];
    if (self.keyMonitor) [NSEvent removeMonitor:self.keyMonitor];
    self.keyMonitor = nil;
}

// The root and its one srcdoc are the only pages. Never pass a navigation,
// download, custom URL scheme or new window to the OS.
- (void)webView:(WKWebView *)web decidePolicyForNavigationAction:(WKNavigationAction *)action
 decisionHandler:(void (^)(WKNavigationActionPolicy))reply {
    NSString *url = action.request.URL.absoluteString;
    BOOL local = action.targetFrame && action.navigationType == WKNavigationTypeOther &&
        ([url isEqualToString:@"about:blank"] || [url isEqualToString:@"about:srcdoc"]);
    reply(local ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}
- (void)showError:(NSString *)message {
    [self returnFocus];
    [self.error removeFromSuperview];
    self.error = [NSTextField wrappingLabelWithString:message];
    self.error.frame = NSInsetRect(self.bounds, 12, 12);
    self.error.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    [self addSubview:self.error];
    self.web.hidden = YES;
}
- (void)webView:(WKWebView *)web didFailNavigation:(WKNavigation *)nav withError:(NSError *)error {
    if (error.code != NSURLErrorCancelled) [self showError:error.localizedDescription];
}
- (void)webView:(WKWebView *)web didFailProvisionalNavigation:(WKNavigation *)nav withError:(NSError *)error {
    [self webView:web didFailNavigation:nav withError:error];
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)web {
    [self showError:NSLocalizedString(@"WebKit: aperçu interrompu.", nil)];
}
- (void)loadPage:(NSString *)source {
    // Opaque origin, no native message handlers, external resources, pop-ups,
    // forms or parent navigation. The iframe inherits the outer CSP.
    NSString *escaped = [[[source stringByReplacingOccurrencesOfString:@"&" withString:@"&amp;"]
        stringByReplacingOccurrencesOfString:@"\"" withString:@"&quot;"]
        stringByReplacingOccurrencesOfString:@"<" withString:@"&lt;"];
    NSString *prefix = @"<!doctype html><meta charset=utf-8>"
        "<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; "
        "script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:; "
        "connect-src 'none'; form-action 'none'; object-src 'none'; base-uri 'none'; "
        "worker-src 'none'; frame-src about:\">"
        "<style>body{margin:0}iframe{display:block;width:100vw;height:100vh;border:0}</style>"
        "<iframe title=\"Aperçu\" sandbox=\"allow-scripts\" referrerpolicy=\"no-referrer\" srcdoc=\"";
    [self.web loadHTMLString:[[prefix stringByAppendingString:escaped] stringByAppendingString:@"\"></iframe>"] baseURL:nil];
}
@end

// Trellis has one main window. Recreate the isolated web process context when
// switching blocks, even when the two blocks contain byte-identical source.
static TrellisPreview *activePreview;

void trellis_code_hide(void) {
    [activePreview returnFocus];
    activePreview.hidden = YES;
}

void trellis_code_detach(void) {
    [activePreview disconnect];
    [activePreview.web stopLoading];
    activePreview.web.navigationDelegate = nil;
    [activePreview removeFromSuperview];
    activePreview = nil;
}

void trellis_code_present(uint64_t host, const uint8_t *key, uint64_t keyLen,
                          const uint8_t *bytes, uint64_t len,
                          float x, float y, float w, float h,
                          float cx, float cy, float cw, float ch, uint32_t fullscreen) {
    @autoreleasepool {
        NSWindow *window = (__bridge NSWindow *)blood_mac_nswindow(host);
        NSView *root = window.contentView;
        if (!root || !keyLen || !len) { trellis_code_detach(); return; }
        NSRect rect = NSMakeRect(x, y, w, h);
        NSRect mask = NSIntersectionRect(rect, root.bounds);
        if (cw > 0 && ch > 0) mask = NSIntersectionRect(mask, NSMakeRect(cx, cy, cw, ch));
        if (NSIsEmptyRect(mask)) { trellis_code_hide(); return; }
        NSString *block = [[NSString alloc] initWithBytes:key length:keyLen encoding:NSUTF8StringEncoding];
        NSString *source = [[NSString alloc] initWithBytesNoCopy:(void *)bytes length:len encoding:NSUTF8StringEncoding freeWhenDone:NO];
        BOOL fresh = activePreview.superview != root || ![activePreview.block isEqualToString:block] ||
                     ![activePreview.page isEqualToString:source];
        if (fresh) {
            trellis_code_detach();
            activePreview = [[TrellisPreview alloc] initWithFrame:rect];
            activePreview.block = block;
            // The FFI buffer is borrowed for this call only.
            activePreview.page = [[NSString alloc] initWithBytes:bytes length:len encoding:NSUTF8StringEncoding];
            for (NSView *child in root.subviews) {
                if (!child.isHidden && child.acceptsFirstResponder) { activePreview.owner = child; break; }
            }
            [root addSubview:activePreview];
        }
        activePreview.fullscreen = fullscreen != 0;
        activePreview.hidden = NO;
        NSRect frame = mask;
        if (!root.isFlipped) frame.origin.y = NSHeight(root.bounds) - NSMaxY(mask);
        activePreview.frame = frame;
        activePreview.web.frame = NSOffsetRect(rect, -NSMinX(mask), -NSMinY(mask));
        if (fresh) [activePreview loadPage:source];
    }
}

// ---------------------------------------------------------------------------
// Native AppKit PNG/image preview overlay (Générer / Historique / SVG source).
// ---------------------------------------------------------------------------

static NSView *activeImageHost;
static NSImageView *activeImageView;
static NSString *activeImagePath;
static off_t activeImageSize = -1;
static time_t activeImageMtime = 0;

void trellis_image_hide(void) {
    activeImageHost.hidden = YES;
}

void trellis_image_detach(void) {
    [activeImageView removeFromSuperview];
    [activeImageHost removeFromSuperview];
    activeImageView = nil;
    activeImageHost = nil;
    activeImagePath = nil;
    activeImageSize = -1;
    activeImageMtime = 0;
}

void trellis_image_present(uint64_t host, const uint8_t *pathBytes, uint64_t pathLen,
                           float x, float y, float w, float h,
                           float cx, float cy, float cw, float ch) {
    @autoreleasepool {
        NSWindow *window = (__bridge NSWindow *)blood_mac_nswindow(host);
        NSView *root = window.contentView;
        if (!root || !pathBytes || !pathLen) { trellis_image_detach(); return; }
        NSRect rect = NSMakeRect(x, y, w, h);
        NSRect mask = NSIntersectionRect(rect, root.bounds);
        if (cw > 0 && ch > 0) mask = NSIntersectionRect(mask, NSMakeRect(cx, cy, cw, ch));
        if (NSIsEmptyRect(mask)) { trellis_image_hide(); return; }

        NSString *path = [[NSString alloc] initWithBytes:pathBytes length:pathLen encoding:NSUTF8StringEncoding];
        if (!path.length || ![path hasPrefix:@"/"]) { trellis_image_detach(); return; }

        struct stat st;
        int fd = open(path.fileSystemRepresentation, O_RDONLY | O_NOFOLLOW);
        if (fd < 0 || fstat(fd, &st) != 0 || !S_ISREG(st.st_mode) || st.st_size <= 0 || st.st_size > 64 * 1024 * 1024) {
            if (fd >= 0) close(fd);
            trellis_image_detach();
            return;
        }
        BOOL fresh = activeImageHost.superview != root || ![activeImagePath isEqualToString:path] ||
                     activeImageSize != st.st_size || activeImageMtime != st.st_mtimespec.tv_sec;
        if (fresh) {
            NSMutableData *data = [NSMutableData dataWithLength:(NSUInteger)st.st_size];
            uint8_t *dst = (uint8_t *)data.mutableBytes;
            size_t left = (size_t)st.st_size;
            while (left > 0) {
                ssize_t r = read(fd, dst, left);
                if (r <= 0) break;
                dst += r;
                left -= (size_t)r;
            }
            close(fd);
            if (left != 0) { trellis_image_detach(); return; }
            NSImage *img = [[NSImage alloc] initWithData:data];
            if (!img) { trellis_image_detach(); return; }
            if (!activeImageHost || activeImageHost.superview != root) {
                trellis_image_detach();
                activeImageHost = [[NSView alloc] initWithFrame:mask];
                activeImageHost.wantsLayer = YES;
                activeImageHost.layer.masksToBounds = YES;
                activeImageView = [[NSImageView alloc] initWithFrame:activeImageHost.bounds];
                activeImageView.imageScaling = NSImageScaleProportionallyUpOrDown;
                activeImageView.imageAlignment = NSImageAlignCenter;
                [activeImageHost addSubview:activeImageView];
                [root addSubview:activeImageHost];
            }
            activeImageView.image = img;
            activeImagePath = [path copy];
            activeImageSize = st.st_size;
            activeImageMtime = st.st_mtimespec.tv_sec;
        } else {
            close(fd);
        }
        activeImageHost.hidden = NO;
        NSRect frame = mask;
        if (!root.isFlipped) frame.origin.y = NSHeight(root.bounds) - NSMaxY(mask);
        activeImageHost.frame = frame;
        activeImageView.frame = NSOffsetRect(rect, -NSMinX(mask), -NSMinY(mask));
    }
}

// ---------------------------------------------------------------------------
// Native macOS system hooks (UserNotifications, NSStatusItem, NSURLSession)
// ---------------------------------------------------------------------------

uint32_t trellis_mac_notify_request(void) {
    @autoreleasepool {
        if (![[NSBundle mainBundle] bundleIdentifier]) return 0u;
        UNUserNotificationCenter *center = [UNUserNotificationCenter currentNotificationCenter];
        [center requestAuthorizationWithOptions:(UNAuthorizationOptionAlert | UNAuthorizationOptionSound)
                            completionHandler:^(BOOL granted, NSError * _Nullable error) {
            (void)granted;
            (void)error;
        }];
        return 1u;
    }
}

uint32_t trellis_mac_notify_post(const uint8_t *title, uint64_t titleLen,
                                 const uint8_t *body, uint64_t bodyLen,
                                 const uint8_t *ident, uint64_t identLen) {
    @autoreleasepool {
        if (![[NSBundle mainBundle] bundleIdentifier]) return 0u;
        if ([NSApp isActive]) return 0u;
        NSString *t = [[NSString alloc] initWithBytes:title length:titleLen encoding:NSUTF8StringEncoding] ?: @"Trellis";
        NSString *b = [[NSString alloc] initWithBytes:body length:bodyLen encoding:NSUTF8StringEncoding] ?: @"";
        NSString *i = [[NSString alloc] initWithBytes:ident length:identLen encoding:NSUTF8StringEncoding] ?: [[NSUUID UUID] UUIDString];
        UNMutableNotificationContent *content = [UNMutableNotificationContent new];
        content.title = t;
        content.body = b;
        content.sound = [UNNotificationSound defaultSound];
        UNNotificationRequest *req = [UNNotificationRequest requestWithIdentifier:i content:content trigger:nil];
        [[UNUserNotificationCenter currentNotificationCenter] addNotificationRequest:req withCompletionHandler:^(NSError * _Nullable error) {
            (void)error;
        }];
        return 1u;
    }
}

@interface TrellisMenuTarget : NSObject
@property(nonatomic, weak) NSWindow *window;
- (void)showApp:(id)sender;
- (void)openLauncher:(id)sender;
- (void)hideApp:(id)sender;
- (void)quitApp:(id)sender;
- (void)handleGetURL:(NSAppleEventDescriptor *)event withReplyEvent:(NSAppleEventDescriptor *)reply;
@end

static NSLock *gEventLock;
static NSString *gPendingDeepLink = nil;
static int32_t gPendingLauncher = 0;

static void trellis_event_init_lock(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{ gEventLock = [NSLock new]; });
}

@implementation TrellisMenuTarget
- (void)showApp:(id)sender {
    (void)sender;
    if (self.window) {
        [self.window makeKeyAndOrderFront:nil];
    }
    [NSApp activateIgnoringOtherApps:YES];
}
- (void)openLauncher:(id)sender {
    (void)sender;
    trellis_event_init_lock();
    [gEventLock lock];
    gPendingLauncher = 1;
    [gEventLock unlock];
    [self showApp:nil];
}
- (void)hideApp:(id)sender {
    (void)sender;
    if (self.window) [self.window orderOut:nil];
}
- (void)quitApp:(id)sender {
    (void)sender;
    [NSApp terminate:nil];
}
- (void)handleGetURL:(NSAppleEventDescriptor *)event withReplyEvent:(NSAppleEventDescriptor *)reply {
    (void)reply;
    NSString *urlStr = [[event paramDescriptorForKeyword:keyDirectObject] stringValue];
    if (!urlStr.length || urlStr.length > 512) return;
    trellis_event_init_lock();
    [gEventLock lock];
    gPendingDeepLink = [urlStr copy];
    [gEventLock unlock];
    [self showApp:nil];
}
@end

static NSStatusItem *gStatusItem;
static TrellisMenuTarget *gMenuTarget;
static EventHotKeyRef gHotKeyRef;

static OSStatus trellis_hotkey_handler(EventHandlerCallRef next, EventRef event, void *data) {
    (void)next;
    (void)event;
    (void)data;
    if (!gMenuTarget || !gMenuTarget.window) return noErr;
    dispatch_async(dispatch_get_main_queue(), ^{
        [gMenuTarget openLauncher:nil];
    });
    return noErr;
}

// AppKit tracks the normal window frame, including a manual Fill or Zoom,
// without restoring a dedicated full-screen Space. Never name snapshot windows.
static void trellis_restore_frame(NSWindow *window) {
    if (!window || window.frameAutosaveName.length) return;
    [window setFrameAutosaveName:@"TrellisMain"];
}

void trellis_mac_prepare_window(uint64_t host) {
    if (!host || !NSThread.isMainThread) return;
    @autoreleasepool {
        NSWindow *window = (__bridge NSWindow *)blood_mac_nswindow(host);
        if (!window) return;
        trellis_restore_frame(window);
        // Wake a sleeping event loop when macOS changes appearance or
        // uncovers the window. No retained Blood handle or polling timer.
        void (^wake)(NSNotification *) = ^(NSNotification *note) {
            (void)note;
            [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined
                location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0
                context:nil subtype:0 data1:0 data2:0] atStart:NO];
        };
        [NSNotificationCenter.defaultCenter addObserverForName:NSSystemColorsDidChangeNotification
            object:nil queue:NSOperationQueue.mainQueue usingBlock:wake];
        [NSNotificationCenter.defaultCenter addObserverForName:NSWindowDidChangeOcclusionStateNotification
            object:window queue:NSOperationQueue.mainQueue usingBlock:wake];
        [NSWorkspace.sharedWorkspace.notificationCenter
            addObserverForName:NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification
            object:nil queue:NSOperationQueue.mainQueue usingBlock:wake];
    }
}

uint32_t trellis_mac_window_visible(uint64_t host) {
    if (!host || !NSThread.isMainThread) return 0u;
    @autoreleasepool {
        NSWindow *window = (__bridge NSWindow *)blood_mac_nswindow(host);
        return (window.occlusionState & NSWindowOcclusionStateVisible) != 0;
    }
}

uint32_t trellis_mac_system_dark(void) {
    @autoreleasepool {
        // Blood explicitly styles the window; only the application inherits
        // the system preference, including high-contrast variants.
        NSAppearance *system = NSApplication.sharedApplication.effectiveAppearance;
        NSAppearanceName name = [system bestMatchFromAppearancesWithNames:
            @[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]];
        return [name isEqualToString:NSAppearanceNameDarkAqua];
    }
}

// Blood owns the NSVisualEffectView. Only a real Cocoa window may expose
// it, and only when the user's accessibility preferences allow transparency.
uint32_t trellis_mac_sidebar_enabled(uint64_t host) {
    if (!host || !NSThread.isMainThread) return 0u;
    @autoreleasepool {
        if (!blood_mac_nswindow(host)) return 0u;
        return NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceTransparency ? 0u : 1u;
    }
}

// The observer above wakes the runner for both accessibility settings.
uint32_t trellis_mac_reduce_motion(void) {
    if (!NSThread.isMainThread) return 1u;
    @autoreleasepool {
        return NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion ? 1u : 0u;
    }
}

uint32_t trellis_mac_poll_launcher(void) {
    trellis_event_init_lock();
    [gEventLock lock];
    uint32_t val = gPendingLauncher ? 1u : 0u;
    gPendingLauncher = 0;
    [gEventLock unlock];
    return val;
}

uint64_t trellis_mac_poll_deeplink(uint8_t *outBuf, uint64_t outCap) {
    trellis_event_init_lock();
    if (!outBuf || outCap == 0) return 0;
    [gEventLock lock];
    NSString *url = gPendingDeepLink;
    gPendingDeepLink = nil;
    [gEventLock unlock];
    if (!url.length) return 0;
    NSData *utf8 = [url dataUsingEncoding:NSUTF8StringEncoding];
    if (!utf8.length || utf8.length > outCap) return 0;
    memcpy(outBuf, utf8.bytes, (size_t)utf8.length);
    return (uint64_t)utf8.length;
}

// Register with the window so a transparent overlay cannot swallow mouse
// input or be skipped during hit testing. Keep Blood's normal delegate.
@interface TrellisDropTarget : NSObject <NSWindowDelegate, NSDraggingDestination>
@property(nonatomic, weak) id<NSWindowDelegate> owner;
@property(nonatomic, weak) NSWindow *window;
@property(nonatomic) uint32_t route;
@property(nonatomic) uint32_t pendingRoute;
@property(nonatomic, copy) NSArray<NSString *> *pending;
@end
static TrellisDropTarget *gTrellisDropTarget;
@implementation TrellisDropTarget
- (BOOL)respondsToSelector:(SEL)action {
    return [super respondsToSelector:action] || [self.owner respondsToSelector:action];
}
- (id)forwardingTargetForSelector:(SEL)action {
    return [self.owner respondsToSelector:action] ? self.owner : [super forwardingTargetForSelector:action];
}
- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender {
    if (!self.route || self.pending.count || sender.draggingSource == self ||
        ![sender.draggingPasteboard availableTypeFromArray:@[NSPasteboardTypeFileURL]]) return NSDragOperationNone;
    NSUInteger count = sender.draggingPasteboard.pasteboardItems.count;
    if (!count || count > (self.route == 1 ? 8u : 1u)) return NSDragOperationNone;
    return sender.draggingSourceOperationMask & NSDragOperationCopy;
}
- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender {
    if ([self draggingEntered:sender] == NSDragOperationNone) return NO;
    NSArray<NSPasteboardItem *> *items = sender.draggingPasteboard.pasteboardItems;
    NSMutableArray *paths = [NSMutableArray arrayWithCapacity:items.count];
    for (NSPasteboardItem *item in items) {
        NSString *value = [item stringForType:NSPasteboardTypeFileURL];
        NSURL *url = value.length ? [NSURL URLWithString:value] : nil;
        if (!url.isFileURL || (url.host.length && ![url.host isEqual:@"localhost"]) || !url.path.isAbsolutePath ||
            [url.path lengthOfBytesUsingEncoding:NSUTF8StringEncoding] > 4096) return NO;
        [paths addObject:url.path];
    }
    self.pending = paths;
    self.pendingRoute = self.route;
    [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined location:NSZeroPoint
        modifierFlags:0 timestamp:0 windowNumber:self.window.windowNumber context:nil
        subtype:0 data1:0 data2:0] atStart:NO];
    return YES;
}
@end

static void trellis_install_drop_target(NSWindow *window) {
    if (!window || (gTrellisDropTarget && window.delegate == gTrellisDropTarget)) return;
    TrellisDropTarget *destination = [TrellisDropTarget new];
    destination.window = window;
    destination.owner = window.delegate;
    gTrellisDropTarget = destination;
    window.delegate = destination;
    [window registerForDraggedTypes:@[NSPasteboardTypeFileURL]];
}

uint64_t trellis_mac_drop(uint32_t route, uint8_t *buf, uint64_t cap) {
    @autoreleasepool {
        TrellisDropTarget *view = gTrellisDropTarget;
        if (!view || !buf || !cap || !NSThread.isMainThread) return 0;
        view.route = route;
        if (view.pendingRoute != route) view.pending = nil;
        if (!view.pending.count) return 0;
        NSData *bytes = [view.pending.firstObject dataUsingEncoding:NSUTF8StringEncoding];
        view.pending = [view.pending subarrayWithRange:NSMakeRange(1, view.pending.count - 1)];
        if (!bytes.length || bytes.length > cap) return 0;
        memcpy(buf, bytes.bytes, bytes.length);
        return (uint64_t)bytes.length;
    }
}

void trellis_mac_menubar_install(uint64_t host) {
    @autoreleasepool {
        if (gStatusItem || !host) return;
        trellis_event_init_lock();
        NSWindow *window = (__bridge NSWindow *)blood_mac_nswindow(host);
        if (!window) return;
        trellis_install_drop_target(window);
        gMenuTarget = [TrellisMenuTarget new];
        gMenuTarget.window = window;
        // Handle trellis:// deep links via AppleEvent kAEGetURL (no auto-download).
        [[NSAppleEventManager sharedAppleEventManager] setEventHandler:gMenuTarget
                                                           andSelector:@selector(handleGetURL:withReplyEvent:)
                                                         forEventClass:kInternetEventClass
                                                            andEventID:kAEGetURL];
        gStatusItem = [[NSStatusBar systemStatusBar] statusItemWithLength:NSVariableStatusItemLength];
        NSImage *img = [NSImage imageWithSystemSymbolName:@"sparkles" accessibilityDescription:@"Trellis"];
        if (img) {
            img.template = YES;
            gStatusItem.button.image = img;
        } else {
            gStatusItem.button.title = @"T";
        }
        NSMenu *menu = [[NSMenu alloc] initWithTitle:@"Trellis"];
        NSMenuItem *launchItem = [[NSMenuItem alloc] initWithTitle:@"Palette rapide…" action:@selector(openLauncher:) keyEquivalent:@""];
        launchItem.target = gMenuTarget;
        NSMenuItem *showItem = [[NSMenuItem alloc] initWithTitle:@"Afficher Trellis" action:@selector(showApp:) keyEquivalent:@""];
        showItem.target = gMenuTarget;
        NSMenuItem *hideItem = [[NSMenuItem alloc] initWithTitle:@"Masquer" action:@selector(hideApp:) keyEquivalent:@""];
        hideItem.target = gMenuTarget;
        NSMenuItem *quitItem = [[NSMenuItem alloc] initWithTitle:@"Quitter" action:@selector(quitApp:) keyEquivalent:@"q"];
        quitItem.target = gMenuTarget;
        [menu addItem:launchItem];
        [menu addItem:showItem];
        [menu addItem:hideItem];
        [menu addItem:[NSMenuItem separatorItem]];
        [menu addItem:quitItem];
        gStatusItem.menu = menu;

        // Global ⌥⇧Space hotkey (Carbon HIToolbox; opens mini-launcher palette).
        EventTypeSpec spec = { kEventClassKeyboard, kEventHotKeyPressed };
        InstallApplicationEventHandler(&trellis_hotkey_handler, 1, &spec, NULL, NULL);
        EventHotKeyID hkID = { 'TRBL', 1u };
        RegisterEventHotKey(kVK_Space, optionKey | shiftKey, hkID, GetApplicationEventTarget(), 0, &gHotKeyRef);
    }
}

@interface TrellisHttpsDelegate : NSObject <NSURLSessionDataDelegate, NSURLSessionTaskDelegate>
@property(nonatomic) int fd;
@property(nonatomic) uint64_t received;
@property(nonatomic) uint64_t maxBytes;
@property(nonatomic) int32_t statusCode;
@property(nonatomic) int32_t failCode;
@property(nonatomic, strong) dispatch_semaphore_t done;
@end

@implementation TrellisHttpsDelegate
- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task
willPerformHTTPRedirection:(NSHTTPURLResponse *)response
        newRequest:(NSURLRequest *)request
 completionHandler:(void (^)(NSURLRequest * _Nullable))completionHandler {
    (void)session;
    (void)task;
    (void)response;
    // Refuse downgrading HTTPS redirects to plain HTTP.
    if ([request.URL.scheme.lowercaseString isEqualToString:@"https"]) {
        completionHandler(request);
    } else {
        self.failCode = -1;
        completionHandler(nil);
    }
}
- (void)URLSession:(NSURLSession *)session dataTask:(NSURLSessionDataTask *)dataTask
didReceiveResponse:(NSURLResponse *)response
 completionHandler:(void (^)(NSURLSessionResponseDisposition))completionHandler {
    (void)session;
    (void)dataTask;
    if ([response isKindOfClass:NSHTTPURLResponse.class]) {
        self.statusCode = (int32_t)((NSHTTPURLResponse *)response).statusCode;
    }
    completionHandler(NSURLSessionResponseAllow);
}
- (void)URLSession:(NSURLSession *)session dataTask:(NSURLSessionDataTask *)dataTask
    didReceiveData:(NSData *)data {
    (void)session;
    if (self.failCode != 0) {
        [dataTask cancel];
        return;
    }
    if (data.length > self.maxBytes - self.received) {
        self.failCode = -2;
        [dataTask cancel];
        return;
    }
    const uint8_t *ptr = (const uint8_t *)data.bytes;
    size_t left = (size_t)data.length;
    while (left > 0) {
        ssize_t w = write(self.fd, ptr, left);
        if (w <= 0) {
            self.failCode = -3;
            [dataTask cancel];
            return;
        }
        ptr += w;
        left -= (size_t)w;
        self.received += (uint64_t)w;
    }
}
- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task
didCompleteWithError:(NSError *)error {
    (void)session;
    (void)task;
    if (error && self.failCode == 0) {
        self.failCode = -4;
    }
    dispatch_semaphore_signal(self.done);
}
@end

// Strict HTTPS-only bounded atomic GET into outPath.
// Returns HTTP status (>0) or negative error: -1 bad URL/redirect, -2 too large, -3 I/O, -4 network/timeout.
int32_t trellis_mac_https_get(const uint8_t *urlBytes, uint64_t urlLen,
                              const uint8_t *tokBytes, uint64_t tokLen,
                              const uint8_t *outBytes, uint64_t outLen,
                              uint64_t maxBytes) {
    @autoreleasepool {
        if (!urlBytes || !urlLen || !outBytes || !outLen || maxBytes == 0) return -1;
        NSString *urlStr = [[NSString alloc] initWithBytes:urlBytes length:urlLen encoding:NSUTF8StringEncoding];
        NSURL *url = urlStr ? [NSURL URLWithString:urlStr] : nil;
        if (!url || ![url.scheme.lowercaseString isEqualToString:@"https"] || !url.host.length) return -1;
        NSString *outPath = [[NSString alloc] initWithBytes:outBytes length:outLen encoding:NSUTF8StringEncoding];
        if (!outPath.length) return -1;
        NSString *tmpPath = [outPath stringByAppendingString:@".part"];
        int fd = open(tmpPath.fileSystemRepresentation, O_WRONLY | O_CREAT | O_TRUNC | O_NOFOLLOW, 0600);
        if (fd < 0) return -3;

        TrellisHttpsDelegate *del = [TrellisHttpsDelegate new];
        del.fd = fd;
        del.maxBytes = maxBytes;
        del.done = dispatch_semaphore_create(0);

        NSURLSessionConfiguration *cfg = [NSURLSessionConfiguration ephemeralSessionConfiguration];
        cfg.timeoutIntervalForRequest = 30.0;
        cfg.timeoutIntervalForResource = 1800.0;
        NSURLSession *session = [NSURLSession sessionWithConfiguration:cfg delegate:del delegateQueue:nil];
        NSMutableURLRequest *req = [NSMutableURLRequest requestWithURL:url];
        [req setValue:@"Trellis-Desktop/3.1.3" forHTTPHeaderField:@"User-Agent"];
        if (tokBytes && tokLen > 0) {
            NSString *tok = [[NSString alloc] initWithBytes:tokBytes length:tokLen encoding:NSUTF8StringEncoding];
            if (tok.length > 0 && ![tok containsString:@"\r"] && ![tok containsString:@"\n"]) {
                [req setValue:[@"Bearer " stringByAppendingString:tok] forHTTPHeaderField:@"Authorization"];
            }
        }
        NSURLSessionDataTask *task = [session dataTaskWithRequest:req];
        [task resume];
        dispatch_semaphore_wait(del.done, DISPATCH_TIME_FOREVER);
        [session finishTasksAndInvalidate];
        close(fd);

        if (del.failCode != 0) {
            unlink(tmpPath.fileSystemRepresentation);
            return del.failCode;
        }
        if (rename(tmpPath.fileSystemRepresentation, outPath.fileSystemRepresentation) != 0) {
            unlink(tmpPath.fileSystemRepresentation);
            return -3;
        }
        return del.statusCode > 0 ? del.statusCode : -4;
    }
}

// ---------------------------------------------------------------------------
// Async strict HTTPS-only bounded atomic GET pool (non-blocking for UI loop).
// ---------------------------------------------------------------------------

@interface TrellisHttpsJob : NSObject <NSURLSessionDataDelegate, NSURLSessionTaskDelegate>
@property(nonatomic) int fd;
@property(nonatomic) uint64_t received;
@property(nonatomic) uint64_t expected;
@property(nonatomic) uint64_t maxBytes;
@property(nonatomic) int32_t statusCode;
@property(nonatomic) int32_t failCode;
@property(nonatomic) BOOL done;
@property(nonatomic) BOOL cancelled;
@property(nonatomic) BOOL resumable;
@property(nonatomic, copy) NSString *tmpPath;
@property(nonatomic, copy) NSString *outPath;
@property(nonatomic, strong) NSURLSession *session;
@property(nonatomic, strong) NSURLSessionDataTask *task;
@end

static NSLock *trellis_https_lock(void) {
    static NSLock *lock = nil;
    static dispatch_once_t once;
    dispatch_once(&once, ^{ lock = [NSLock new]; });
    return lock;
}

static NSMutableDictionary<NSNumber *, TrellisHttpsJob *> *trellis_https_jobs(void) {
    static NSMutableDictionary<NSNumber *, TrellisHttpsJob *> *jobs = nil;
    static dispatch_once_t once;
    dispatch_once(&once, ^{ jobs = [NSMutableDictionary new]; });
    return jobs;
}

static uint32_t gTrellisHttpsNextId = 1;

// A response to "bytes=start-" must finish the representation. A partial
// segment or a response for a different offset cannot complete the file.
static uint64_t trellis_range_total(NSHTTPURLResponse *http, uint64_t start, uint64_t limit) {
    NSString *range = [http valueForHTTPHeaderField:@"Content-Range"];
    if (!range || !start) return 0;
    NSRange slash = [range rangeOfString:@"/"];
    if (slash.location == NSNotFound) return 0;
    int64_t n = [[range substringFromIndex:NSMaxRange(slash)] longLongValue];
    if (n <= 0 || (uint64_t)n > limit || start >= (uint64_t)n) return 0;
    NSString *wanted = [NSString stringWithFormat:@"bytes %llu-%lld/%lld", start, n - 1, n];
    if ([range caseInsensitiveCompare:wanted] != NSOrderedSame) return 0;
    int64_t len = http.expectedContentLength;
    return len < 0 || (uint64_t)len == (uint64_t)n - start ? (uint64_t)n : 0;
}

static bool trellis_chunk_fits(uint64_t received, uint64_t count, uint64_t limit) {
    return received <= limit && count <= limit - received;
}

static bool trellis_part_owned(TrellisHttpsJob *job) {
    struct stat file, path;
    return job.fd >= 0 && !fstat(job.fd, &file) && file.st_nlink == 1 &&
        !lstat(job.tmpPath.fileSystemRepresentation, &path) &&
        path.st_dev == file.st_dev && path.st_ino == file.st_ino;
}

@implementation TrellisHttpsJob
- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task
willPerformHTTPRedirection:(NSHTTPURLResponse *)response
        newRequest:(NSURLRequest *)request
 completionHandler:(void (^)(NSURLRequest * _Nullable))completionHandler {
    (void)session;
    (void)task;
    (void)response;
    NSLock *lock = trellis_https_lock();
    [lock lock];
    BOOL aborted = self.cancelled || self.failCode != 0;
    if (!aborted && ![request.URL.scheme.lowercaseString isEqualToString:@"https"]) {
        self.failCode = -1;
        aborted = YES;
    }
    [lock unlock];
    completionHandler(aborted ? nil : request);
}

- (void)URLSession:(NSURLSession *)session dataTask:(NSURLSessionDataTask *)dataTask
didReceiveResponse:(NSURLResponse *)response
 completionHandler:(void (^)(NSURLSessionResponseDisposition))completionHandler {
    (void)session;
    NSLock *lock = trellis_https_lock();
    [lock lock];
    if (self.cancelled || self.failCode != 0 || self.fd < 0) {
        [lock unlock];
        completionHandler(NSURLSessionResponseCancel);
        return;
    }
    NSHTTPURLResponse *http = [response isKindOfClass:NSHTTPURLResponse.class] ? (id)response : nil;
    self.statusCode = (int32_t)http.statusCode;
    NSString *encoding = [http valueForHTTPHeaderField:@"Content-Encoding"];
    BOOL encoded = encoding.length && [encoding caseInsensitiveCompare:@"identity"] != NSOrderedSame;
    if (self.statusCode == 206) {
        uint64_t offset = [dataTask.originalRequest valueForHTTPHeaderField:@"Range"] ? self.received : 0;
        self.expected = encoded ? 0 : trellis_range_total(http, offset, self.maxBytes);
        if (!self.expected) self.failCode = -4;
    } else if (self.statusCode == 200) {
        // A server can ignore Range. Do not truncate before it accepts the GET.
        int64_t length = encoded ? -1 : response.expectedContentLength;
        self.expected = length > 0 ? (uint64_t)length : 0;
        if (self.expected > self.maxBytes) self.failCode = -2;
        else if (ftruncate(self.fd, 0) || lseek(self.fd, 0, SEEK_SET) < 0) self.failCode = -3;
        else self.received = 0;
    } else if (!http) self.failCode = -4;
    BOOL accept = !self.failCode && (self.statusCode == 200 || self.statusCode == 206);
    [lock unlock];
    completionHandler(accept ? NSURLSessionResponseAllow : NSURLSessionResponseCancel);
}

- (void)URLSession:(NSURLSession *)session dataTask:(NSURLSessionDataTask *)dataTask
    didReceiveData:(NSData *)data {
    (void)session;
    NSLock *lock = trellis_https_lock();
    [lock lock];
    if (self.cancelled || self.failCode != 0 || self.fd < 0 || (self.statusCode != 200 && self.statusCode != 206)) {
        [lock unlock];
        [dataTask cancel];
        return;
    }
    if (!trellis_chunk_fits(self.received, data.length, self.expected ?: self.maxBytes)) {
        self.failCode = -2;
        [lock unlock];
        [dataTask cancel];
        return;
    }
    const uint8_t *ptr = (const uint8_t *)data.bytes;
    size_t left = (size_t)data.length;
    int fd = self.fd;
    while (left > 0) {
        ssize_t w = write(fd, ptr, left);
        if (w < 0 && errno == EINTR) continue;
        if (w <= 0) {
            self.failCode = -3;
            [lock unlock];
            [dataTask cancel];
            return;
        }
        ptr += w;
        left -= (size_t)w;
        self.received += (uint64_t)w;
    }
    [lock unlock];
}

- (void)URLSession:(NSURLSession *)session task:(NSURLSessionTask *)task
didCompleteWithError:(NSError *)error {
    NSLock *lock = trellis_https_lock();
    [lock lock];
    // Retry an unsatisfiable range once, preserving the prefix until a full
    // response arrives. The replacement request has no Range to retry again.
    if (!self.cancelled && !self.failCode && self.statusCode == 416 &&
        [task.originalRequest valueForHTTPHeaderField:@"Range"]) {
        NSMutableURLRequest *full = [task.originalRequest mutableCopy];
        [full setValue:nil forHTTPHeaderField:@"Range"];
        self.statusCode = 0;
        NSURLSessionDataTask *next = [session dataTaskWithRequest:full];
        self.task = next;
        [lock unlock];
        [next resume];
        return;
    }
    BOOL accepted = self.statusCode == 200 || self.statusCode == 206;
    if (!self.cancelled && !self.failCode && (accepted || !self.statusCode)) {
        if (error || !accepted || (self.expected && self.received != self.expected)) self.failCode = -4;
    }
    if (!self.cancelled) {
        if (!trellis_part_owned(self)) self.failCode = -3;
        else if (accepted && !self.failCode) {
            if (rename(self.tmpPath.fileSystemRepresentation, self.outPath.fileSystemRepresentation)) self.failCode = -3;
        } else if (!self.resumable || !self.received) {
            unlink(self.tmpPath.fileSystemRepresentation);
        }
    }
    if (self.fd >= 0) close(self.fd);
    self.fd = -1;
    self.done = YES;
    self.task = nil;
    self.session = nil;
    [lock unlock];
    [session finishTasksAndInvalidate];
}
@end

// 0 = running, >0 = HTTP status done, -1 bad URL/redirect, -2 too large, -3 I/O, -4 network, -5 cancelled, -6 unknown handle.
int32_t trellis_mac_https_poll(uint32_t handle) {
    if (handle == 0) return -6;
    NSLock *lock = trellis_https_lock();
    [lock lock];
    TrellisHttpsJob *job = trellis_https_jobs()[@(handle)];
    int32_t res = -6;
    if (job) {
        if (!job.done) res = 0;
        else if (job.failCode != 0) res = job.failCode;
        else res = job.statusCode > 0 ? job.statusCode : -4;
    }
    [lock unlock];
    return res;
}

uint64_t trellis_mac_https_received(uint32_t handle) {
    if (handle == 0) return 0;
    NSLock *lock = trellis_https_lock();
    [lock lock];
    TrellisHttpsJob *job = trellis_https_jobs()[@(handle)];
    uint64_t n = job ? job.received : 0;
    [lock unlock];
    return n;
}

uint64_t trellis_mac_https_expected(uint32_t handle) {
    if (handle == 0) return 0;
    NSLock *lock = trellis_https_lock();
    [lock lock];
    TrellisHttpsJob *job = trellis_https_jobs()[@(handle)];
    uint64_t n = job ? job.expected : 0;
    [lock unlock];
    return n;
}

void trellis_mac_https_cancel(uint32_t handle) {
    if (handle == 0) return;
    NSURLSession *session = nil;
    NSURLSessionDataTask *task = nil;
    NSLock *lock = trellis_https_lock();
    [lock lock];
    NSMutableDictionary<NSNumber *, TrellisHttpsJob *> *jobs = trellis_https_jobs();
    TrellisHttpsJob *job = jobs[@(handle)];
    if (job) {
        job.cancelled = YES;
        if (job.failCode == 0) job.failCode = -5;
        if (trellis_part_owned(job)) unlink(job.tmpPath.fileSystemRepresentation);
        if (job.fd >= 0) { close(job.fd); job.fd = -1; }
        task = job.task;
        session = job.session;
        job.task = nil;
        job.session = nil;
        [jobs removeObjectForKey:@(handle)];
    }
    [lock unlock];
    [task cancel];
    [session invalidateAndCancel];
}

void trellis_mac_https_release(uint32_t handle) {
    if (handle == 0) return;
    NSLock *lock = trellis_https_lock();
    [lock lock];
    NSMutableDictionary<NSNumber *, TrellisHttpsJob *> *jobs = trellis_https_jobs();
    TrellisHttpsJob *job = jobs[@(handle)];
    BOOL stillRunning = job && !job.done;
    if (job && !stillRunning) {
        [jobs removeObjectForKey:@(handle)];
    }
    [lock unlock];
    if (stillRunning) trellis_mac_https_cancel(handle);
}

// Shared by metadata and resumable payload requests.
static uint32_t trellis_https_begin(const uint8_t *urlBytes, uint64_t urlLen,
                                       const uint8_t *tokBytes, uint64_t tokLen,
                                       const uint8_t *outBytes, uint64_t outLen,
                                       uint64_t maxBytes, uint64_t offset, BOOL resumable) {
    @autoreleasepool {
        if (!urlBytes || !urlLen || !outBytes || !outLen || !maxBytes ||
            memchr(outBytes, 0, outLen) || memchr(urlBytes, 0, urlLen)) return 0;
        NSString *urlStr = [[NSString alloc] initWithBytes:urlBytes length:urlLen encoding:NSUTF8StringEncoding];
        NSURL *url = urlStr ? [NSURL URLWithString:urlStr] : nil;
        if (!url || ![url.scheme.lowercaseString isEqualToString:@"https"] || !url.host.length) return 0;
        NSString *outPath = [[NSString alloc] initWithBytes:outBytes length:outLen encoding:NSUTF8StringEncoding];
        if (!outPath.length) return 0;
        NSString *tmpPath = [outPath stringByAppendingString:@".part"];
        // Lock before inspecting or modifying the prefix, including for a
        // fresh request from another process targeting the same destination.
        int fd = open(tmpPath.fileSystemRepresentation, O_WRONLY | O_CREAT | O_NOFOLLOW | O_EXLOCK | O_NONBLOCK, 0600);
        if (fd < 0) return 0;
        struct stat st;
        if (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_nlink != 1) {
            close(fd);
            return 0;
        }
        uint64_t resumeAt = offset && offset < maxBytes && (uint64_t)st.st_size == offset ? offset : 0;
        if (resumeAt && lseek(fd, 0, SEEK_END) != st.st_size) { close(fd); return 0; }

        TrellisHttpsJob *job = [TrellisHttpsJob new];
        job.fd = fd;
        job.resumable = resumable;
        job.maxBytes = maxBytes;
        job.received = resumeAt;
        job.tmpPath = tmpPath;
        job.outPath = outPath;

        NSURLSessionConfiguration *cfg = [NSURLSessionConfiguration ephemeralSessionConfiguration];
        cfg.timeoutIntervalForRequest = 30.0;
        cfg.timeoutIntervalForResource = 1800.0;
        NSURLSession *session = [NSURLSession sessionWithConfiguration:cfg delegate:job delegateQueue:nil];
        NSMutableURLRequest *req = [NSMutableURLRequest requestWithURL:url];
        [req setValue:@"Trellis-Desktop/3.1.3" forHTTPHeaderField:@"User-Agent"];
        if (resumeAt > 0) {
            [req setValue:[NSString stringWithFormat:@"bytes=%llu-", (unsigned long long)resumeAt] forHTTPHeaderField:@"Range"];
        }
        if (resumable) [req setValue:@"identity" forHTTPHeaderField:@"Accept-Encoding"];
        if (tokBytes && tokLen > 0) {
            NSString *tok = [[NSString alloc] initWithBytes:tokBytes length:tokLen encoding:NSUTF8StringEncoding];
            if (tok.length > 0 && ![tok containsString:@"\r"] && ![tok containsString:@"\n"]) {
                [req setValue:[@"Bearer " stringByAppendingString:tok] forHTTPHeaderField:@"Authorization"];
            }
        }
        NSURLSessionDataTask *task = [session dataTaskWithRequest:req];
        job.session = session;
        job.task = task;

        NSLock *lock = trellis_https_lock();
        [lock lock];
        uint32_t handle = gTrellisHttpsNextId++;
        if (gTrellisHttpsNextId == 0) gTrellisHttpsNextId = 1;
        trellis_https_jobs()[@(handle)] = job;
        [lock unlock];

        [task resume];
        return handle;
    }
}

uint32_t trellis_mac_https_start(const uint8_t *urlBytes, uint64_t urlLen,
                                 const uint8_t *tokBytes, uint64_t tokLen,
                                 const uint8_t *outBytes, uint64_t outLen,
                                 uint64_t maxBytes) {
    return trellis_https_begin(urlBytes, urlLen, tokBytes, tokLen, outBytes, outLen, maxBytes, 0, NO);
}

uint32_t trellis_mac_https_start_range(const uint8_t *urlBytes, uint64_t urlLen,
                                       const uint8_t *tokBytes, uint64_t tokLen,
                                       const uint8_t *outBytes, uint64_t outLen,
                                       uint64_t maxBytes, uint64_t offset) {
    return trellis_https_begin(urlBytes, urlLen, tokBytes, tokLen, outBytes, outLen, maxBytes, offset, YES);
}

// Stops an active download while preserving partial bytes on disk for later resume.
void trellis_mac_https_pause(uint32_t handle) {
    if (handle == 0) return;
    NSURLSession *session = nil;
    NSURLSessionDataTask *task = nil;
    NSLock *lock = trellis_https_lock();
    [lock lock];
    NSMutableDictionary<NSNumber *, TrellisHttpsJob *> *jobs = trellis_https_jobs();
    TrellisHttpsJob *job = jobs[@(handle)];
    if (job) {
        job.cancelled = YES;
        if (job.failCode == 0) job.failCode = -5;
        if (job.fd >= 0) { close(job.fd); job.fd = -1; }
        task = job.task;
        session = job.session;
        job.task = nil;
        job.session = nil;
        [jobs removeObjectForKey:@(handle)];
    }
    [lock unlock];
    [task cancel];
    [session invalidateAndCancel];
}

// Returns available bytes for unprivileged writes on the filesystem containing `path`.
uint64_t trellis_mac_disk_free_bytes(const uint8_t *pathBytes, uint64_t pathLen) {
    @autoreleasepool {
        if (!pathBytes || !pathLen) return 0;
        NSString *p = [[NSString alloc] initWithBytes:pathBytes length:pathLen encoding:NSUTF8StringEncoding];
        if (!p.length) return 0;
        struct statvfs vfs;
        if (statvfs(p.fileSystemRepresentation, &vfs) != 0) return 0;
        return (uint64_t)vfs.f_bavail * (uint64_t)vfs.f_frsize;
    }
}

// Computes lowercase hex SHA-256 of a regular file (O_NOFOLLOW). Returns 64 or 0 on error.
uint64_t trellis_mac_sha256_file(const uint8_t *pathBytes, uint64_t pathLen, uint8_t *outBuf, uint64_t outCap) {
    @autoreleasepool {
        if (!pathBytes || !pathLen || !outBuf || outCap < 64) return 0;
        NSString *p = [[NSString alloc] initWithBytes:pathBytes length:pathLen encoding:NSUTF8StringEncoding];
        if (!p.length) return 0;
        int fd = open(p.fileSystemRepresentation, O_RDONLY | O_NOFOLLOW);
        if (fd < 0) return 0;
        struct stat st;
        if (fstat(fd, &st) != 0 || !S_ISREG(st.st_mode)) { close(fd); return 0; }
        CC_SHA256_CTX ctx;
        CC_SHA256_Init(&ctx);
        uint8_t buf[65536];
        for (;;) {
            ssize_t r = read(fd, buf, sizeof(buf));
            if (r == 0) break;
            if (r < 0) { close(fd); return 0; }
            CC_SHA256_Update(&ctx, buf, (CC_LONG)r);
        }
        close(fd);
        unsigned char digest[CC_SHA256_DIGEST_LENGTH];
        CC_SHA256_Final(digest, &ctx);
        static const char hex[] = "0123456789abcdef";
        for (int i = 0; i < CC_SHA256_DIGEST_LENGTH; i++) {
            outBuf[i * 2] = (uint8_t)hex[(digest[i] >> 4) & 0x0f];
            outBuf[i * 2 + 1] = (uint8_t)hex[digest[i] & 0x0f];
        }
        return 64;
    }
}

// Opens the native macOS file chooser (NSOpenPanel) synchronously on the main thread.
static uint64_t trellis_commit_selection(NSModalResponse response, NSURL *url, uint8_t *out, uint64_t cap) {
    if (response != NSModalResponseOK || !out || !url.isFileURL || !url.path.isAbsolutePath ||
        (url.host.length && ![url.host isEqual:@"localhost"])) return 0;
    NSData *utf8 = [url.path dataUsingEncoding:NSUTF8StringEncoding];
    if (!utf8.length || utf8.length > cap) return 0;
    memcpy(out, utf8.bytes, utf8.length);
    return utf8.length;
}

// Shared with local_picker_kind in mac_sys.blood. A save panel proposes a
// new name; the caller owns validation, exclusive creation and error reporting.
typedef NS_ENUM(uint32_t, TrellisPickerKind) {
    TrellisOpenFile = 0, TrellisOpenFolder, TrellisOpenDocument,
    TrellisSavePNG, TrellisSaveSVG, TrellisSaveWorkspace, TrellisNewModel,
    TrellisOpenWorkspace, TrellisOpenImage, TrellisOpenMedia
};

static NSSavePanel *trellis_local_panel(TrellisPickerKind kind) {
    if (kind > TrellisOpenMedia) return nil;
    if (kind >= TrellisSavePNG && kind <= TrellisNewModel) {
        NSSavePanel *save = [NSSavePanel savePanel];
        save.canCreateDirectories = YES;
        save.extensionHidden = NO;
        if (kind == TrellisNewModel) {
            save.nameFieldStringValue = @"Trellis-EXL3";
        } else {
            save.nameFieldStringValue = kind == TrellisSavePNG ? @"Trellis.png" :
                kind == TrellisSaveSVG ? @"Trellis.svg" : @"Trellis.json";
            save.allowedContentTypes = @[kind == TrellisSavePNG ? UTTypePNG :
                kind == TrellisSaveSVG ? UTTypeSVG : UTTypeJSON];
        }
        return save;
    }
    NSOpenPanel *open = [NSOpenPanel openPanel];
    open.canChooseFiles = kind != TrellisOpenFolder;
    open.canChooseDirectories = kind == TrellisOpenFolder || kind == TrellisOpenDocument;
    open.canCreateDirectories = open.canChooseDirectories;
    open.allowsMultipleSelection = NO;
    if (kind == TrellisOpenWorkspace) open.allowedContentTypes = @[UTTypeJSON];
    if (kind == TrellisOpenImage) open.allowedContentTypes = @[UTTypeImage];
    if (kind == TrellisOpenMedia) open.allowedContentTypes = @[UTTypePNG, UTTypeJPEG, UTTypeWebP, UTTypeWAV];
    return open;
}

uint64_t trellis_mac_pick_file(uint8_t *outBuf, uint64_t outCap, uint32_t kind) {
    if (!outBuf || outCap == 0) return 0;
    __block uint64_t written = 0;
    void (^block)(void) = ^{
        @autoreleasepool {
            NSSavePanel *panel = trellis_local_panel(kind);
            if (!panel) return;
            NSModalResponse response = [panel runModal];
            written = trellis_commit_selection(response, panel.URL, outBuf, outCap);
        }
    };
    if ([NSThread isMainThread]) block();
    else dispatch_sync(dispatch_get_main_queue(), block);
    return written;
}

// Extracts UTF-8 text per page using PDFKit; falls back to local on-device Vision OCR
// on scanned pages (< 20 non-whitespace chars). Never uploads data anywhere.
// Returns page count (>0), -1 unreadable, -2 locked/encrypted, -3 empty/corrupt, -4 write error.
int32_t trellis_mac_pdf_extract(const uint8_t *pdfBytes, uint64_t pdfLen,
                                const uint8_t *outBytes, uint64_t outLen,
                                uint64_t maxPages) {
    @autoreleasepool {
        if (!pdfBytes || !pdfLen || !outBytes || !outLen) return -1;
        NSString *pdfPath = [[NSString alloc] initWithBytes:pdfBytes length:pdfLen encoding:NSUTF8StringEncoding];
        NSString *outPath = [[NSString alloc] initWithBytes:outBytes length:outLen encoding:NSUTF8StringEncoding];
        if (!pdfPath.length || !outPath.length) return -1;
        struct stat st;
        if (lstat(pdfPath.fileSystemRepresentation, &st) != 0 || !S_ISREG(st.st_mode)) return -1;
        NSURL *url = [NSURL fileURLWithPath:pdfPath];
        PDFDocument *doc = [[PDFDocument alloc] initWithURL:url];
        if (!doc) return -3;
        if (doc.isLocked) return -2;
        NSUInteger total = doc.pageCount;
        if (total == 0) return -3;
        NSUInteger limit = (maxPages > 0 && maxPages < total) ? (NSUInteger)maxPages : total;

        NSMutableString *acc = [NSMutableString new];
        NSCharacterSet *ws = [NSCharacterSet whitespaceAndNewlineCharacterSet];
        for (NSUInteger i = 0; i < limit; i++) {
            PDFPage *page = [doc pageAtIndex:i];
            if (!page) continue;
            NSString *txt = page.string ?: @"";
            NSString *trimmed = [[txt componentsSeparatedByCharactersInSet:ws] componentsJoinedByString:@""];
            BOOL usedOcr = NO;
            if (trimmed.length < 20) {
                NSImage *img = [page thumbnailOfSize:NSMakeSize(1400, 1400) forBox:kPDFDisplayBoxMediaBox];
                CGImageRef cg = img ? [img CGImageForProposedRect:NULL context:nil hints:nil] : NULL;
                if (cg) {
                    NSMutableArray<NSString *> *lines = [NSMutableArray new];
                    VNRecognizeTextRequest *req = [[VNRecognizeTextRequest alloc] initWithCompletionHandler:^(VNRequest *r, NSError *e) {
                        if (e) return;
                        for (VNRecognizedTextObservation *obs in r.results) {
                            VNRecognizedText *top = [obs topCandidates:1].firstObject;
                            if (top.string.length) [lines addObject:top.string];
                        }
                    }];
                    req.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
                    req.usesLanguageCorrection = YES;
                    req.recognitionLanguages = @[@"fr-FR", @"en-US"];
                    VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithCGImage:cg options:@{}];
                    NSError *ocrErr = nil;
                    if ([handler performRequests:@[req] error:&ocrErr] && lines.count > 0) {
                        txt = [lines componentsJoinedByString:@"\n"];
                        usedOcr = YES;
                    }
                }
            }
            if (usedOcr) [acc appendFormat:@"\n=== Page %lu [OCR] ===\n%@\n", (unsigned long)(i + 1), txt];
            else if (txt.length > 0) [acc appendFormat:@"\n=== Page %lu ===\n%@\n", (unsigned long)(i + 1), txt];
            else [acc appendFormat:@"\n=== Page %lu [aucun texte détecté] ===\n", (unsigned long)(i + 1)];
        }
        if (limit < total) {
            [acc appendFormat:@"\n[PDF tronqué : %lu / %lu pages lues]\n", (unsigned long)limit, (unsigned long)total];
        }
        NSData *utf8 = [acc dataUsingEncoding:NSUTF8StringEncoding];
        int fd = open(outPath.fileSystemRepresentation, O_WRONLY | O_CREAT | O_TRUNC | O_NOFOLLOW, 0600);
        if (fd < 0) return -4;
        const uint8_t *ptr = (const uint8_t *)utf8.bytes;
        size_t left = (size_t)utf8.length;
        while (left > 0) {
            ssize_t w = write(fd, ptr, left);
            if (w <= 0) { close(fd); unlink(outPath.fileSystemRepresentation); return -4; }
            ptr += w;
            left -= (size_t)w;
        }
        close(fd);
        return (int32_t)limit;
    }
}

// Speech permission and session state live on the UI thread. The desktop
// polls pending operations, so authorisation callbacks never start recording.
// 1 = authorised, 0 = awaiting a decision, -1 = denied or restricted.
static int trellis_speech_access(void) {
    static BOOL pending;
    switch ([SFSpeechRecognizer authorizationStatus]) {
        case SFSpeechRecognizerAuthorizationStatusAuthorized: return 1;
        case SFSpeechRecognizerAuthorizationStatusNotDetermined:
            if (!pending) {
                pending = YES;
                [SFSpeechRecognizer requestAuthorization:^(SFSpeechRecognizerAuthorizationStatus result) {
                    (void)result;
                    dispatch_async(dispatch_get_main_queue(), ^{ pending = NO; });
                }];
            }
            return 0;
        default: return -1;
    }
}

static SFSpeechRecognizer *trellis_local_recognizer(NSString *locale) {
    NSLocale *loc = [NSLocale localeWithLocaleIdentifier:locale.length ? locale : @"fr-FR"];
    SFSpeechRecognizer *rec = [[SFSpeechRecognizer alloc] initWithLocale:loc];
    if (!rec.isAvailable || !rec.supportsOnDeviceRecognition) return nil;
    rec.queue = [NSOperationQueue mainQueue];
    return rec;
}

@interface TrellisAudioImport : NSObject
@property NSString *path;
@property SFSpeechRecognizer *recognizer;
@property SFSpeechRecognitionTask *task;
@property NSString *text;
@property NSTimeInterval deadline;
@property BOOL done;
@end
@implementation TrellisAudioImport
@end

// Returns byte count (>=0), -1 unavailable, -2 failed, -3 timeout, -4 write
// error, -5 awaiting speech consent or -6 transcribing. Never requests a mic.
int32_t trellis_mac_audio_transcribe(const uint8_t *audioBytes, uint64_t audioLen,
                                     const uint8_t *localeBytes, uint64_t localeLen,
                                     const uint8_t *outBytes, uint64_t outLen) {
    static TrellisAudioImport *job;
    @autoreleasepool {
        // An empty input and destination cancel an in-flight import.
        if (!audioLen && !outLen) { [job.task cancel]; job = nil; return 0; }
        if (!audioBytes || !audioLen || !outBytes || !outLen) return -2;
        if (![[NSBundle mainBundle] bundleIdentifier]) return -1;
        NSString *audioPath = [[NSString alloc] initWithBytes:audioBytes length:audioLen encoding:NSUTF8StringEncoding];
        NSString *outPath = [[NSString alloc] initWithBytes:outBytes length:outLen encoding:NSUTF8StringEncoding];
        if (!audioPath.length || !outPath.length) return -2;
        if (job && ![job.path isEqualToString:audioPath]) {
            [job.task cancel];
            job = nil;
        }
        if (job && [SFSpeechRecognizer authorizationStatus] != SFSpeechRecognizerAuthorizationStatusAuthorized) {
            [job.task cancel];
            job = nil;
            return -1;
        }
        if (!job) {
            struct stat st;
            if (lstat(audioPath.fileSystemRepresentation, &st) != 0 || !S_ISREG(st.st_mode)) return -2;
            int access = trellis_speech_access();
            if (access <= 0) return access ? -1 : -5;
            NSString *loc = localeBytes && localeLen
                ? [[NSString alloc] initWithBytes:localeBytes length:localeLen encoding:NSUTF8StringEncoding] : nil;
            SFSpeechRecognizer *rec = trellis_local_recognizer(loc);
            if (!rec) return -1;
            SFSpeechURLRecognitionRequest *req = [[SFSpeechURLRecognitionRequest alloc]
                initWithURL:[NSURL fileURLWithPath:audioPath]];
            req.requiresOnDeviceRecognition = YES;
            req.shouldReportPartialResults = NO;
            job = [TrellisAudioImport new];
            job.path = audioPath;
            job.recognizer = rec;
            job.deadline = NSProcessInfo.processInfo.systemUptime + 30;
            __weak TrellisAudioImport *current = job;
            job.task = [rec recognitionTaskWithRequest:req resultHandler:^(SFSpeechRecognitionResult *res, NSError *err) {
                TrellisAudioImport *owner = current;
                if (!owner || owner.done || (!err && !res.isFinal)) return;
                owner.text = err ? nil : [res.bestTranscription.formattedString copy];
                owner.done = YES;
            }];
            if (!job.task) { job = nil; return -2; }
        }
        if (!job.done) {
            if (NSProcessInfo.processInfo.systemUptime < job.deadline) return -6;
            [job.task cancel];
            job = nil;
            return -3;
        }
        NSString *resultText = job.text;
        job = nil;
        if (!resultText) return -2;
        NSData *utf8 = [resultText dataUsingEncoding:NSUTF8StringEncoding];
        int fd = open(outPath.fileSystemRepresentation, O_WRONLY | O_CREAT | O_TRUNC | O_NOFOLLOW, 0600);
        if (fd < 0) return -4;
        const uint8_t *ptr = (const uint8_t *)utf8.bytes;
        size_t left = (size_t)utf8.length;
        while (left > 0) {
            ssize_t w = write(fd, ptr, left);
            if (w <= 0) { close(fd); unlink(outPath.fileSystemRepresentation); return -4; }
            ptr += w;
            left -= (size_t)w;
        }
        close(fd);
        return (int32_t)utf8.length;
    }
}

static AVAudioEngine *gDictAudio;
static SFSpeechRecognizer *gDictRec;
static SFSpeechAudioBufferRecognitionRequest *gDictReq;
static SFSpeechRecognitionTask *gDictTask;
static NSString *gDictLocale;
static NSString *gDictText = @"";
static int32_t gDictState; // 0 idle, 1 listening, 2 awaiting permission, -1 unavailable
static uint64_t gDictSession;

void trellis_mac_dictation_stop(void) {
    gDictSession++;
    gDictState = 0;
    if (gDictAudio) {
        [gDictAudio.inputNode removeTapOnBus:0];
        [gDictAudio stop];
        gDictAudio = nil;
    }
    [gDictReq endAudio];
    [gDictTask cancel];
    gDictTask = nil;
    gDictReq = nil;
    gDictRec = nil;
}

static int32_t trellis_dictation_ready(void) {
    static BOOL micPending;
    AVAuthorizationStatus mic = [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
    if (mic != AVAuthorizationStatusAuthorized && mic != AVAuthorizationStatusNotDetermined) return -1;
    int speech = trellis_speech_access();
    if (speech <= 0) return speech ? -1 : 2;
    if (!gDictRec) gDictRec = trellis_local_recognizer(gDictLocale);
    if (!gDictRec) return -1;
    if (mic == AVAuthorizationStatusNotDetermined) {
        if (!micPending) {
            micPending = YES;
            [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL granted) {
                (void)granted;
                dispatch_async(dispatch_get_main_queue(), ^{ micPending = NO; });
            }];
        }
        return 2;
    }

    AVAudioEngine *engine = [AVAudioEngine new];
    SFSpeechAudioBufferRecognitionRequest *req = [SFSpeechAudioBufferRecognitionRequest new];
    req.shouldReportPartialResults = YES;
    req.requiresOnDeviceRecognition = YES;
    AVAudioInputNode *input = engine.inputNode;
    AVAudioFormat *fmt = [input outputFormatForBus:0];
    if (!fmt || fmt.sampleRate <= 0 || fmt.channelCount == 0) return -1;
    AVAudioNodeTapBlock tap = ^(AVAudioPCMBuffer *buf, AVAudioTime *when) {
        (void)when;
        [req appendAudioPCMBuffer:buf];
    };
    NSError *err = nil;
#if defined(__MAC_27_0) && __MAC_OS_X_VERSION_MAX_ALLOWED >= __MAC_27_0
    if (@available(macOS 27.0, *)) {
        if (![input installTapOnBus:0 bufferSize:1024 format:fmt error:&err block:tap]) return -1;
    }
#endif
#if !defined(__MAC_27_0) || __MAC_OS_X_VERSION_MIN_REQUIRED < __MAC_27_0
#if defined(__MAC_27_0) && __MAC_OS_X_VERSION_MAX_ALLOWED >= __MAC_27_0
    else
#endif
    {
        [input installTapOnBus:0 bufferSize:1024 format:fmt block:tap];
    }
#endif
    [engine prepare];
    if (![engine startAndReturnError:&err]) {
        [input removeTapOnBus:0];
        return -1;
    }
    gDictAudio = engine;
    gDictReq = req;
    uint64_t session = gDictSession;
    gDictTask = [gDictRec recognitionTaskWithRequest:req resultHandler:^(SFSpeechRecognitionResult *res, NSError *taskErr) {
        dispatch_async(dispatch_get_main_queue(), ^{
            if (session != gDictSession) return;
            if (res.bestTranscription.formattedString.length) gDictText = [res.bestTranscription.formattedString copy];
            if (taskErr || res.isFinal) {
                trellis_mac_dictation_stop();
                if (taskErr) gDictState = -1;
            }
        });
    }];
    if (!gDictTask) { trellis_mac_dictation_stop(); return -1; }
    return 1;
}

int32_t trellis_mac_dictation_start(const uint8_t *localeBytes, uint64_t localeLen) {
    @autoreleasepool {
        trellis_mac_dictation_stop();
        gDictText = @"";
        if (![[NSBundle mainBundle] bundleIdentifier]) return (gDictState = -1);
        gDictLocale = localeBytes && localeLen
            ? [[NSString alloc] initWithBytes:localeBytes length:localeLen encoding:NSUTF8StringEncoding] : nil;
        gDictState = trellis_dictation_ready();
        return gDictState;
    }
}

int32_t trellis_mac_dictation_state(void) {
    if (gDictState == 2) gDictState = trellis_dictation_ready();
    if (gDictState == 1 && ([SFSpeechRecognizer authorizationStatus] != SFSpeechRecognizerAuthorizationStatusAuthorized ||
        [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio] != AVAuthorizationStatusAuthorized)) {
        trellis_mac_dictation_stop();
        gDictState = -1;
    }
    return gDictState;
}

uint64_t trellis_mac_dictation_copy_text(uint8_t *outBuf, uint64_t outCap) {
    if (!outBuf || outCap == 0) return 0;
    NSData *utf8 = [gDictText dataUsingEncoding:NSUTF8StringEncoding];
    if (!utf8.length) return 0;
    uint64_t n = MIN(outCap, (uint64_t)utf8.length);
    memcpy(outBuf, utf8.bytes, (size_t)n);
    return n;
}

// Studio keeps filesystem authority in Blood. AppKit returns edited UTF-8 only.
static int64_t trellis_edit_with(const uint8_t *path, uint64_t pathLen,
        const uint8_t *input, uint64_t inputLen, uint8_t *out, uint64_t cap, uint32_t french,
        NSModalResponse (^present)(NSAlert *)) {
    if (![NSThread isMainThread] || !out || !path || !pathLen || (!input && inputLen) || inputLen > cap) return -2;
    @autoreleasepool {
        NSString *title = [[NSString alloc] initWithBytes:path length:pathLen encoding:NSUTF8StringEncoding];
        NSString *text = inputLen ? [[NSString alloc] initWithBytes:input length:inputLen encoding:NSUTF8StringEncoding] : @"";
        if (!title || !text) return -2;
        NSAlert *alert = [[NSAlert alloc] init];
        alert.messageText = title;
        alert.informativeText = french ? @"Relisez les modifications avant de les appliquer au projet." :
                                         @"Review the changes before applying them to the project.";
        [alert addButtonWithTitle:french ? @"Relire" : @"Review"];
        [alert addButtonWithTitle:french ? @"Annuler" : @"Cancel"];
        NSScrollView *scroll = [[NSScrollView alloc] initWithFrame:NSMakeRect(0,0,600,370)];
        scroll.hasVerticalScroller = YES;
        scroll.borderType = NSBezelBorder;
        NSTextView *view = [[NSTextView alloc] initWithFrame:scroll.contentView.bounds];
        view.font = [NSFont monospacedSystemFontOfSize:13 weight:NSFontWeightRegular];
        view.richText = NO;
        view.allowsUndo = YES;
        view.automaticQuoteSubstitutionEnabled = NO;
        view.automaticDashSubstitutionEnabled = NO;
        view.automaticTextReplacementEnabled = NO;
        view.automaticSpellingCorrectionEnabled = NO;
        view.continuousSpellCheckingEnabled = NO;
        view.textContainerInset = NSMakeSize(10,10);
        view.verticallyResizable = YES;
        view.autoresizingMask = NSViewWidthSizable;
        view.string = text;
        scroll.documentView = view;
        alert.accessoryView = scroll;
        alert.window.initialFirstResponder = view;
        if (present(alert) != NSAlertFirstButtonReturn) return -1;
        NSData *bytes = [view.string dataUsingEncoding:NSUTF8StringEncoding];
        if (!bytes || bytes.length > cap) return -2;
        if (bytes.length) memcpy(out, bytes.bytes, bytes.length);
        return (int64_t)bytes.length;
    }
}

int64_t trellis_mac_studio_edit(const uint8_t *path, uint64_t pathLen,
        const uint8_t *input, uint64_t inputLen, uint8_t *out, uint64_t cap, uint32_t french) {
    return trellis_edit_with(path, pathLen, input, inputLen, out, cap, french,
                             ^NSModalResponse(NSAlert *alert) { return [alert runModal]; });
}
