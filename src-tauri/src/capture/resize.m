#import <Cocoa/Cocoa.h>
#import <objc/runtime.h>

// AppKit's contentAspectRatio scales the toolbar along with the image.
// Adjust its proposed frame before live resize, leaving the opposite edge anchored.
static char imageGeometryKey;
static NSSize imageWindowWillResize(id __unused self, SEL __unused selector, NSWindow *window, NSSize proposed) {
    NSValue *geometry = objc_getAssociatedObject(window, &imageGeometryKey);
    if (!geometry) return proposed;
    NSSize values = geometry.sizeValue;
    CGFloat ratio = values.width, toolbar = values.height;
    NSSize current = window.frame.size;
    if (fabs(proposed.width - current.width) >= fabs(proposed.height - current.height) * ratio) {
        proposed.width = MAX(proposed.width, MAX(2, 2 * ratio));
        proposed.height = round(proposed.width / ratio) + toolbar;
    } else {
        CGFloat height = MAX(proposed.height - toolbar, MAX(2, 2 / ratio));
        proposed.width = round(height * ratio);
        proposed.height = height + toolbar;
    }
    return proposed;
}

bool jajan_set_capture_resize(NSWindow *window, double ratio, double toolbar) {
    if (ratio > 0) {
        id delegate = window.delegate;
        if (!delegate) return false;
        Class cls = object_getClass(delegate);
        SEL selector = @selector(windowWillResize:toSize:);
        Method method = class_getInstanceMethod(cls, selector);
        if (!method) {
            struct objc_method_description signature =
                protocol_getMethodDescription(@protocol(NSWindowDelegate), selector, NO, YES);
            if (!signature.types || !class_addMethod(cls, selector, (IMP)imageWindowWillResize, signature.types))
                return false;
        } else if (method_getImplementation(method) != (IMP)imageWindowWillResize) {
            return false;
        }
        if (!objc_getAssociatedObject(window, &imageGeometryKey)) {
            // Refresh AppKit's optional delegate method cache for this window.
            window.delegate = nil;
            window.delegate = delegate;
        }
    }
    NSValue *geometry = ratio > 0 ? [NSValue valueWithSize:NSMakeSize(ratio, toolbar)] : nil;
    objc_setAssociatedObject(window, &imageGeometryKey, geometry, OBJC_ASSOCIATION_RETAIN_NONATOMIC);
    return true;
}
