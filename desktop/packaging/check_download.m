// Exercise the real async HTTP delegate and files. Only the transport below
// NSURLSession is replaced. No DNS, sockets, credentials or application.
#import <Foundation/Foundation.h>
#include <assert.h>

@interface Fixture : NSURLProtocol
@end
@implementation Fixture
+ (BOOL)canInitWithRequest:(NSURLRequest *)request { (void)request; return YES; }
+ (NSURLRequest *)canonicalRequestForRequest:(NSURLRequest *)request { return request; }
- (void)stopLoading {}
- (void)startLoading {
    NSURL *url = self.request.URL;
    assert([url.host isEqual:@"fixture.invalid"]);
    NSString *name = url.lastPathComponent;
    NSString *range = [self.request valueForHTTPHeaderField:@"Range"];
    BOOL resume = range.length > 0;
    if (resume) assert([range isEqual:@"bytes=3-"]);
    NSInteger code = resume ? 206 : 200;
    NSString *body = resume ? @"def" : @"abcdef";
    NSString *span = @"bytes 3-5/6";
    if ([name isEqual:@"hold"]) return;
    if ([name isEqual:@"ignored"]) { assert(resume); code = 200; body = @"abcdef"; }
    if ([name isEqual:@"denied"]) { code = 403; body = @"no"; }
    if ([name isEqual:@"retry"] && resume) { code = 416; body = @"bad"; }
    if ([name isEqual:@"always416"]) { code = 416; body = @"bad"; }
    if ([name isEqual:@"wrong"]) span = @"bytes 0-2/6";
    if ([name isEqual:@"unsolicited"]) { code = 206; span = @"bytes 0-5/6"; }
    if ([name isEqual:@"missing"]) span = nil;
    if ([name isEqual:@"short"]) body = @"de";
    if ([name isEqual:@"incomplete"]) span = @"bytes 3-5/7";
    if ([name isEqual:@"overflow"]) span = @"bytes 3-18446744073709551615/6";
    if ([name isEqual:@"oversized"]) { code = 200; body = @"1234567"; }
    NSMutableDictionary *headers = [NSMutableDictionary dictionary];
    if (code == 206 && span) headers[@"Content-Range"] = span;
    headers[@"Content-Length"] = @(body.length).stringValue;
    if ([name isEqual:@"truncated"]) { body = @"de"; }
    if ([name isEqual:@"unbounded"]) { [headers removeObjectForKey:@"Content-Length"]; body = @"1234567"; }
    NSHTTPURLResponse *response = [[NSHTTPURLResponse alloc] initWithURL:url statusCode:code HTTPVersion:@"HTTP/1.1" headerFields:headers];
    [self.client URLProtocol:self didReceiveResponse:response cacheStoragePolicy:NSURLCacheStorageNotAllowed];
    [self.client URLProtocol:self didLoadData:[body dataUsingEncoding:NSUTF8StringEncoding]];
    [self.client URLProtocolDidFinishLoading:self];
}
@end

@interface FixtureConfig : NSURLSessionConfiguration
+ (instancetype)ephemeralSessionConfiguration;
@end
@implementation FixtureConfig
+ (instancetype)ephemeralSessionConfiguration {
    NSURLSessionConfiguration *c = NSURLSessionConfiguration.ephemeralSessionConfiguration;
    c.protocolClasses = @[Fixture.class];
    return (id)c;
}
@end

#define NSURLSessionConfiguration FixtureConfig
#include "../app/macos/preview_mac.m"
#undef NSURLSessionConfiguration
void *blood_mac_nswindow(uint64_t host) { (void)host; abort(); }

static NSString *output, *part;
static void writeText(NSString *file, NSString *text) {
    assert([text writeToFile:file atomically:YES encoding:NSUTF8StringEncoding error:nil]);
}
static NSString *readText(NSString *file) {
    return [NSString stringWithContentsOfFile:file encoding:NSUTF8StringEncoding error:nil];
}
static uint32_t start(NSString *name, uint64_t offset) {
    NSString *url = [@"https://fixture.invalid/" stringByAppendingString:name];
    if ([name isEqual:@"metadata"]) {
        return trellis_mac_https_start((const uint8_t *)url.UTF8String, strlen(url.UTF8String), NULL, 0,
            (const uint8_t *)output.UTF8String, strlen(output.UTF8String), 6);
    }
    return trellis_mac_https_start_range((const uint8_t *)url.UTF8String, strlen(url.UTF8String), NULL, 0,
        (const uint8_t *)output.UTF8String, strlen(output.UTF8String), 6, offset);
}
static int finish(uint32_t h) {
    assert(h);
    for (unsigned i = 0; i < 3000; ++i) {
        int status = trellis_mac_https_poll(h);
        if (status) {
            trellis_mac_https_release(h);
            assert(trellis_mac_https_poll(h) == -6);
            return status;
        }
        usleep(1000);
    }
    abort();
}
static uint32_t pending(void) {
    uint32_t h = start(@"hold", 0);
    assert(h);
    // URL loading may coalesce short packets. Deliver the first fragment
    // synchronously to the same delegate while the session is still pending.
    TrellisHttpsJob *job = trellis_https_jobs()[@(h)];
    NSHTTPURLResponse *response = [[NSHTTPURLResponse alloc] initWithURL:job.task.originalRequest.URL
        statusCode:200 HTTPVersion:@"HTTP/1.1" headerFields:@{@"Content-Length": @"6"}];
    [job URLSession:job.session dataTask:job.task didReceiveResponse:response completionHandler:^(NSURLSessionResponseDisposition d) {
        assert(d == NSURLSessionResponseAllow);
    }];
    [job URLSession:job.session dataTask:job.task didReceiveData:[@"abc" dataUsingEncoding:NSUTF8StringEncoding]];
    assert(trellis_mac_https_received(h) == 3 && !trellis_mac_https_poll(h));
    return h;
}

