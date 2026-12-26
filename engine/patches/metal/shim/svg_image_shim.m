// Minimal macOS ImageIO + CoreGraphics RGB8 decoder for Unlimited-SVG.
// Handles PNG, JPEG, WebP, HEIC, TIFF, GIF and BMP with EXIF orientation and
// composites transparency onto opaque white (matching unlimited_svg_vision.rs).
#import <CoreGraphics/CoreGraphics.h>
#import <Foundation/Foundation.h>
#import <ImageIO/ImageIO.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

typedef struct {
    uint32_t width;
    uint32_t height;
    uint64_t byte_len;
    uint8_t *rgb;
} BmDecodedImage;

static uint8_t bm_blend_white(uint8_t premul_c, uint8_t a) {
    // CGContext drawn over solid white with PremultipliedLast already holds
    // round(c_straight * a/255 + 255 * (1 - a/255)), so read RGB directly.
    (void)a;
    return premul_c;
}

static CGAffineTransform bm_exif_transform(int orientation, size_t w, size_t h, size_t *out_w, size_t *out_h) {
    *out_w = w;
    *out_h = h;
    CGAffineTransform t = CGAffineTransformIdentity;
    switch (orientation) {
        case 2: // Flip horizontal
            t = CGAffineTransformMake(-1, 0, 0, 1, (CGFloat)w, 0);
            break;
        case 3: // Rotate 180
            t = CGAffineTransformMake(-1, 0, 0, -1, (CGFloat)w, (CGFloat)h);
            break;
        case 4: // Flip vertical
            t = CGAffineTransformMake(1, 0, 0, -1, 0, (CGFloat)h);
            break;
        case 5: // Transpose (swap x, y)
            *out_w = h; *out_h = w;
            t = CGAffineTransformMake(0, -1, -1, 0, (CGFloat)h, (CGFloat)w);
            break;
        case 6: // Rotate 90 CW (display upright)
            *out_w = h; *out_h = w;
            t = CGAffineTransformMake(0, -1, 1, 0, 0, (CGFloat)w);
            break;
        case 7: // Transverse
            *out_w = h; *out_h = w;
            t = CGAffineTransformMake(0, 1, 1, 0, 0, 0);
            break;
        case 8: // Rotate 270 CW
            *out_w = h; *out_h = w;
            t = CGAffineTransformMake(0, 1, -1, 0, (CGFloat)h, 0);
            break;
        default:
            break;
    }
    return t;
}

