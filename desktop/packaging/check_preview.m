// Isolated integration test. Run on macOS under the same GPU lock as renders.
#import "../app/macos/preview_mac.m"
static NSWindow *hostWindow;
void *blood_mac_nswindow(uint64_t host) {
    return host == 1 ? (__bridge void *)hostWindow : NULL;
}

static void present(const char *key, NSString *page, float y, float clipY) {
    NSData *utf8 = [page dataUsingEncoding:NSUTF8StringEncoding];
    trellis_code_present(1, (const uint8_t *)key, strlen(key), utf8.bytes, utf8.length,
                         12, y, 640, 440, 0, clipY, 800, 600, 0);
}

@interface SnapshotDelegate : NSObject <WKNavigationDelegate>
@property(nonatomic, strong) id<WKNavigationDelegate> original;
@property(nonatomic, strong) NSString *source;
@property(nonatomic, strong) NSString *path;
@end

@implementation SnapshotDelegate
- (void)webView:(WKWebView *)web decidePolicyForNavigationAction:(WKNavigationAction *)action
 decisionHandler:(void (^)(WKNavigationActionPolicy))handler {
    [self.original webView:web decidePolicyForNavigationAction:action decisionHandler:handler];
}
- (void)webView:(WKWebView *)web didFinishNavigation:(WKNavigation *)nav {
    [web takeSnapshotWithConfiguration:nil completionHandler:^(NSImage *image, NSError *error) {
        if (error || !image) { NSLog(@"snapshot: %@", error); exit(2); }
        NSBitmapImageRep *bitmap = [NSBitmapImageRep imageRepWithData:image.TIFFRepresentation];
        NSData *png = [bitmap representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        if (![png writeToFile:self.path atomically:YES]) exit(3);
        NSColor *color = [[bitmap colorAtX:bitmap.pixelsWide/2 y:bitmap.pixelsHigh/2]
                         colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
        NSLog(@"pixel %.3f %.3f %.3f", color.redComponent, color.greenComponent, color.blueComponent);
        if (color.greenComponent < .65 || color.redComponent > .25) exit(4);
        // A test-only parent listener records the child result. No native
        // script message handler is registered in the production preview.
        NSString *probe = @"<form action='http://127.0.0.1:49025/form'></form><script>"
            "const blocked=new Set();"
            "document.addEventListener('securitypolicyviolation',e=>blocked.add(e.effectiveDirective));"
            "let isolated=false; try{parent.document.body}catch(e){isolated=true}"
            "let popup=false; try{popup=!window.open('about:blank')}catch(e){popup=true}"
            "try{document.forms[0].submit()}catch(e){}"
            "const fail=url=>fetch(url).then(()=>false,()=>true);"
            "Promise.all([fail('http://127.0.0.1:49025/resource'),fail(FILE_URL)])"
            ".then(results=>{window.onmessage=()=>parent.postMessage({isolated,popup,results,blocked:[...blocked]},'*')})"
            "</script>";
        // Use the known, existing PNG from this isolated run as the file fixture.
        NSString *file = [NSURL fileURLWithPath:self.path].absoluteString;
        NSString *url = [[NSString alloc] initWithData:[NSJSONSerialization dataWithJSONObject:@[file] options:0 error:nil] encoding:NSUTF8StringEncoding];
        probe = [probe stringByReplacingOccurrencesOfString:@"FILE_URL" withString:[url stringByAppendingString:@"[0]"]];
        [web evaluateJavaScript:@"window.checkResult=null;window.onmessage=e=>window.checkResult=e.data;true"
            completionHandler:^(__unused id ignored, NSError *failure) {
                if (failure) { NSLog(@"JS: %@", failure); exit(14); }
                NSString *encoded = [[NSString alloc] initWithData:[NSJSONSerialization dataWithJSONObject:@[probe] options:0 error:nil] encoding:NSUTF8StringEncoding];
                NSString *js = [NSString stringWithFormat:
                    @"const f=document.querySelector('iframe'); f.srcdoc=%@[0];"
                     "const check=setInterval(()=>{if(window.checkResult){clearInterval(check)}else f.contentWindow.postMessage('check','*')},20);", encoded];
                [web evaluateJavaScript:js completionHandler:^(__unused id ignored, NSError *failure) {
                    if (failure) { NSLog(@"JS: %@", failure); exit(15); }
                    [self readPolicy:web];
                }];
            }];
    }];
}
- (void)readPolicy:(WKWebView *)web {
    [web evaluateJavaScript:@"window.checkResult" completionHandler:^(id report, NSError *failure) {
        if (failure) { NSLog(@"JS: %@", failure); exit(16); }
        if (!report || (id)report == NSNull.null) {
            dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 30 * NSEC_PER_MSEC), dispatch_get_main_queue(), ^{ [self readPolicy:web]; });
            return;
        }
        NSLog(@"policy: %@", report);
        if (![report[@"isolated"] boolValue] || ![report[@"popup"] boolValue] ||
            ![report[@"results"] isEqual:@[@YES, @YES]] || ![report[@"blocked"] containsObject:@"connect-src"]) exit(17);
        for (int full = 0; full <= 1; full++) {
            activePreview.fullscreen = full;
            if (![hostWindow makeFirstResponder:web] || ![activePreview ownsFocus]) exit(18);
            NSEvent *escape = [NSEvent keyEventWithType:NSEventTypeKeyDown location:NSZeroPoint modifierFlags:0
                timestamp:NSProcessInfo.processInfo.systemUptime windowNumber:hostWindow.windowNumber context:nil
                characters:@"\033" charactersIgnoringModifiers:@"\033" isARepeat:NO keyCode:53];
            [NSApp sendEvent:escape];
            if ([activePreview ownsFocus]) exit(19);
            NSEvent *next = [NSApp nextEventMatchingMask:NSEventMaskKeyDown untilDate:NSDate.distantPast
                inMode:NSDefaultRunLoopMode dequeue:YES];
            if (full ? (next.keyCode != 53 || next.window != hostWindow) : next != nil) exit(20);
        }
        if (![hostWindow makeFirstResponder:web] || ![activePreview ownsFocus]) exit(11);
        trellis_code_hide();
        if ([activePreview ownsFocus]) exit(12);
        if (!activePreview.hidden) exit(10);
        present("id", self.source, 24, 50);
        if (activePreview.hidden || activePreview.web != web || activePreview.frame.size.height != 414 ||
            activePreview.web.frame.origin.y != -26) exit(5);
        [activePreview webViewWebContentProcessDidTerminate:web];
        if (!web.hidden || !activePreview.error || [activePreview ownsFocus]) exit(13);
        present("id2", self.source, 24, 0);
        if (activePreview.web == web || activePreview.error || activePreview.web.hidden || ((TrellisPreview *)self.original).keyMonitor) exit(6);
        trellis_code_detach();
        if (activePreview || web.window) exit(7);
        NSLog(@"preview: inline JS, isolated frame, resize, clip, focus, Escape, error, switch, close OK");
        exit(0);
    }];
}
@end

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc != 2) return 1;
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        hostWindow = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,800,600)
            styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
        SnapshotDelegate *test = [SnapshotDelegate new];
        test.path = @(argv[1]);
        test.source = @"<!doctype html><meta charset=utf-8>"
            "<body style='background:#e44'><h1>Bonjour</h1><p>Trellis · HTML</p>"
            "<script>try { parent.document.body } catch(e) { document.body.style.background='#14c896' }</script>";
        present("id", test.source, 24, 0);
        test.original = activePreview;
        activePreview.web.navigationDelegate = test;
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, 12 * NSEC_PER_SEC), dispatch_get_main_queue(), ^{ exit(8); });
        [NSApp run];
        return 9;
    }
}
