#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>
#import <WebKit/WebKit.h>

// The web view keeps all mouse events. The black backing covers the desktop
// even while the player is waiting for its first frame.
void *uk_backing(WKWebView *web) {
    if (!web.superview) return NULL;
    NSView *view = [[NSView alloc] initWithFrame:web.frame];
    view.autoresizingMask = NSViewWidthSizable | NSViewHeightSizable;
    view.wantsLayer = YES;
    view.layer.backgroundColor = NSColor.blackColor.CGColor;
    [web.superview addSubview:view positioned:NSWindowBelow relativeTo:web];
    return (__bridge_retained void *)view;
}

void *uk_picture(NSView *backing) {
    NSView *view = [[NSView alloc] initWithFrame:NSZeroRect];
    view.wantsLayer = YES;
    view.layer.contentsGravity = kCAGravityResizeAspect;
    view.layer.backgroundColor = NSColor.blackColor.CGColor;
    [backing addSubview:view];
    return (__bridge_retained void *)view;
}

void uk_remove(void *handle) {
    NSView *view = (__bridge_transfer NSView *)handle;
    [view removeFromSuperview];
}

void uk_rect(NSView *view, int x, int y, int width, int height) {
    view.hidden = width <= 0 || height <= 0;
    if (!view.hidden)
        view.frame = NSMakeRect(x, view.superview.bounds.size.height - y - height, width, height);
}

void uk_schedule(void (*draw)(void *), void *context) {
    dispatch_async_f(dispatch_get_main_queue(), context, draw);
}

void uk_draw(NSView *view, const UInt8 *bytes, size_t width, size_t height, size_t stride) {
    if (!bytes) {
        view.layer.contents = nil;
        return;
    }
    // Core Animation can keep the image after the player reuses its slot.
    CFDataRef copy = CFDataCreate(NULL, bytes, stride * height);
    CGDataProviderRef data = CGDataProviderCreateWithCFData(copy);
    CGColorSpaceRef rgb = CGColorSpaceCreateDeviceRGB();
    CGImageRef image = CGImageCreate(width, height, 8, 32, stride, rgb,
        kCGBitmapByteOrder32Little | kCGImageAlphaNoneSkipFirst, data, NULL, false, kCGRenderingIntentDefault);
    view.layer.contents = (__bridge id)image;
    CGImageRelease(image);
    CGColorSpaceRelease(rgb);
    CGDataProviderRelease(data);
    CFRelease(copy);
}