int32_t bm_image_decode_open(const uint8_t *path_ptr, size_t path_len,
                             uint64_t *out_handle, uint64_t *out_w, uint64_t *out_h) {
    if (!path_ptr || path_len == 0 || !out_handle || !out_w || !out_h) {
        return -1;
    }
    *out_handle = 0;
    *out_w = 0;
    *out_h = 0;
    @autoreleasepool {
        NSString *path = [[NSString alloc] initWithBytes:path_ptr length:path_len encoding:NSUTF8StringEncoding];
        if (!path) return -1;
        NSURL *url = [NSURL fileURLWithPath:path];
        if (!url) return -1;
        CGImageSourceRef src = CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
        if (!src) return -1;
        if (CGImageSourceGetCount(src) == 0) {
            CFRelease(src);
            return -1;
        }
        int orientation = 1;
        CFDictionaryRef props = CGImageSourceCopyPropertiesAtIndex(src, 0, NULL);
        if (props) {
            CFNumberRef ori = (CFNumberRef)CFDictionaryGetValue(props, kCGImagePropertyOrientation);
            if (ori) CFNumberGetValue(ori, kCFNumberIntType, &orientation);
            CFRelease(props);
        }
        CGImageRef img = CGImageSourceCreateImageAtIndex(src, 0, NULL);
        CFRelease(src);
        if (!img) return -1;
        size_t iw = CGImageGetWidth(img);
        size_t ih = CGImageGetHeight(img);
        if (iw == 0 || ih == 0 || iw > 16384 || ih > 16384 || (uint64_t)iw * (uint64_t)ih > 16777216ULL) {
            CGImageRelease(img);
            return -2;
        }
        size_t ow = iw, oh = ih;
        CGAffineTransform xform = bm_exif_transform(orientation, iw, ih, &ow, &oh);
        size_t rgba_bytes = ow * oh * 4;
        uint8_t *rgba = (uint8_t *)malloc(rgba_bytes);
        if (!rgba) {
            CGImageRelease(img);
            return -3;
        }
        memset(rgba, 255, rgba_bytes);
        CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
        if (!cs) {
            free(rgba);
            CGImageRelease(img);
            return -3;
        }
        CGContextRef ctx = CGBitmapContextCreate(
            rgba, ow, oh, 8, ow * 4, cs,
            kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
        CGColorSpaceRelease(cs);
        if (!ctx) {
            free(rgba);
            CGImageRelease(img);
            return -3;
        }
        CGContextSetRGBFillColor(ctx, 1.0, 1.0, 1.0, 1.0);
        CGContextFillRect(ctx, CGRectMake(0, 0, (CGFloat)ow, (CGFloat)oh));
        CGContextConcatCTM(ctx, xform);
        CGContextDrawImage(ctx, CGRectMake(0, 0, (CGFloat)iw, (CGFloat)ih), img);
        CGContextRelease(ctx);
        CGImageRelease(img);

        uint64_t rgb_len = (uint64_t)ow * (uint64_t)oh * 3ULL;
        uint8_t *rgb = (uint8_t *)malloc((size_t)rgb_len);
        if (!rgb) {
            free(rgba);
            return -3;
        }
        size_t pixels = ow * oh;
        for (size_t i = 0; i < pixels; ++i) {
            uint8_t a = rgba[i * 4 + 3];
            rgb[i * 3 + 0] = bm_blend_white(rgba[i * 4 + 0], a);
            rgb[i * 3 + 1] = bm_blend_white(rgba[i * 4 + 1], a);
            rgb[i * 3 + 2] = bm_blend_white(rgba[i * 4 + 2], a);
        }
        free(rgba);

        BmDecodedImage *box = (BmDecodedImage *)malloc(sizeof(BmDecodedImage));
        if (!box) {
            free(rgb);
            return -3;
        }
        box->width = (uint32_t)ow;
        box->height = (uint32_t)oh;
        box->byte_len = rgb_len;
        box->rgb = rgb;
        *out_handle = (uint64_t)(uintptr_t)box;
        *out_w = (uint64_t)ow;
        *out_h = (uint64_t)oh;
        return 0;
    }
}

int32_t bm_image_read_rgb(uint64_t handle, uint8_t *dst, size_t len) {
    if (handle == 0 || !dst) return -1;
    BmDecodedImage *box = (BmDecodedImage *)(uintptr_t)handle;
    if ((uint64_t)len != box->byte_len) return -1;
    memcpy(dst, box->rgb, len);
    return 0;
}

void bm_image_close(uint64_t handle) {
    if (handle == 0) return;
    BmDecodedImage *box = (BmDecodedImage *)(uintptr_t)handle;
    if (box->rgb) free(box->rgb);
    free(box);
}

// Write straight RGBA8 pixels atomically as a PNG via macOS ImageIO.
// Returns 0 on success, negative on invalid input or write failure.
int32_t bm_image_write_png_rgba(const uint8_t *path_ptr, size_t path_len,
                                uint64_t width, uint64_t height,
                                const uint8_t *rgba_ptr, size_t rgba_len) {
    if (!path_ptr || path_len == 0 || !rgba_ptr || width == 0 || height == 0) return -1;
    if (width > 16384 || height > 16384) return -2;
    uint64_t expected = width * height * 4ULL;
    if ((uint64_t)rgba_len != expected) return -1;
    @autoreleasepool {
        NSString *path = [[NSString alloc] initWithBytes:path_ptr length:path_len encoding:NSUTF8StringEncoding];
        if (!path.length) return -1;
        NSString *tmpPath = [path stringByAppendingString:@".part"];
        CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
        if (!cs) return -3;
        CGDataProviderRef dp = CGDataProviderCreateWithData(NULL, rgba_ptr, rgba_len, NULL);
        if (!dp) {
            CGColorSpaceRelease(cs);
            return -3;
        }
        // Straight (un-premultiplied) RGBA8 matching PIL Image.fromarray("RGBA").
        CGImageRef img = CGImageCreate(
            (size_t)width, (size_t)height, 8, 32, (size_t)(width * 4ULL),
            cs, kCGBitmapByteOrderDefault | kCGImageAlphaLast,
            dp, NULL, false, kCGRenderingIntentDefault);
        CGDataProviderRelease(dp);
        CGColorSpaceRelease(cs);
        if (!img) return -3;
        NSURL *tmpUrl = [NSURL fileURLWithPath:tmpPath];
        CGImageDestinationRef dst = CGImageDestinationCreateWithURL(
            (__bridge CFURLRef)tmpUrl, CFSTR("public.png"), 1, NULL);
        if (!dst) {
            CGImageRelease(img);
            return -3;
        }
        CGImageDestinationAddImage(dst, img, NULL);
        BOOL ok = CGImageDestinationFinalize(dst);
        CFRelease(dst);
        CGImageRelease(img);
        if (!ok) {
            unlink(tmpPath.fileSystemRepresentation);
            return -4;
        }
        if (rename(tmpPath.fileSystemRepresentation, path.fileSystemRepresentation) != 0) {
            unlink(tmpPath.fileSystemRepresentation);
            return -4;
        }
        return 0;
    }
}

// Decode any ImageIO-supported image (EXIF-oriented, white background for
// alpha), resize with high-quality interpolation to exact target (w, h), and
// write straight RGBA8 pixels into out_ptr. Returns 0 on success.
int32_t bm_image_decode_rgba_resized(const uint8_t *path_ptr, size_t path_len,
                                     uint64_t width, uint64_t height,
                                     uint8_t *out_ptr, size_t out_len) {
    if (!path_ptr || path_len == 0 || !out_ptr || width == 0 || height == 0) return -1;
    if (width > 4096 || height > 4096) return -2;
    uint64_t expected = width * height * 4ULL;
    if ((uint64_t)out_len != expected) return -1;
    @autoreleasepool {
        NSString *path = [[NSString alloc] initWithBytes:path_ptr length:path_len encoding:NSUTF8StringEncoding];
        if (!path.length) return -1;
        NSURL *url = [NSURL fileURLWithPath:path];
        CGImageSourceRef src = url ? CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL) : NULL;
        if (!src || CGImageSourceGetCount(src) == 0) {
            if (src) CFRelease(src);
            return -1;
        }
        int orientation = 1;
        CFDictionaryRef props = CGImageSourceCopyPropertiesAtIndex(src, 0, NULL);
        if (props) {
            CFNumberRef ori = (CFNumberRef)CFDictionaryGetValue(props, kCGImagePropertyOrientation);
            if (ori) CFNumberGetValue(ori, kCFNumberIntType, &orientation);
            CFRelease(props);
        }
        CGImageRef img = CGImageSourceCreateImageAtIndex(src, 0, NULL);
        CFRelease(src);
        if (!img) return -1;
        size_t iw = CGImageGetWidth(img), ih = CGImageGetHeight(img);
        if (iw == 0 || ih == 0 || iw > 16384 || ih > 16384) {
            CGImageRelease(img);
            return -2;
        }
        size_t ow = iw, oh = ih;
        CGAffineTransform xform = bm_exif_transform(orientation, iw, ih, &ow, &oh);
        // First render upright with EXIF orientation onto opaque white.
        uint8_t *upright = (uint8_t *)malloc(ow * oh * 4ULL);
        if (!upright) { CGImageRelease(img); return -3; }
        memset(upright, 255, ow * oh * 4ULL);
        CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
        CGContextRef c0 = CGBitmapContextCreate(
            upright, ow, oh, 8, ow * 4ULL, cs,
            kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
        if (!c0) { free(upright); CGColorSpaceRelease(cs); CGImageRelease(img); return -3; }
        CGContextConcatCTM(c0, xform);
        CGContextDrawImage(c0, CGRectMake(0, 0, (CGFloat)iw, (CGFloat)ih), img);
        CGImageRef oriented = CGBitmapContextCreateImage(c0);
        CGContextRelease(c0);
        CGImageRelease(img);
        free(upright);
        if (!oriented) { CGColorSpaceRelease(cs); return -3; }

        // Resize to exact (width, height) using high-quality interpolation.
        memset(out_ptr, 255, out_len);
        CGContextRef c1 = CGBitmapContextCreate(
            out_ptr, (size_t)width, (size_t)height, 8, (size_t)(width * 4ULL), cs,
            kCGImageAlphaPremultipliedLast | kCGBitmapByteOrder32Big);
        CGColorSpaceRelease(cs);
        if (!c1) { CGImageRelease(oriented); return -3; }
        CGContextSetInterpolationQuality(c1, kCGInterpolationHigh);
        CGContextDrawImage(c1, CGRectMake(0, 0, (CGFloat)width, (CGFloat)height), oriented);
        CGContextRelease(c1);
        CGImageRelease(oriented);
        // Force opaque alpha channel (RGB was composited on white).
        for (size_t i = 3; i < out_len; i += 4) out_ptr[i] = 255;
        return 0;
    }
}
