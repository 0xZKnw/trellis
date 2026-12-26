// One isolated 960×640 HTML preview. No desktop capture API, pasteboard,
// system keystrokes, persisted web data, or model-supplied JavaScript.
#import <AppKit/AppKit.h>
#import <WebKit/WebKit.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

static const NSUInteger maxReply = 7000000;
static const NSUInteger maxAsset = 8 * 1024 * 1024;
static const NSUInteger maxPage = 32 * 1024 * 1024;

// Open relative to a pinned directory descriptor. Neither a symlink swap
// nor a request for a hidden or parent path may redirect a resource read.
static NSData *projectAsset(int root, NSString *relative) {
    if (root < 0 || !relative.length || relative.length > 4096 ||
        [relative hasPrefix:@"/"] || [relative containsString:@"\\"] ||
        [relative rangeOfCharacterFromSet:NSCharacterSet.controlCharacterSet].location != NSNotFound) return nil;
    int fd = dup(root);
    for (NSString *part in [relative componentsSeparatedByString:@"/"]) {
        if (fd < 0) return nil;
        if (!part.length || [part hasPrefix:@"."] || !part.fileSystemRepresentation) {
            close(fd);
            return nil;
        }
        int child = openat(fd, part.fileSystemRepresentation, O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK);
        close(fd);
        fd = child;
    }
    if (fd < 0) return nil;
    struct stat st;
    if (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_size < 0 || st.st_size > (off_t)maxAsset) {
        close(fd);
        return nil;
    }
    NSMutableData *data = [NSMutableData dataWithLength:(NSUInteger)st.st_size];
    NSUInteger used = 0;
    while (used < data.length) {
        ssize_t n = read(fd, (uint8_t *)data.mutableBytes + used, data.length - used);
        if (n <= 0) { close(fd); return nil; }
        used += (NSUInteger)n;
    }
    close(fd);
    return data;
}

static BOOL secondsOK(id n) {
    return [n isKindOfClass:NSNumber.class] && isfinite([n doubleValue]) && [n doubleValue] >= 0 && [n doubleValue] <= 30;
}

static BOOL validSteps(NSArray *steps, NSNumber *wait) {
    if (![steps isKindOfClass:NSArray.class] || steps.count > 64 || !secondsOK(wait)) return NO;
    NSUInteger pictures = 0;
    double delay = wait.doubleValue;
    for (NSDictionary *step in steps) {
        if (![step isKindOfClass:NSDictionary.class] || step.count != (step[@"hold"] && step[@"seconds"] ? 2 : 1)) return NO;
        if (step[@"wait"]) {
            if (!secondsOK(step[@"wait"])) return NO;
            delay += [step[@"wait"] doubleValue];
        } else if (step[@"snapshot"]) {
            if (![step[@"snapshot"] isKindOfClass:NSString.class]) return NO;
            pictures++;
        } else if (step[@"press"] || step[@"hold"]) {
            id keys = step[@"press"] ?: step[@"hold"];
            if ([keys isKindOfClass:NSString.class]) keys = @[keys];
            if (![keys isKindOfClass:NSArray.class] || ![keys count] || [keys count] > 32) return NO;
            for (NSString *key in keys) if (![key isKindOfClass:NSString.class] || !key.length || key.length > 32) return NO;
            if (step[@"hold"]) {
                if (!secondsOK(step[@"seconds"])) return NO;
                delay += [step[@"seconds"] doubleValue];
            }
        } else if (step[@"click"]) {
            id point = step[@"click"];
            if ([point isKindOfClass:NSString.class]) continue;
            if (![point isKindOfClass:NSArray.class] || [point count] != 2) return NO;
            for (NSUInteger i = 0; i < 2; i++) {
                if (![point[i] isKindOfClass:NSNumber.class] || !isfinite([point[i] doubleValue]) ||
                    [point[i] doubleValue] < 0 || [point[i] doubleValue] >= (i ? 640 : 960)) return NO;
            }
        } else if (![step[@"type"] isKindOfClass:NSString.class]) return NO;
    }
    if (!steps.lastObject[@"snapshot"]) pictures++;
    return pictures <= 4 && delay <= 60;
}

