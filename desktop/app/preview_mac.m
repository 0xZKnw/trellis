// Native host for the single preview surface declared by Blood. All routing,
// source selection and layout are owned by the conversation view.
#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>
#include <stdint.h>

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