int main(void) {
    @autoreleasepool {
        NSString *root = [NSTemporaryDirectory() stringByAppendingPathComponent:NSUUID.UUID.UUIDString];
        assert(!mkdir(root.fileSystemRepresentation, 0700));
        output = [root stringByAppendingPathComponent:@"model"];
        part = [output stringByAppendingString:@".part"];
        writeText(output, @"old");
        uint32_t h = pending();
        [trellis_https_jobs()[@(h)].task cancel];
        assert(finish(h) == -4);
        assert([readText(part) isEqual:@"abc"] && [readText(output) isEqual:@"old"]);
        assert(finish(start(@"resume", 3)) == 206);
        assert([readText(output) isEqual:@"abcdef"] && !readText(part));
        writeText(part, @"abc");
        assert(finish(start(@"ignored", 3)) == 200);
        assert([readText(output) isEqual:@"abcdef"] && !readText(part));

        writeText(output, @"old");
        writeText(part, @"abc");
        assert(finish(start(@"denied", 3)) == 403);
        assert([readText(output) isEqual:@"old"] && [readText(part) isEqual:@"abc"]);
        for (NSString *name in @[@"wrong", @"missing", @"short", @"incomplete", @"overflow"]) {
            assert(finish(start(name, 3)) < 0);
            assert([readText(output) isEqual:@"old"] && [readText(part) isEqual:@"abc"]);
        }
        assert(finish(start(@"always416", 3)) == 416);
        assert([readText(output) isEqual:@"old"] && [readText(part) isEqual:@"abc"]);
        assert(finish(start(@"retry", 3)) == 200);
        assert([readText(output) isEqual:@"abcdef"] && !readText(part));
        writeText(output, @"old");
        assert(finish(start(@"oversized", 0)) == -2 && [readText(output) isEqual:@"old"]);
        assert(finish(start(@"unbounded", 0)) == -2 && [readText(output) isEqual:@"old"]);
        assert(finish(start(@"unsolicited", 0)) < 0 && !readText(part));
        writeText(part, @"abc");
        assert(finish(start(@"truncated", 3)) < 0 && [readText(output) isEqual:@"old"]);
        assert([readText(part) isEqual:@"abcde"]);

        h = pending();
        assert(!start(@"resume", 0) && [readText(part) isEqual:@"abc"]);
        trellis_mac_https_pause(h);
        trellis_mac_https_pause(h);
        assert([readText(part) isEqual:@"abc"] && trellis_mac_https_poll(h) == -6);
        assert(finish(start(@"resume", 3)) == 206);
        h = pending();
        trellis_mac_https_cancel(h);
        trellis_mac_https_cancel(h);
        assert(!readText(part) && [readText(output) isEqual:@"abcdef"] && trellis_mac_https_poll(h) == -6);

        h = pending();
        writeText(part, @"replacement");
        trellis_mac_https_cancel(h);
        assert([readText(part) isEqual:@"replacement"]);
        assert(!unlink(part.fileSystemRepresentation));
        assert(!link(output.fileSystemRepresentation, part.fileSystemRepresentation));
        assert(!start(@"resume", 0) && [readText(output) isEqual:@"abcdef"]);
        assert(!unlink(part.fileSystemRepresentation));
        assert(!symlink(output.fileSystemRepresentation, part.fileSystemRepresentation));
        assert(!start(@"resume", 0) && [readText(output) isEqual:@"abcdef"]);
        assert(!unlink(part.fileSystemRepresentation));
        assert(!unlink(output.fileSystemRepresentation));
        assert(!mkdir(output.fileSystemRepresentation, 0700));
        assert(finish(start(@"resume", 0)) == -3 && [readText(part) isEqual:@"abcdef"]);
        assert(!rmdir(output.fileSystemRepresentation));
        assert(finish(start(@"metadata", 0)) == 200 && [readText(output) isEqual:@"abcdef"]);
        uint8_t digest[64];
        assert(trellis_mac_sha256_file((const uint8_t *)output.UTF8String, strlen(output.UTF8String), digest, 64) == 64);
        assert(!memcmp(digest, "bef57ec7f53a6d40beb640a780a639c83bc29ac8a9816f1fc6c5c6dcd93c4721", 64));
        assert(!trellis_https_jobs().count);
        assert([NSFileManager.defaultManager removeItemAtPath:root error:nil]);
        puts("OK: NSURLSession local transfer fixtures");
    }
}