// AppKit considers a window outside every screen occluded. WebKit suspends
// requestAnimationFrame in occluded windows, freezing animated project previews.
@interface TrellisCaptureWindow : NSWindow
@end
@implementation TrellisCaptureWindow
- (NSWindowOcclusionState)occlusionState { return NSWindowOcclusionStateVisible; }
- (BOOL)canBecomeKeyWindow { return NO; }
- (BOOL)canBecomeMainWindow { return NO; }
@end

@interface TrellisHTMLCapture : NSObject <WKNavigationDelegate, WKURLSchemeHandler>
@property(nonatomic) int root;
@property(nonatomic) BOOL started;
@property(nonatomic) NSUInteger next, total;
@property(nonatomic, strong) WKWebView *web;
@property(nonatomic, strong) NSWindow *window;
@property(nonatomic, strong) NSDictionary *request;
@property(nonatomic, strong) NSMutableArray *pictures, *reports;
@property(nonatomic, strong) NSData *reply;
- (void)begin;
- (void)advance;
- (void)finish:(NSString *)error;
@end

static TrellisHTMLCapture *current;

@implementation TrellisHTMLCapture

- (void)finish:(NSString *)error {
    if (_reply) return;
    NSDictionary *response = error ? @{@"error":error} :
        @{@"images":_pictures, @"report":[_reports componentsJoinedByString:@"\n"]};
    _reply = [NSJSONSerialization dataWithJSONObject:response options:0 error:nil];
    if (!_reply || _reply.length > maxReply)
        _reply = [@"{\"error\":\"Preview exceeds the image limit. Request fewer snapshots.\"}" dataUsingEncoding:NSUTF8StringEncoding];
    _web.navigationDelegate = nil;
    [_web stopLoading];
    [_window orderOut:nil];
    _window.contentView = nil;
    _window = nil;
    _web = nil;
    if (_root >= 0) { close(_root); _root = -1; }
}

