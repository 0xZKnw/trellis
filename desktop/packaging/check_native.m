// Run with check_native.py. No menu, global shortcut, device prompt or system events.
#pragma clang diagnostic push
// The standalone preview implementation is included here to call its static helpers.
#pragma clang diagnostic ignored "-Wnullability-completeness"
#import "../app/macos/preview_mac.m"
#pragma clang diagnostic pop
#import "../app/macos/agent_capture.m"
#include <assert.h>

void *blood_mac_nswindow(uint64_t host) { return NULL; }

// Exercise the real destination callbacks with a private pasteboard. Never
// initiate an interactive system drag or read the general pasteboard.
@interface LocalDrop : NSObject
@property(nonatomic, strong) NSPasteboard *draggingPasteboard;
@property(nonatomic) NSDragOperation draggingSourceOperationMask;
@property(nonatomic, weak) id draggingSource;
@end
@implementation LocalDrop
@end

@interface HostDelegate : NSObject <NSWindowDelegate>
@property(nonatomic) BOOL asked;
@end
@implementation HostDelegate
- (BOOL)windowShouldClose:(NSWindow *)window { self.asked = YES; return NO; }
@end

static NSWindow *testWindow(void) {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(100, 100, 690, 480)
        styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskResizable | NSWindowStyleMaskFullSizeContentView
        backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    trellis_restore_frame(window);
    return window;
}

// Same standard full-size title bar as ui.app.WindowSpec.standard in Blood.
// Measure the actual AppKit controls without ordering the window on screen.
// The scene tests independently require every separator and app control to
// stay out of this corner, including when a sidebar is moving.
static void testTitlebarButtons(void) {
    NSWindowStyleMask mask = NSWindowStyleMaskTitled | NSWindowStyleMaskClosable |
        NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable | NSWindowStyleMaskFullSizeContentView;
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 1180, 780)
        styleMask:mask backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    window.titlebarAppearsTransparent = YES;
    window.titleVisibility = NSWindowTitleHidden;
    const NSWindowButton controls[] = {NSWindowCloseButton, NSWindowMiniaturizeButton, NSWindowZoomButton};
    const NSSize sizes[] = {{640, 480}, {820, 600}, {1180, 780}, {1440, 900}};
    for (NSAppearanceName theme in @[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]) {
        window.appearance = [NSAppearance appearanceNamed:theme];
        for (size_t i = 0; i < sizeof(sizes) / sizeof(sizes[0]); ++i) {
            [window setContentSize:sizes[i]];
            NSView *view = window.contentView;
            [view.superview layoutSubtreeIfNeeded];
            NSRect group = NSZeroRect;
            for (size_t j = 0; j < sizeof(controls) / sizeof(controls[0]); ++j) {
                NSButton *btn = [window standardWindowButton:controls[j]];
                assert(btn && btn.window == window && btn.enabled && !btn.hidden);
                NSRect box = [view convertRect:btn.bounds fromView:btn];
                if (!view.isFlipped) box.origin.y = NSHeight(view.bounds) - NSMaxY(box);
                assert(!NSIsEmptyRect(box) && NSContainsRect(view.bounds, box));
                assert(j == 0 || NSMinX(box) >= NSMaxX(group));
                group = NSUnionRect(group, box);
            }
            printf("AppKit %s %.0f x %.0f traffic lights %.1f..%.1f x %.1f..%.1f pt\n",
                theme.UTF8String, sizes[i].width, sizes[i].height,
                NSMinX(group), NSMaxX(group), NSMinY(group), NSMaxY(group));
            assert(!window.isVisible && NSMaxX(group) <= 79 && NSMaxY(group) <= 36);
        }
    }
    [window close];
    puts("PASS native close, minimize and zoom button bounds");
}

