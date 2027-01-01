#import "../../crates/uk-video-layer/src/view.m"
#include <assert.h>
int main() {
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSView *parent = [[NSView alloc] initWithFrame:NSMakeRect(0,0,320,200)];
        WKWebView *web = [[WKWebView alloc] initWithFrame:parent.bounds];
        [parent addSubview:web];
        void *base = uk_backing(web);
        assert(base && parent.subviews.firstObject == (__bridge NSView *)base);
        void *pic = uk_picture((__bridge NSView *)base);
        NSView *view = (__bridge NSView *)pic;
        uk_rect(view, 8, 15, 100, 80);
        assert(NSEqualRects(view.frame,NSMakeRect(8,105,100,80)));
        UInt8 bytes[] = {7, 42, 183, 0};
        uk_draw(view,bytes,1,1,4);
        bytes[2] = 0;
        CGImageRef image = (__bridge CGImageRef)view.layer.contents;
        assert(image && CGImageGetWidth(image)==1);
        NSBitmapImageRep *rep = [[NSBitmapImageRep alloc] initWithCGImage:image];
        NSColor *color = [[rep colorAtX:0 y:0] colorUsingColorSpace:NSColorSpace.deviceRGBColorSpace];
        assert(color.redComponent > 0.6 && color.blueComponent < 0.1);
        uk_draw(view,NULL,0,0,0);
        assert(!view.layer.contents);
        uk_remove(pic);
        uk_remove(base);
        assert(parent.subviews.count == 1);
    }
    puts("Mac video layer OK");
}