- (void)begin {
    _pictures = [NSMutableArray array];
    _reports = [NSMutableArray array];
    WKWebViewConfiguration *config = [WKWebViewConfiguration new];
    config.websiteDataStore = WKWebsiteDataStore.nonPersistentDataStore;
    config.preferences.javaScriptCanOpenWindowsAutomatically = NO;
    config.mediaTypesRequiringUserActionForPlayback = WKAudiovisualMediaTypeAll;
    [config setURLSchemeHandler:self forURLScheme:@"trellis-project"];
    NSString *monitor =
        @"(()=>{const report={errors:[],frames:0};window.__trellisReport=report;"
        "const log=x=>{if(report.errors.length<10)report.errors.push(String(x).slice(0,240))};"
        "window.addEventListener('error',e=>log(e.message||e.target?.src||e.target?.href||'resource failed'),true);"
        "window.addEventListener('unhandledrejection',e=>log(e.reason));"
        "const original=console.error;console.error=(...args)=>{log(args.join(' '));original.apply(console,args)};"
        "requestAnimationFrame(function tick(){report.frames++;requestAnimationFrame(tick)})})()";
    [config.userContentController addUserScript:[[WKUserScript alloc] initWithSource:monitor
        injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    NSRect frame = NSMakeRect(-40000, -40000, 960, 640);
    _window = [[TrellisCaptureWindow alloc] initWithContentRect:frame styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    _window.releasedWhenClosed = NO;
    _window.excludedFromWindowsMenu = YES;
    _window.ignoresMouseEvents = YES;
    _web = [[WKWebView alloc] initWithFrame:NSMakeRect(0, 0, 960, 640) configuration:config];
    _web.navigationDelegate = self;
    _window.contentView = _web;
    [_window orderBack:nil];
    NSURLComponents *u = [NSURLComponents new];
    u.scheme = @"trellis-project";
    u.host = @"local";
    u.path = [@"/" stringByAppendingString:_request[@"path"]];
    if (!u.URL) { [self finish:@"Invalid project URL."]; return; }
    [_web loadRequest:[NSURLRequest requestWithURL:u.URL]];
    __weak TrellisHTMLCapture *weak = self;
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 75 * NSEC_PER_SEC), dispatch_get_main_queue(), ^{
        [weak finish:@"HTML preview timed out."];
    });
}

- (void)webView:(WKWebView *)web startURLSchemeTask:(id<WKURLSchemeTask>)task {
    NSURL *url = task.request.URL;
    NSString *path = url.path;
    NSDictionary *types = @{@"htm":@"text/html", @"html":@"text/html", @"css":@"text/css",
        @"js":@"text/javascript", @"mjs":@"text/javascript", @"json":@"application/json",
        @"png":@"image/png", @"jpg":@"image/jpeg", @"jpeg":@"image/jpeg", @"webp":@"image/webp",
        @"gif":@"image/gif", @"svg":@"image/svg+xml", @"woff":@"font/woff", @"woff2":@"font/woff2",
        @"ttf":@"font/ttf", @"wasm":@"application/wasm", @"txt":@"text/plain"};
    NSString *mime = types[path.pathExtension.lowercaseString];
    NSData *data = nil;
    if (mime && [url.host isEqual:@"local"] && [path hasPrefix:@"/"] && _total < maxPage)
        data = projectAsset(_root, [path substringFromIndex:1]);
    if (!data || (_total += data.length) > maxPage) {
        [task didFailWithError:[NSError errorWithDomain:NSURLErrorDomain code:NSURLErrorNoPermissionsToReadFile userInfo:nil]];
        return;
    }
    NSString *policy = @"default-src 'self' data: blob:; connect-src 'self'; script-src 'self' 'unsafe-inline' blob:; style-src 'self' 'unsafe-inline'; frame-src 'none'; worker-src 'none'; object-src 'none'; form-action 'none'; base-uri 'none'";
    NSDictionary *headers = @{@"Content-Type":mime, @"Content-Security-Policy":policy, @"X-Content-Type-Options":@"nosniff"};
    [task didReceiveResponse:[[NSHTTPURLResponse alloc] initWithURL:url statusCode:200 HTTPVersion:@"HTTP/1.1" headerFields:headers]];
    [task didReceiveData:data];
    [task didFinish];
}

- (void)webView:(WKWebView *)web stopURLSchemeTask:(id<WKURLSchemeTask>)task {}
- (void)webView:(WKWebView *)web decidePolicyForNavigationAction:(WKNavigationAction *)action
    decisionHandler:(void (^)(WKNavigationActionPolicy))handler {
    NSURL *url = action.request.URL;
    BOOL allowed = !_started && action.targetFrame.isMainFrame && [url.scheme isEqual:@"trellis-project"] && [url.host isEqual:@"local"];
    handler(allowed ? WKNavigationActionPolicyAllow : WKNavigationActionPolicyCancel);
}
- (void)webView:(WKWebView *)web didFailNavigation:(WKNavigation *)nav withError:(NSError *)error { [self finish:error.localizedDescription]; }
- (void)webView:(WKWebView *)web didFailProvisionalNavigation:(WKNavigation *)nav withError:(NSError *)error { [self finish:error.localizedDescription]; }
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)web { [self finish:@"Preview process exited."]; }

- (void)after:(double)seconds {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(seconds * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        if (!self.reply) [self advance];
    });
}
- (void)webView:(WKWebView *)web didFinishNavigation:(WKNavigation *)nav {
    if (_started) return;
    _started = YES;
    [self after:[_request[@"wait"] doubleValue]];
}

- (void)picture:(NSString *)label {
    WKSnapshotConfiguration *conf = [WKSnapshotConfiguration new];
    conf.snapshotWidth = @960;
    [_web takeSnapshotWithConfiguration:conf completionHandler:^(NSImage *image, NSError *error) {
        if (self.reply) return;
        if (!image) { [self finish:error.localizedDescription ?: @"No preview."]; return; }
        NSBitmapImageRep *pixels = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:960 pixelsHigh:640
            bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSCalibratedRGBColorSpace bytesPerRow:0 bitsPerPixel:0];
        [NSGraphicsContext saveGraphicsState];
        NSGraphicsContext.currentContext = [NSGraphicsContext graphicsContextWithBitmapImageRep:pixels];
        [image drawInRect:NSMakeRect(0,0,960,640)];
        [NSGraphicsContext restoreGraphicsState];
        NSData *png = [pixels representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        if (!png.length) { [self finish:@"Failed to encode PNG."]; return; }
        [self.pictures addObject:[png base64EncodedStringWithOptions:0]];
        [self.web evaluateJavaScript:@"JSON.stringify([window.__trellisReport,document.body?.innerText?.slice(0,512)]).slice(0,3000)"
            completionHandler:^(id value, NSError *__unused ignored) {
                if (self.reply) return;
                [self.reports addObject:[NSString stringWithFormat:@"%@ %@", label, [value isKindOfClass:NSString.class] ? value : @""]];
                [self advance];
            }];
    }];
}

