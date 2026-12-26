// CPU regression tests. No application, window, page or capture is created.
#import "../app/macos/agent_capture.m"
#include <assert.h>

int main(void) {
    @autoreleasepool {
        assert(validSteps(@[], @1.5));
        assert(!validSteps(@[], @-1));
        assert(!validSteps(@[], @31));
        NSArray *steps = @[@{@"wait":@1}, @{@"press":@"Enter"}, @{@"hold":@[@"a",@"b"],@"seconds":@2},
                           @{@"click":@[@959,@639]}, @{@"click":@"#play"}, @{@"type":@"ok"}, @{@"snapshot":@"end"}];
        assert(validSteps(steps, @0.1));
        assert(!validSteps((@[@{@"click":@[@960,@640]}]), @0));
        assert(!validSteps((@[@{@"type":@"ok",@"press":@"a"}]), @0));
        assert(!validSteps((@[@{@"hold":@"a"}]), @0));
        assert(!validSteps((@[@{@"wait":@30}, @{@"wait":@30}]), @1));
        NSMutableArray *pictures = [NSMutableArray array];
        for (int count = 0; count <= 5; count++) {
            assert(validSteps(pictures, @0) == (count <= 4));
            [pictures addObject:@{@"snapshot":@"test"}];
        }
        NSFileManager *fm = NSFileManager.defaultManager;
        NSString *base = [NSTemporaryDirectory() stringByAppendingPathComponent:NSUUID.UUID.UUIDString];
        NSString *root = [base stringByAppendingPathComponent:@"project"];
        assert([fm createDirectoryAtPath:root withIntermediateDirectories:YES attributes:nil error:nil]);
        NSData *bytes = [@"example" dataUsingEncoding:NSUTF8StringEncoding];
        assert([bytes writeToFile:[root stringByAppendingPathComponent:@"page.html"] atomically:YES]);
        assert([bytes writeToFile:[base stringByAppendingPathComponent:@"outside.html"] atomically:YES]);
        assert([fm createSymbolicLinkAtPath:[root stringByAppendingPathComponent:@"alias"] withDestinationPath:base error:nil]);
        assert([fm createSymbolicLinkAtPath:[root stringByAppendingPathComponent:@"file.html"]
                       withDestinationPath:[root stringByAppendingPathComponent:@"page.html"] error:nil]);
        int dir = open(root.fileSystemRepresentation, O_RDONLY | O_DIRECTORY);
        assert(dir >= 0);
        assert([projectAsset(dir, @"page.html") isEqualToData:bytes]);
        for (NSString *path in @[@"../outside.html", @"/outside.html", @"alias/outside.html", @"file.html", @".hidden", @""]) {
            assert(projectAsset(dir, path) == nil);
        }
        close(dir);
        assert([fm removeItemAtPath:base error:nil]);
    }
    return 0;
}