static void testWindowPreferences(void) {
    NSRect visible = NSScreen.mainScreen.visibleFrame;
    assert(!NSIsEmptyRect(visible));
    for (NSValue *frame in @[[NSValue valueWithRect:visible],
                             [NSValue valueWithRect:NSInsetRect(visible, 85, 68)]]) {
        @autoreleasepool {
            NSWindow *first = testWindow();
            [first setFrame:frame.rectValue display:NO];
            assert(!first.isVisible && first.frameAutosaveName.length);
            [first close];
        }
        @autoreleasepool {
            NSWindow *next = testWindow();
            assert(NSEqualRects(next.frame, frame.rectValue));
            assert(!next.isVisible && !(next.styleMask & NSWindowStyleMaskFullScreen));
            [next close];
        }
    }
    NSAppearance *original = NSApp.appearance;
    NSApp.appearance = [NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
    assert(trellis_mac_system_dark() == 1);
    NSApp.appearance = [NSAppearance appearanceNamed:NSAppearanceNameAqua];
    assert(trellis_mac_system_dark() == 0);
    NSApp.appearance = original;
    puts("PASS windowed Fill, normal frame restoration and system theme");
}

static void stageDrop(NSPasteboard *board, NSArray *urls) {
    NSMutableArray *items = [NSMutableArray array];
    for (NSURL *url in urls) {
        NSPasteboardItem *item = [NSPasteboardItem new];
        assert([item setString:url.absoluteString forType:NSPasteboardTypeFileURL]);
        [items addObject:item];
    }
    [board clearContents];
    assert([board writeObjects:items]);
}

static void testPDFDrop(NSPasteboard *board, id<NSDraggingDestination> destination,
                        id<NSDraggingInfo> info, NSString *root) {
    NSMutableArray *pdfs = [NSMutableArray array];
    for (NSString *name in @[@"first", @"second"]) {
        NSString *content = [name stringByAppendingString:@" source with enough text for PDFKit"];
        NSTextField *page = [NSTextField labelWithString:content];
        [page sizeToFit];
        NSData *bytes = [page dataWithPDFInsideRect:page.bounds];
        PDFDocument *document = [[PDFDocument alloc] initWithData:bytes];
        assert([document.string containsString:content]); // no OCR or model required
        NSURL *url = [NSURL fileURLWithPath:[root stringByAppendingPathComponent:[name stringByAppendingString:@".pdf"]]];
        assert([bytes writeToURL:url atomically:YES]);
        [pdfs addObject:url];
    }
    stageDrop(board, pdfs);
    uint8_t input[4096];
    assert(!trellis_mac_drop(1,input,sizeof(input)) && [destination performDragOperation:info]);
    for (NSURL *url in pdfs) {
        uint64_t n = trellis_mac_drop(1,input,sizeof(input));
        NSString *output = [url.path stringByAppendingString:@".txt"];
        NSData *target = [output dataUsingEncoding:NSUTF8StringEncoding];
        assert(trellis_mac_pdf_extract(input,n,target.bytes,target.length,64) == 1);
        NSString *text = [NSString stringWithContentsOfFile:output encoding:NSUTF8StringEncoding error:nil];
        assert([text containsString:url.lastPathComponent.stringByDeletingPathExtension]);
    }
    assert(trellis_mac_drop(1,input,sizeof(input)) == 0);
    puts("PASS two dropped PDFs and PDFKit extraction");
}

static void testDrop(NSString *root) {
    NSWindow *window = [[NSWindow alloc] initWithContentRect:NSMakeRect(-40000, -40000, 640, 480)
        styleMask:NSWindowStyleMaskBorderless backing:NSBackingStoreBuffered defer:NO];
    window.releasedWhenClosed = NO;
    HostDelegate *host = [HostDelegate new];
    window.delegate = host;
    NSView *hit = [window.contentView hitTest:NSMakePoint(40,40)];
    trellis_install_drop_target(window);
    trellis_install_drop_target(window);
    assert(![window.delegate windowShouldClose:window] && host.asked);
    assert([window.contentView hitTest:NSMakePoint(40,40)] == hit);
    id<NSDraggingDestination> destination = (id<NSDraggingDestination>)window.delegate;
    LocalDrop *drop = [LocalDrop new];
    drop.draggingSourceOperationMask = NSDragOperationCopy;
    NSPasteboard *board = [NSPasteboard pasteboardWithUniqueName];
    drop.draggingPasteboard = board;
    id<NSDraggingInfo> info = (id<NSDraggingInfo>)drop;
    NSMutableArray *urls = [NSMutableArray array];
    for (int i = 0; i < 9; i++) {
        NSString *path = [root stringByAppendingPathComponent:[NSString stringWithFormat:@"A %d.txt",i]];
        assert([@"sample" writeToFile:path atomically:YES encoding:NSUTF8StringEncoding error:nil]);
        [urls addObject:[NSURL fileURLWithPath:path]];
    }
    uint8_t bytes[4096];
    stageDrop(board, urls);
    assert([destination draggingEntered:info] == NSDragOperationNone);
    assert(!trellis_mac_drop(1,bytes,sizeof(bytes)));
    assert(![destination performDragOperation:info]);
    [urls removeLastObject];
    stageDrop(board, urls);
    drop.draggingSourceOperationMask = NSDragOperationMove;
    assert(![destination performDragOperation:info]);
    drop.draggingSourceOperationMask = NSDragOperationCopy;
    assert([destination draggingEntered:info] == NSDragOperationCopy);
    assert([destination performDragOperation:info]);
    assert(![destination performDragOperation:info]);
    for (NSURL *url in urls) {
        uint64_t n = trellis_mac_drop(1,bytes,sizeof(bytes));
        NSString *path = [[NSString alloc] initWithBytes:bytes length:n encoding:NSUTF8StringEncoding];
        assert([path isEqual:url.path]);
    }
    assert(!trellis_mac_drop(1,bytes,sizeof(bytes)));
    assert([destination performDragOperation:info]);
    assert(!trellis_mac_drop(2,bytes,sizeof(bytes))); // discard after navigation
    assert(![destination performDragOperation:info]); // SVG accepts one file
    stageDrop(board, @[urls[0]]);
    assert([destination performDragOperation:info]);
    assert(trellis_mac_drop(2,bytes,sizeof(bytes)) > 0);
    [board clearContents];
    assert([board writeObjects:@[@"non-file text"]]);
    assert([destination draggingEntered:info] == NSDragOperationNone && ![destination performDragOperation:info]);
    testPDFDrop(board, destination, info, root);
    [board releaseGlobally];
    assert(!window.visible && !window.isKeyWindow);
    window.delegate = nil;
    gTrellisDropTarget = nil;
    [window close];
    puts("PASS file drop delegate, route changes, batch bounds and focus");
}

static void testEditor(NSString *root) {
    uint8_t out[512];
    NSString *path = [root stringByAppendingPathComponent:@"résumé test.md"];
    assert([@"sample" writeToFile:path atomically:YES encoding:NSUTF8StringEncoding error:nil]);
    NSURL *url = [NSURL fileURLWithPath:path];
    uint64_t n = trellis_commit_selection(NSModalResponseOK, url, out, sizeof(out));
    NSString *selected = [[NSString alloc] initWithBytes:out length:n encoding:NSUTF8StringEncoding];
    assert([selected isEqual:url.path] && [[NSString stringWithContentsOfFile:selected encoding:NSUTF8StringEncoding error:nil] isEqual:@"sample"]);
    assert(!trellis_commit_selection(NSModalResponseCancel, url, out, sizeof(out)));
    assert(!trellis_commit_selection(NSModalResponseOK, url, out, n - 1));
    assert(!trellis_commit_selection(NSModalResponseOK, [NSURL URLWithString:@"https://invalid.invalid"], out, sizeof(out)));
    // Build the real native panels off screen. Do not enter a modal loop or
    // use test-only responses in the application.
    assert(!trellis_local_panel(UINT32_MAX));
    for (uint32_t mode = 0; mode <= 9; ++mode) {
        NSSavePanel *panel = trellis_local_panel(mode);
        assert(panel && !panel.visible);
        if (mode >= 3 && mode <= 6) {
            assert(![panel isKindOfClass:NSOpenPanel.class] && panel.canCreateDirectories);
            assert(panel.nameFieldStringValue.length > 0);
            if (mode != 6) {
                UTType *type = mode == 3 ? UTTypePNG : mode == 4 ? UTTypeSVG : UTTypeJSON;
                assert([panel.allowedContentTypes isEqual:@[type]]);
                assert([panel.nameFieldStringValue.pathExtension isEqual:type.preferredFilenameExtension]);
            }
        } else {
            assert([panel isKindOfClass:NSOpenPanel.class]);
            NSOpenPanel *open = (NSOpenPanel *)panel;
            assert(!open.allowsMultipleSelection);
            assert(open.canChooseFiles == (mode != 1));
            assert(open.canChooseDirectories == (mode == 1 || mode == 2));
            if (mode == 7) assert([open.allowedContentTypes isEqual:@[UTTypeJSON]]);
            if (mode == 8) assert([open.allowedContentTypes isEqual:@[UTTypeImage]]);
            if (mode == 9) assert([open.allowedContentTypes containsObject:UTTypeWAV] &&
                                  [open.allowedContentTypes containsObject:UTTypeWebP]);
        }
    }
    const uint8_t *title = (const uint8_t *)"test.md";
    NSData *source = [@"été café 🌳\n" dataUsingEncoding:NSUTF8StringEncoding];
    NSModalResponse (^edit)(NSAlert *) = ^NSModalResponse(NSAlert *dialog) {
        NSScrollView *scroll = (NSScrollView *)dialog.accessoryView;
        NSTextView *view = scroll.documentView;
        assert([view isKindOfClass:NSTextView.class] && !view.richText && !view.automaticQuoteSubstitutionEnabled);
        assert(dialog.window.initialFirstResponder == view && !dialog.window.visible);
        [dialog.window setFrameOrigin:NSMakePoint(-40000, -40000)];
        NSRange selection = [view.string rangeOfString:@"café"];
        assert(selection.location != NSNotFound);
        [view setSelectedRange:selection];
        [view insertText:@"\"Trellis\" -- thé" replacementRange:view.selectedRange];
        return NSAlertFirstButtonReturn;
    };
    int64_t result = trellis_edit_with(title,7,source.bytes,source.length,out,sizeof(out),1,edit);
    assert(result > 0 && result < (int64_t)sizeof(out));
    NSString *text = [[NSString alloc] initWithBytes:out length:(NSUInteger)result encoding:NSUTF8StringEncoding];
    assert([text isEqual:@"été \"Trellis\" -- thé 🌳\n"]);
    assert(trellis_edit_with(title,7,source.bytes,source.length,out,source.length,0,edit) == -2);
    assert(trellis_edit_with(title,7,source.bytes,source.length,out,sizeof(out),0,
        ^NSModalResponse(NSAlert *dialog) { return NSAlertSecondButtonReturn; }) == -1);
    assert(trellis_mac_studio_edit(title,7,NULL,1,out,sizeof(out),1) == -2);
    puts("PASS local file selection and native UTF-8 editor, cancellation and overflow");
}

static NSData *captureRequest(NSString *root, NSString *path, NSArray *steps) {
    return [NSJSONSerialization dataWithJSONObject:@{
        @"root":root, @"path":path, @"steps":steps, @"wait":@0.12
    } options:0 error:nil];
}

static NSDictionary *runCapture(NSData *request) {
    assert(trellis_capture_start(request.bytes, request.length) == 1);
    for (NSScreen *screen in NSScreen.screens)
        assert(!NSIntersectsRect(screen.frame, current.window.frame));
    assert(!current.window.isKeyWindow);
    NSDate *deadline = [NSDate dateWithTimeIntervalSinceNow:10];
    while (!trellis_capture_size() && deadline.timeIntervalSinceNow > 0) {
        @autoreleasepool {
            [NSRunLoop.currentRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:0.01]];
        }
    }
    int64_t n = trellis_capture_size();
    assert(n > 0 && n <= 7000000);
    NSMutableData *out = [NSMutableData dataWithLength:(NSUInteger)n];
    assert(trellis_capture_copy(out.mutableBytes, out.length - 1) == 0);
    assert(trellis_capture_copy(out.mutableBytes, out.length) == out.length);
    assert(trellis_capture_size() == -1);
    NSDictionary *response = [NSJSONSerialization JSONObjectWithData:out options:0 error:nil];
    assert([response isKindOfClass:NSDictionary.class]);
    if (response[@"error"]) NSLog(@"WebKit error: %@",response[@"error"]);
    return response;
}