- (void)advance {
    if (_reply) return;
    NSArray *steps = _request[@"steps"];
    if (_next == steps.count) {
        _next++;
        if (![steps.lastObject objectForKey:@"snapshot"]) { [self picture:@"final"]; return; }
    }
    if (_next > steps.count) { [self finish:nil]; return; }
    NSDictionary *step = steps[_next++];
    if (step[@"snapshot"]) { [self picture:step[@"snapshot"]]; return; }
    if (step[@"wait"]) { [self after:[step[@"wait"] doubleValue]]; return; }
    // Arguments are transferred by WebKit, never interpolated into code.
    NSString *source =
        @"const target=document.activeElement||document.body;"
        "const fire=(k,type)=>target.dispatchEvent(new KeyboardEvent(type,{bubbles:true,cancelable:true,key:k,code:/^[a-z]$/i.test(k)?'Key'+k.toUpperCase():k===' '?'Space':k}));"
        "if(step.press||step.hold){let keys=step.press||step.hold;if(!Array.isArray(keys))keys=[keys];"
        "if(step.press){for(const k of keys){fire(k,'keydown');fire(k,'keyup')}}"
        "else{for(const k of keys)fire(k,'keydown');await new Promise(r=>setTimeout(r,step.seconds*1000));for(const k of keys)fire(k,'keyup')}}"
        "else if(step.click){const xy=Array.isArray(step.click);const el=xy?document.elementFromPoint(...step.click):document.querySelector(step.click);"
        "if(!el)throw new Error('Click target not found');const b=el.getBoundingClientRect();const [x,y]=xy?step.click:[b.x+b.width/2,b.y+b.height/2];"
        "el.focus();for(const t of ['pointerdown','mousedown','pointerup','mouseup','click'])el.dispatchEvent(new (t.startsWith('pointer')?PointerEvent:MouseEvent)(t,{bubbles:true,clientX:x,clientY:y}))}"
        "else if('type' in step){if('value' in target)target.value+=step.type;else if(target.isContentEditable)target.textContent+=step.type;"
        "else throw new Error('No editable selection');target.dispatchEvent(new Event('input',{bubbles:true}))}";
    [_web callAsyncJavaScript:source arguments:@{@"step":step} inFrame:nil inContentWorld:WKContentWorld.pageWorld
        completionHandler:^(id __unused value, NSError *error) {
            if (error) [self finish:error.localizedDescription];
            else [self after:0.08];
        }];
}
@end

void trellis_capture_cancel(void) {
    [current finish:@"Cancelled."];
    current = nil;
}

int32_t trellis_capture_start(const uint8_t *input, uint64_t length) {
    @autoreleasepool {
        if (!NSThread.isMainThread || !input || !length || length > 65536) return 0;
        NSDictionary *req = [NSJSONSerialization JSONObjectWithData:[NSData dataWithBytes:input length:length] options:0 error:nil];
        if (![req isKindOfClass:NSDictionary.class] || ![req[@"path"] isKindOfClass:NSString.class] ||
            ![req[@"root"] isKindOfClass:NSString.class] || ![req[@"root"] hasPrefix:@"/"] || [req[@"root"] isEqual:@"/"] ||
            !validSteps(req[@"steps"],req[@"wait"])) return 0;
        int root = open([req[@"root"] fileSystemRepresentation], O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
        if (root < 0) return 0;
        trellis_capture_cancel();
        current = [TrellisHTMLCapture new];
        current.root = root;
        current.request = req;
        [current begin];
        return 1;
    }
}
int64_t trellis_capture_size(void) { return current ? (int64_t)current.reply.length : -1; }
uint64_t trellis_capture_copy(uint8_t *out, uint64_t cap) {
    if (!out || !current.reply.length || current.reply.length > cap) return 0;
    uint64_t len = current.reply.length;
    memcpy(out, current.reply.bytes, len);
    current = nil;
    return len;
}
