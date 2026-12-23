// The wallpaper is a passive window. Finder still receives the original
// gesture and we don't install a tap or subscribe to keyboard input.
@interface WallpaperPanel : NSPanel
@end
@implementation WallpaperPanel
- (BOOL)canBecomeKeyWindow {return NO;}
- (BOOL)canBecomeMainWindow {return NO;}
@end

static BOOL desktopLayer(NSInteger layer) {
    return layer >= CGWindowLevelForKey(kCGDesktopWindowLevelKey) &&
           layer <= CGWindowLevelForKey(kCGDesktopIconWindowLevelKey);
}

static BOOL desktopSurface(NSWindow *wall, NSEvent *event, NSPoint point) {
    if (!NSPointInRect(point,wall.screen.visibleFrame)) return NO;
    CGEventRef cg = event.CGEvent;
    if (!cg) return NO;
    CGPoint quartz = CGEventGetLocation(cg);
    CGWindowID target = (CGWindowID)CGEventGetIntegerValueField(cg,
        kCGMouseEventWindowUnderMousePointerThatCanHandleThisEvent);
    if (!target) target=(CGWindowID)CGEventGetIntegerValueField(cg,kCGMouseEventWindowUnderMousePointer);
    if (target == wall.windowNumber) target = 0;
    NSArray *windows = CFBridgingRelease(CGWindowListCopyWindowInfo(
        target ? kCGWindowListOptionIncludingWindow : kCGWindowListOptionOnScreenOnly, target));
    for (NSDictionary *record in windows) {
        if ([record[(__bridge NSString *)kCGWindowNumber] integerValue] == wall.windowNumber) continue;
        CGRect bounds;
        if (!CGRectMakeWithDictionaryRepresentation(
                (__bridge CFDictionaryRef)record[(__bridge NSString *)kCGWindowBounds],&bounds)
            || !CGRectContainsPoint(bounds,quartz)
            || [record[(__bridge NSString *)kCGWindowAlpha] doubleValue] <= 0) continue;
        if (!desktopLayer([record[(__bridge NSString *)kCGWindowLayer] integerValue])) return NO;
        // If Accessibility is already enabled, exclude individual Finder
        // items as well. Never request this permission just to use a wallpaper.
        if (AXIsProcessTrusted() && event.type!=NSEventTypeMouseMoved) {
            AXUIElementRef system = AXUIElementCreateSystemWide(), item = NULL;
            AXUIElementCopyElementAtPosition(system,quartz.x,quartz.y,&item);
            CFRelease(system);
            if (item) {
                CFTypeRef role = NULL;
                AXUIElementCopyAttributeValue(item,kAXRoleAttribute,&role);
                CFRelease(item);
                NSString *name = CFBridgingRelease(role);
                if ([@[@"AXImage",@"AXButton",@"AXStaticText",@"AXCell",@"AXGroup",
                        @"AXMenuItem",@"AXLink",@"AXTextField"] containsObject:name]) return NO;
            }
        }
        return YES;
    }
    return NO;
}

static void forwardMouse(NSWindow *wall, WKWebView *web, NSEvent *event, NSPoint point) {
    NSPoint local=[wall convertPointFromScreen:point];
    NSView *hit=[web hitTest:local];
    if (!hit) return;
    NSEvent *copy=[NSEvent mouseEventWithType:event.type location:local
        modifierFlags:event.modifierFlags timestamp:event.timestamp windowNumber:wall.windowNumber
        context:nil eventNumber:event.eventNumber clickCount:event.type==NSEventTypeMouseMoved?0:event.clickCount
        pressure:event.pressure];
    switch(event.type){
        case NSEventTypeLeftMouseDown: [hit mouseDown:copy]; break;
        case NSEventTypeLeftMouseDragged: [hit mouseDragged:copy]; break;
        case NSEventTypeLeftMouseUp: [hit mouseUp:copy]; break;
        case NSEventTypeMouseMoved: [hit mouseMoved:copy]; break;
        default: break;
    }
}