static NSColor *centerPixel(NSString *image) {
    NSData *png = [[NSData alloc] initWithBase64EncodedString:image options:0];
    NSBitmapImageRep *rep = [NSBitmapImageRep imageRepWithData:png];
    assert(rep.pixelsWide == 960 && rep.pixelsHigh == 640);
    return [[rep colorAtX:480 y:320] colorUsingColorSpace:NSColorSpace.sRGBColorSpace];
}

static void testCapture(NSString *root) {
    NSString *html = @"<!DOCTYPE html><meta charset=utf-8>"
        "<body style='background:#b80002'><input id='entry'><button id='go'>Go</button>"
        "<span id='answer'></span><script src='fixture.js'></script>";
    NSString *js = @"const original='fixture';const log=console.log;"
        "const field=document.querySelector('#entry');const output=document.querySelector('#answer');"
        "field.addEventListener('keydown', e=>output.textContent+=e.key);"
        "document.querySelector('#go').onclick=()=>{requestAnimationFrame(()=>document.body.style.background='#14cc46');"
        "output.textContent+=' '+field.value; console.error('fixture diagnostic')};";
    assert([html writeToFile:[root stringByAppendingPathComponent:@"page test.html"]
                  atomically:YES encoding:NSUTF8StringEncoding error:nil]);
    assert([js writeToFile:[root stringByAppendingPathComponent:@"fixture.js"]
                  atomically:YES encoding:NSUTF8StringEncoding error:nil]);
    NSData *request = captureRequest(root,@"page test.html",@[
        @{@"snapshot":@"before"}, @{@"click":@"#entry"}, @{@"type":@"français"},
        @{@"press":@"Enter"}, @{@"hold":@"b", @"seconds":@0.01},
        @{@"click":@"#go"}, @{@"wait":@0.15}, @{@"snapshot":@"after"}
    ]);
    NSDictionary *response = runCapture(request);
    NSLog(@"WebKit report: %@", response[@"report"]);
    assert([response[@"images"] count] == 2);
    NSColor *before = centerPixel(response[@"images"][0]);
    NSColor *after = centerPixel(response[@"images"][1]);
    assert(before.redComponent > 0.6 && before.greenComponent < 0.2);
    assert(after.greenComponent > 0.65 && after.redComponent < 0.25);
    assert([response[@"report"] containsString:@"Enterb français"]);
    assert([response[@"report"] containsString:@"fixture diagnostic"]);
    assert(runCapture(captureRequest(root,@"absent.html",@[]))[@"error"] != nil);
    assert(trellis_capture_start(request.bytes, request.length) == 1);
    trellis_capture_cancel();
    assert(trellis_capture_size() == -1);
    puts("PASS WebKit preview, input, snapshots, diagnostics, missing file and cancellation");
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc != 2) return 1;
        [NSApplication sharedApplication];
        [NSApp setActivationPolicy:NSApplicationActivationPolicyProhibited];
        testTitlebarButtons();
        testWindowPreferences();
        testDrop(@(argv[1]));
        testEditor(@(argv[1]));
        testCapture(@(argv[1]));
        assert(!NSApp.keyWindow);
        return 0;
    }
}
