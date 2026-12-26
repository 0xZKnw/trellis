// Diagnostic builds only. Metal on M5 provides stage boundary timestamps.
// Splitting encoders changes scheduling. Always measure product latency separately.
#import <objc/runtime.h>
#import <time.h>
#include <stdatomic.h>

enum { TB_PAGE_SIZE = 2048, TB_MAX_PAGES = 16 };
static const char tb_key, tb_name;
static _Atomic uint64_t tb_seq;
static uint64_t tb_ns(void) { return clock_gettime_nsec_np(CLOCK_UPTIME_RAW); }

@interface TBTiming : NSObject {
@public
    uint64_t number, start, submit, dispatches;
    NSString *first, *last;
    MTLCounterSampleBufferDescriptor *descriptor;
    NSMutableArray<id<MTLCounterSampleBuffer>> *pages;
    NSMutableArray<NSString *> *names;
    BOOL overflow;
}
@end
@implementation TBTiming
@end

static TBTiming *tb_attach(id<MTLCommandBuffer> cmd) {
    TBTiming *t = objc_getAssociatedObject(cmd, &tb_key);
    if (t) return t;
    t = [TBTiming new];
    t->start = tb_ns();
    t->number = 1 + atomic_fetch_add(&tb_seq, 1);
    if (getenv("TB_PROFILE_STAGES")) {
        id<MTLDevice> device = cmd.device;
        MTLCounterSampleBufferDescriptor *desc = [MTLCounterSampleBufferDescriptor new];
        desc.storageMode = MTLStorageModeShared;
        desc.sampleCount = TB_PAGE_SIZE * 2;
        for (id<MTLCounterSet> set in device.counterSets) {
            if ([set.name isEqual:MTLCommonCounterSetTimestamp]) desc.counterSet = set;
        }
        if (!desc.counterSet || ![device supportsCounterSampling:MTLCounterSamplingPointAtStageBoundary]) {
            fprintf(stderr, "TBERR no stage counter\n");
        } else {
            t->descriptor = desc;
            t->pages = [NSMutableArray array];
            t->names = [NSMutableArray array];
        }
    }
    objc_setAssociatedObject(cmd, &tb_key, t, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
    return t;
}

static void tb_commit(id<MTLCommandBuffer> cmd) {
    TBTiming *t = tb_attach(cmd);
    t->submit = tb_ns();
    [cmd addCompletedHandler:^(id<MTLCommandBuffer> done) {
        @autoreleasepool {
            const uint64_t elapsed = tb_ns() - t->submit;
            const double gpu = done.GPUEndTime - done.GPUStartTime;
            const NSUInteger count = t->names.count;
            NSMutableData *d = count ? [NSMutableData data] : nil;
            for (NSUInteger page = 0; page < t->pages.count; ++page) {
                NSUInteger n = MIN(count - page * TB_PAGE_SIZE, TB_PAGE_SIZE);
                NSData *slice = [t->pages[page] resolveCounterRange:NSMakeRange(0, 2 * n)];
                if (slice.length != 2 * n * sizeof(MTLCounterResultTimestamp)) {
                    t->overflow = YES;
                    break;
                }
                [d appendData:slice];
            }
            flockfile(stderr);
            fprintf(stderr, "TBC %llu %llu %llu %.0f %llu %s %s\n",
                    t->number, t->submit - t->start, elapsed, gpu * 1e9, t->dispatches,
                    (t->first ?: @"-").UTF8String, (t->last ?: @"-").UTF8String);
            if (t->overflow || d.length < count * 2 * sizeof(MTLCounterResultTimestamp)) {
                fprintf(stderr, "TBERR incomplete counters\n");
            } else if (count) {
                const MTLCounterResultTimestamp *p = d.bytes;
                for (NSUInteger i = 0; i < count; ++i) {
                    const uint64_t a = p[2 * i].timestamp, b = p[2 * i + 1].timestamp;
                    if (a == MTLCounterErrorValue || b == MTLCounterErrorValue || b < a) {
                        fprintf(stderr, "TBERR invalid timestamp\n");
                    } else {
                        fprintf(stderr, "TBP %llu %s %llu\n", t->number, t->names[i].UTF8String, b - a);
                    }
                }
            }
            funlockfile(stderr);
        }
    }];
}

// Preserve bindings when splitting a compute encoder into timestamped passes.
@interface TBEncoder : NSObject {
@public
    id<MTLCommandBuffer> command;
    id<MTLComputeCommandEncoder> live;
    TBTiming *timer;
    id<MTLBuffer> slots[31];
    NSData *bytes[31];
    NSUInteger offsets[31];
    NSUInteger shared[32];
    id<MTLTexture> textures[32];
    id<MTLSamplerState> samplers[16];
    NSString *name;
    BOOL ran;
    NSMapTable<id<MTLResource>,NSNumber*> *uses;
    NSMutableSet<id<MTLHeap>> *heaps;
}
- (void)bind:(id<MTLResource>)resource usage:(MTLResourceUsage)usage;
- (void)bindHeap:(id<MTLHeap>)heap;
- (void)start;
- (void)select:(id<MTLComputePipelineState>)p;
- (void)record;
@end

@implementation TBEncoder
- (void)dealloc {
    if (live) {
        fprintf(stderr, "TBERR abandoned live encoder cmd %llu after %llu stages, name %s\n", timer->number, timer->dispatches, name.UTF8String);
        [live endEncoding];
        live = nil;
    }
}
- (void)bind:(id<MTLResource>)resource usage:(MTLResourceUsage)usage {
    if (!timer->descriptor) return;
    if (!uses) uses = [NSMapTable strongToStrongObjectsMapTable];
    [uses setObject:@([uses objectForKey:resource].unsignedIntegerValue | usage) forKey:resource];
}
- (void)bindHeap:(id<MTLHeap>)heap {
    if (!timer->descriptor) return;
    if (!heaps) heaps = [NSMutableSet set];
    [heaps addObject:heap];
}
- (void)start {
    const NSUInteger page = timer->names.count / TB_PAGE_SIZE;
    if (timer->descriptor && !timer->overflow && page < TB_MAX_PAGES && page == timer->pages.count) {
        NSError *error = nil;
        id<MTLCounterSampleBuffer> buffer =
            [command.device newCounterSampleBufferWithDescriptor:timer->descriptor error:&error];
        if (buffer) [timer->pages addObject:buffer];
        else fprintf(stderr, "TBERR missing counter buffer %s\n", error.description.UTF8String);
    }
    if (!timer->overflow && page < timer->pages.count) {
        NSUInteger i = 2 * (timer->names.count % TB_PAGE_SIZE);
        MTLComputePassDescriptor *d = [MTLComputePassDescriptor computePassDescriptor];
        d.sampleBufferAttachments[0].sampleBuffer = timer->pages[page];
        d.sampleBufferAttachments[0].startOfEncoderSampleIndex = i;
        d.sampleBufferAttachments[0].endOfEncoderSampleIndex = i + 1;
        live = [command computeCommandEncoderWithDescriptor:d];
        [timer->names addObject:@"-"];
    } else {
        if (timer->descriptor) timer->overflow = YES;
        live = [command computeCommandEncoder];
    }
    if (!live) fprintf(stderr, "TBERR null encoder pass %llu\n", timer->dispatches);
    ran = NO;
}
- (void)select:(id<MTLComputePipelineState>)p {
    if (timer->descriptor && ran && !timer->overflow) {
        [live endEncoding];
        live = nil;
        [self start];
        for (id<MTLHeap> h in heaps) [live useHeap:h];
        for (id<MTLResource> r in uses) [live useResource:r usage:(MTLResourceUsage)[uses objectForKey:r].unsignedIntegerValue];
        for (NSUInteger i = 0; i < 31; ++i) {
            if (bytes[i]) [live setBytes:bytes[i].bytes length:bytes[i].length atIndex:i];
            else if (slots[i]) [live setBuffer:slots[i] offset:offsets[i] atIndex:i];
        }
        for (NSUInteger i = 0; i < 16; ++i) {
            if (samplers[i]) [live setSamplerState:samplers[i] atIndex:i];
        }
        for (NSUInteger i = 0; i < 32; ++i) {
            if (textures[i]) [live setTexture:textures[i] atIndex:i];
            if (shared[i]) [live setThreadgroupMemoryLength:shared[i] atIndex:i];
        }
    }
    name = objc_getAssociatedObject(p, &tb_name) ?: p.label ?: @"unknown";
    if (timer->descriptor && !timer->overflow) timer->names[timer->names.count - 1] = name;
    [live setComputePipelineState:p];
}
- (void)record {
    ran = YES;
    if (!timer->dispatches) timer->first = name;
    timer->last = name;
    timer->dispatches++;
}
@end

static TBEncoder *tb_enc(uint64_t u) { return (__bridge TBEncoder *)(void *)(uintptr_t)u; }
static id<MTLComputeCommandEncoder> tb_live(uint64_t u) { return u ? tb_enc(u)->live : nil; }
