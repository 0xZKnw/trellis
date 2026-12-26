// No Metal device required. Exercise the same opaque handles as Blood.
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#include <assert.h>
#include "../../engine/patches/metal/shim/metal_shim.h"

@interface FakeDevice : NSObject
@property MTLGPUFamily lastFamily;
@end
@implementation FakeDevice
- (BOOL)supportsFamily:(MTLGPUFamily)family {
    self.lastFamily = family;
    return family == (MTLGPUFamily)1011;
}
@end

static void check_apple_families(void) {
    FakeDevice *dev = [FakeDevice new];
    uint64_t handle = (uint64_t)(uintptr_t)(__bridge void *)dev;
    for (uint32_t code = 0; code <= 10; ++code) {
        assert(bm_device_supports_family(handle, code) == (code == 10));
        assert(dev.lastFamily == (MTLGPUFamily)(1001 + code));
    }
    assert(bm_device_supports_family(handle, UINT32_MAX) == -1);
    assert(bm_device_supports_family(0, 10) == -1);
}

@interface CountingEncoder : NSObject
@property int ends;
@property int bindings;
@end
@implementation CountingEncoder
- (void)endEncoding { self.ends++; }
- (void)setBytes:(const void *)src length:(NSUInteger)size atIndex:(NSUInteger)index {
    self.bindings++;
    (void)src; (void)size; (void)index;
}
@end

@interface FakeCommand : NSObject
@property (strong) CountingEncoder *compute;
@property (strong) CountingEncoder *blit;
@end
@implementation FakeCommand
- (id)computeCommandEncoder { return self.compute; }
- (id)blitCommandEncoder { return self.blit; }
@end

static void check_scope(BOOL compute, BOOL explicitEnd) {
    FakeCommand *cmd = [FakeCommand new];
    cmd.compute = [CountingEncoder new];
    cmd.blit = [CountingEncoder new];
    CountingEncoder *expected = compute ? cmd.compute : cmd.blit;
    CountingEncoder *other = compute ? cmd.blit : cmd.compute;
    uint64_t cb = (uint64_t)(uintptr_t)(__bridge void *)cmd;
    uint64_t handle = 0;
    int32_t (*create)(uint64_t, uint64_t *) =
        compute ? bm_cb_new_compute_encoder : bm_cb_new_blit_encoder;
    int32_t (*finish)(uint64_t) = compute ? bm_encoder_end : bm_blit_end;
    assert(create(cb, &handle) == BM_OK && handle);
    assert(expected.ends == 0);
    uint8_t byte = 0;
    if (compute) {
        assert(bm_encoder_set_bytes(handle, 0, NULL, 0) != BM_OK);
        assert(bm_encoder_set_bytes(handle, 0, &byte, 0) == BM_ERR_RANGE);
        assert(bm_encoder_set_bytes(handle, 0, &byte, 4097) == BM_ERR_RANGE);
        assert(bm_encoder_set_bytes(handle, 31, &byte, 1) == BM_ERR_RANGE);
        assert(expected.bindings == 0);
        assert(bm_encoder_set_bytes(handle, 30, &byte, 1) == BM_OK);
        assert(expected.bindings == 1);
    }
    if (explicitEnd) {
        assert(finish(handle) == BM_OK);
        assert(expected.ends == 1);
        assert(finish(handle) == BM_ERR_INVALID);
        if (compute) {
            uint64_t dummy[] = {cb, 0};
            assert(bm_encoder_set_buffers(handle, 0, dummy, 2) == BM_ERR_INVALID);
            assert(bm_encoder_set_bytes(handle, 0, &byte, 1) == BM_ERR_INVALID);
            assert(expected.bindings == 1);
        } else {
            assert(bm_blit_fill_buffer(handle, cb, 0, 0, 0) == BM_ERR_INVALID);
        }
    }
    bm_release(handle);
    assert(expected.ends == 1);
    assert(other.ends == 0);
    assert(finish(0) == BM_ERR_INVALID);
}

int main(void) {
    @autoreleasepool {
        check_apple_families();
        check_scope(YES, NO);
        check_scope(YES, YES);
        check_scope(NO, NO);
        check_scope(NO, YES);
    }
    return 0;
}
