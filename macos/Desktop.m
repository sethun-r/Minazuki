#import <Cocoa/Cocoa.h>
#import <WebKit/WebKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <ServiceManagement/ServiceManagement.h>
#import "Assets.h"
#import "Input.h"

@interface Desktop : NSObject <NSApplicationDelegate,NSWindowDelegate,WKScriptMessageHandler,WKNavigationDelegate,WKUIDelegate>
@property(nonatomic,strong) WallpaperPanel *wall;
@property(nonatomic,strong) NSWindow *settings;
@property(nonatomic,strong) WKWebView *scene,*ui;
@property(nonatomic,strong) NSStatusItem *item;
@property(nonatomic,strong) NSMenuItem *flip,*pauseItem;
@property(nonatomic,strong) id monitor;
@property(nonatomic,copy) NSString *root,*folder,*target,*notice;
@property(nonatomic,strong) NSDictionary *state,*lastScene;
@property(nonatomic) BOOL sceneReady,uiReady,painted,sleeping,testing,importing,buttonHeld;
@property(nonatomic) NSTimeInterval movedAt;
- (void)runTests;
@end

@implementation Desktop

- (WKWebView *)web:(NSString *)page frame:(NSRect)frame {
    WKWebViewConfiguration *config=[WKWebViewConfiguration new];
    [config setURLSchemeHandler:[LocalAssets new] forURLScheme:@"minazuki"];
    [config.userContentController addScriptMessageHandler:self name:@"minazuki"];
    [config.userContentController addUserScript:[[WKUserScript alloc] initWithSource:bridge
        injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    if(self.testing){
        NSString *readback=@"const get=HTMLCanvasElement.prototype.getContext;HTMLCanvasElement.prototype.getContext=function(k,o){return get.call(this,k,k==='webgl2'?{...o,preserveDrawingBuffer:true}:o)};";
        [config.userContentController addUserScript:[[WKUserScript alloc] initWithSource:readback
            injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    }
    NSString *pause=[NSString stringWithContentsOfFile:[self.folder stringByAppendingPathComponent:@"wallpaper/js/web-pause.js"]
                                      encoding:NSUTF8StringEncoding error:nil];
    [config.userContentController addUserScript:[[WKUserScript alloc] initWithSource:pause
        injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:NO]];
    config.mediaTypesRequiringUserActionForPlayback=WKAudiovisualMediaTypeAudio;
    config.preferences.javaScriptCanOpenWindowsAutomatically=NO;
    if (self.testing) config.websiteDataStore=WKWebsiteDataStore.nonPersistentDataStore;
    if(self.testing){
        [config.userContentController addUserScript:[[WKUserScript alloc]
            initWithSource:@"window.addEventListener('error',e=>window.webkit.messageHandlers.minazuki.postMessage({type:'testError',message:e.message||'asset error'}),true)"
            injectionTime:WKUserScriptInjectionTimeAtDocumentStart forMainFrameOnly:YES]];
    }
    WKWebView *view=[[WKWebView alloc] initWithFrame:frame configuration:config];
    view.navigationDelegate=self;
    view.UIDelegate=self;
    view.autoresizingMask=NSViewWidthSizable|NSViewHeightSizable;
    view.underPageBackgroundColor=[NSColor blackColor];
    view.allowsLinkPreview=NO;
    [view loadRequest:[NSURLRequest requestWithURL:[NSURL URLWithString:page]]];
    return view;
}
- (void)webView:(WKWebView *)view decidePolicyForNavigationAction:(WKNavigationAction *)action
      decisionHandler:(void (^)(WKNavigationActionPolicy))decision {
    NSURL *url=action.request.URL;
    BOOL allowed=NO;
    if (action.targetFrame.isMainFrame) {
        allowed=[url.absoluteString isEqual:(view==self.scene?entry:panel)];
    } else if (action.targetFrame && !action.shouldPerformDownload) {
        allowed=[url.absoluteString isEqual:@"about:blank"] ||
            ([url.scheme isEqual:@"minazuki"] && [url.host hasSuffix:@".paper.example"]);
    }
    decision(allowed?WKNavigationActionPolicyAllow:WKNavigationActionPolicyCancel);
}
- (void)webView:(WKWebView *)view requestMediaCapturePermissionForOrigin:(WKSecurityOrigin *)origin
    initiatedByFrame:(WKFrameInfo *)frame type:(WKMediaCaptureType)type
    decisionHandler:(void (^)(WKPermissionDecision))decision {
    decision(WKPermissionDecisionDeny);
}
- (void)webView:(WKWebView *)view didFailProvisionalNavigation:(WKNavigation *)nav withError:(NSError *)error {
    if (error.code==NSURLErrorCancelled) return;
    NSLog(@"Minazuki could not load a page. %@",error.localizedDescription);
    self.notice=error.localizedDescription;
    [self refresh];
}
- (void)webViewWebContentProcessDidTerminate:(WKWebView *)view {
    if (view==self.ui) self.uiReady=NO;
    if (view==self.scene){self.sceneReady=NO; self.painted=NO; self.lastScene=nil;}
    [view reload];
}
- (void)userContentController:(WKUserContentController *)controller didReceiveScriptMessage:(WKScriptMessage *)message {
    if (!message.frameInfo.isMainFrame || ![message.body isKindOfClass:NSDictionary.class]) return;
    NSDictionary *body=message.body;
    NSString *op=body[@"type"];
    if (![op isKindOfClass:NSString.class]) return;
    if (self.testing && [op isEqual:@"testError"]) NSLog(@"WebKit test error. %@",body[@"message"]);
    if (message.webView==self.scene && [self.scene.URL.absoluteString isEqual:entry]) {
        if ([op isEqual:@"ready"]) {if(self.testing) NSLog(@"Desktop page ready"); self.sceneReady=YES; self.lastScene=nil;}
        else if ([op isEqual:@"painted"]) {
            self.painted=YES;
            if (self.testing) NSLog(@"Wallpaper painted. %@",body[@"message"]);
        }
        else if ([op isEqual:@"error"]||[op isEqual:@"mediaError"]) {
            if ([op isEqual:@"mediaError"] && [body[@"key"] isEqual:self.state[@"prefs"][@"active"]]) {
                // The player already fell back to Minazuki. Keep the editor
                // and desktop click handling on the wallpaper now visible.
                [self accept:core(@{@"op":@"apply",@"id":@""})];
            }
            self.notice=[op isEqual:@"mediaError"]?@"This wallpaper could not play. Try an H.264 MP4 or an offline HTML project.":body[@"message"];
            NSLog(@"Minazuki scene error. %@",self.notice);
        }else if (![op isEqual:@"mediaReady"])return;
        [self refresh];
        return;
    }
    if (message.webView!=self.ui || ![self.ui.URL.absoluteString isEqual:panel]) return;
    if ([op isEqual:@"ready"]) {if(self.testing) NSLog(@"Settings page ready"); self.uiReady=YES;[self refresh];return;}
    if ([op isEqual:@"pick"]) {[self pick];return;}
    if ([op isEqual:@"remove"]) {[self confirmRemoval:body[@"id"]];return;}
    if ([op isEqual:@"dismiss"]) {self.notice=nil;[self refresh];return;}
    if ([op isEqual:@"login"]) {
        if (self.testing) return;
        NSError *err=nil;
        SMAppService *login=SMAppService.mainAppService;
        if ([body[@"value"] boolValue]) [login registerAndReturnError:&err];
        else [login unregisterAndReturnError:&err];
        self.notice=err.localizedDescription;
        if (login.status==SMAppServiceStatusRequiresApproval)
            self.notice=@"Allow Minazuki in System Settings under Login Items.";
        [self refresh];
        return;
    }
    // The page can never initialize state, import a path or fetch a file.
    if (![@[@"toggle",@"slider",@"paper",@"apply",@"pause",@"switch",@"reset"] containsObject:op]) return;
    NSMutableDictionary *m=[body mutableCopy];
    m[@"op"]=op;
    [self accept:core(m)];
}
- (void)accept:(NSDictionary *)response {
    if (!response) return;
    self.notice=response[@"error"];
    if (!self.notice) self.state=response;
    [self refresh];
}
- (void)pick {
    if (self.importing || !self.settings) return;
    NSOpenPanel *picker=NSOpenPanel.openPanel;
    picker.canChooseDirectories=NO;
    picker.allowsMultipleSelection=NO;
    picker.prompt=@"Add wallpaper";
    picker.message=@"Select a .web file, ZIP, offline HTML file, video or image.";
    [picker beginSheetModalForWindow:self.settings completionHandler:^(NSModalResponse result){
        if (result==NSModalResponseOK && picker.URL.isFileURL) [self importFile:picker.URL.path approval:@""];
    }];
}
- (void)importFile:(NSString *)path approval:(NSString *)approval {
    if (self.importing) return;
    if ([self.state[@"prefs"][@"papers"] count]>=500) {
        self.notice=@"Remove a wallpaper to make room for this one."; [self refresh]; return;
    }
    self.importing=YES;
    self.notice=nil;
    [self refresh];
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
        NSDictionary *res=core(@{@"op":@"importFile",@"root":self.root,@"source":path,@"approval":approval});
        dispatch_async(dispatch_get_main_queue(), ^{
            if (res[@"review"]) {
                if (!self.settings.visible || approval.length) {
                    self.importing=NO;
                    self.notice=@"Web import cancelled."; [self refresh]; return;
                }
                NSAlert *a=[NSAlert new];
                a.alertStyle=NSAlertStyleWarning;
                a.messageText=@"Trust this web wallpaper?";
                a.informativeText=[NSString stringWithFormat:@"This wallpaper can run JavaScript in the preview and on your desktop.\n\n%@\n\nMinazuki cannot verify who made it. Cancel unless you trust the source.",path.lastPathComponent];
                [a addButtonWithTitle:@"Cancel"];
                [a addButtonWithTitle:@"Trust and Import"];
                [a beginSheetModalForWindow:self.settings completionHandler:^(NSModalResponse answer) {
                    self.importing=NO;
                    if (answer==NSAlertSecondButtonReturn && self.settings.visible) {
                        [self importFile:path approval:res[@"review"]];
                    } else {
                        self.notice=@"Web import cancelled."; [self refresh];
                    }
                }];
                return;
            }
            self.importing=NO;
            [self accept:res[@"paper"]?core(@{@"op":@"add",@"paper":res[@"paper"]}):res];
        });
    });
}
- (void)confirmRemoval:(NSString *)key {
    for (NSDictionary *p in self.state[@"prefs"][@"papers"]) {
        if (![p[@"id"] isEqual:key]) continue;
        NSAlert *a=[NSAlert new];
        a.messageText=[NSString stringWithFormat:@"Remove “%@”?",p[@"name"]];
        a.informativeText=@"This deletes the app’s copy. Your original file stays where it is.";
        [a addButtonWithTitle:@"Cancel"];
        [a addButtonWithTitle:@"Remove"];
        [a beginSheetModalForWindow:self.settings completionHandler:^(NSModalResponse result){
            if(result==NSAlertSecondButtonReturn) [self accept:core(@{@"op":@"remove",@"id":key})];
        }];
        return;
    }
}
- (void)refresh {
    NSDictionary *p=self.state[@"prefs"];
    NSString *active=p[@"active"];
    NSDictionary *paper=nil;
    for (NSDictionary *item in p[@"papers"]) if ([item[@"id"] isEqual:active] && ![item[@"locked"] boolValue]) {paper=item;break;}
    BOOL paused=[self.state[@"paused"] boolValue]||self.sleeping;
    BOOL red=[p[@"red"] boolValue];
    self.flip.enabled=!paper&&!paused;
    self.flip.title=red?@"Switch to Monochrome":@"Switch to Red";
    self.pauseItem.title=[self.state[@"paused"] boolValue]?@"Resume Wallpaper":@"Pause Wallpaper";
    self.item.button.toolTip=paper?paper[@"name"]:(red?@"Minazuki • Red":@"Minazuki • Monochrome");
    NSString *input=@"";
    if (!paused && !self.sleeping) {
        if (!paper && [p[@"clicks"] boolValue]) input=@"built-in";
        if ([paper[@"kind"] isEqual:@"web"] && [paper[@"mouseInteraction"] boolValue]) input=active;
    }
    [self listen:input];
    NSDictionary *scene=@{@"type":@"scene",@"paused":@(paused),@"red":@(red),
        @"neutral":p[@"neutral"],@"settings":p[@"sliders"],@"paper":paper ?: NSNull.null};
    if (self.sceneReady && ![self.lastScene isEqual:scene]) {
        self.lastScene=scene;
        sendPage(self.scene,scene);
    }
    if (self.uiReady) {
        NSMutableDictionary *status=[self.state mutableCopy];
        status[@"importing"]=@(self.importing);
        status[@"notice"]=self.notice ?: @"";
        status[@"running"]=@(self.painted);
        status[@"login"]=@(!self.testing && SMAppService.mainAppService.status==SMAppServiceStatusEnabled);
        sendPage(self.ui,status);
    }
}
- (void)listen:(NSString *)target {
    if ([target isEqual:self.target]) return;
    if (self.monitor) {[NSEvent removeMonitor:self.monitor];self.monitor=nil;}
    self.target=target;
    self.buttonHeld=NO;
    if (!target.length || self.testing) return;
    NSEventMask mask=NSEventMaskLeftMouseDown|NSEventMaskLeftMouseUp|NSEventMaskLeftMouseDragged;
    if (![target isEqual:@"built-in"]) mask|=NSEventMaskMouseMoved;
    __weak Desktop *weakSelf=self;
    self.monitor=[NSEvent addGlobalMonitorForEventsMatchingMask:mask handler:^(NSEvent *event){
        [weakSelf mouse:event];
    }];
}
- (void)mouse:(NSEvent *)event {
    BOOL move=event.type==NSEventTypeMouseMoved;
    if (move && event.timestamp-self.movedAt<1.0/60) return;
    if (move) self.movedAt=event.timestamp;
    CGEventRef cg=event.CGEvent;
    if (!cg) return;
    CGPoint quartz=CGEventGetLocation(cg);
    NSPoint point=NSMakePoint(quartz.x,NSMaxY(NSScreen.screens.firstObject.frame)-quartz.y);
    BOOL plain=!(event.modifierFlags & (NSEventModifierFlagCommand|NSEventModifierFlagControl|
                    NSEventModifierFlagShift|NSEventModifierFlagOption));
    BOOL hit=plain && desktopSurface(self.wall,event,point);
    if ([self.target isEqual:@"built-in"]) {
        NSString *phase=event.type==NSEventTypeLeftMouseDown?@"down":
            event.type==NSEventTypeLeftMouseUp?@"up":@"drag";
        [self pointer:phase at:point time:event.timestamp eligible:hit && event.clickCount<=1];
    } else if (self.target.length) {
        if (event.type==NSEventTypeLeftMouseDown) self.buttonHeld=hit;
        if ((move&&hit)||self.buttonHeld) forwardMouse(self.wall,self.scene,event,point);
        if (event.type==NSEventTypeLeftMouseUp) self.buttonHeld=NO;
    }
}
- (void)pointer:(NSString *)phase at:(NSPoint)p time:(double)t eligible:(BOOL)eligible {
    [self accept:core(@{@"op":@"pointer",@"phase":phase,@"x":@(p.x),@"y":@(p.y),@"time":@(t),@"eligible":@(eligible)})];
}
- (void)toggle:(id)sender {[self accept:core(@{@"op":@"switch"})];}
- (void)pause:(id)sender {[self accept:core(@{@"op":@"pause"})];}
- (void)show:(id)sender {
    if (!self.settings) {
        NSRect visible=NSScreen.screens.firstObject.visibleFrame;
        NSRect frame=NSMakeRect(0,0,MIN(1010,visible.size.width-48),MIN(702,visible.size.height-70));
        self.settings=[[NSWindow alloc] initWithContentRect:frame styleMask:NSWindowStyleMaskTitled|
            NSWindowStyleMaskClosable|NSWindowStyleMaskResizable|NSWindowStyleMaskMiniaturizable
            backing:NSBackingStoreBuffered defer:NO];
        self.settings.title=@"Minazuki";
        self.settings.releasedWhenClosed=NO;
        self.settings.delegate=self;
        self.settings.contentMinSize=NSMakeSize(620,460);
        self.settings.appearance=[NSAppearance appearanceNamed:NSAppearanceNameDarkAqua];
        self.ui=[self web:panel frame:self.settings.contentView.bounds];
        self.settings.contentView=self.ui;
        [self.settings center];
    }
    [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
    [self.settings makeKeyAndOrderFront:nil];
    [NSApp activateIgnoringOtherApps:YES];
}
- (void)windowWillClose:(NSNotification *)notification {
    if (notification.object!=self.settings) return;
    self.uiReady=NO;
    [self.ui.configuration.userContentController removeScriptMessageHandlerForName:@"minazuki"];
    [self.ui stopLoading];
    self.ui=nil;
    self.settings.delegate=nil;
    self.settings=nil;
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
}
- (BOOL)applicationShouldHandleReopen:(NSApplication *)app hasVisibleWindows:(BOOL)flag {
    [self show:nil];return YES;
}
- (BOOL)applicationShouldTerminateAfterLastWindowClosed:(NSApplication *)app {return NO;}
- (void)menus {
    NSMenu *bar=[NSMenu new];
    NSMenuItem *top=[bar addItemWithTitle:@"Minazuki" action:nil keyEquivalent:@""];
    NSMenu *app=[NSMenu new];
    [app addItemWithTitle:@"Close Settings" action:@selector(performClose:) keyEquivalent:@"w"];
    [app addItemWithTitle:@"Quit Minazuki" action:@selector(terminate:) keyEquivalent:@"q"];
    top.submenu=app;
    NSApp.mainMenu=bar;
    self.item=[NSStatusBar.systemStatusBar statusItemWithLength:NSVariableStatusItemLength];
    self.item.button.image=[NSImage imageWithSystemSymbolName:@"circle.lefthalf.filled" accessibilityDescription:@"Minazuki"];
    NSMenu *menu=[NSMenu new]; menu.autoenablesItems=NO;
    [menu addItemWithTitle:@"Open Minazuki…" action:@selector(show:) keyEquivalent:@""].target=self;
    [menu addItem:NSMenuItem.separatorItem];
    self.flip=[menu addItemWithTitle:@"Switch Color" action:@selector(toggle:) keyEquivalent:@""];
    self.flip.target=self;
    self.pauseItem=[menu addItemWithTitle:@"Pause Wallpaper" action:@selector(pause:) keyEquivalent:@""];
    self.pauseItem.target=self;
    [menu addItem:NSMenuItem.separatorItem];
    [menu addItemWithTitle:@"Quit Minazuki" action:@selector(terminate:) keyEquivalent:@"q"].target=NSApp;
    self.item.menu=menu;
}
- (void)sleep:(NSNotification *)note {self.sleeping=YES; [self refresh];}
- (void)wake:(NSNotification *)note {self.sleeping=NO; [self refresh];}
- (void)applicationDidChangeScreenParameters:(NSNotification *)note {
    if (NSScreen.screens.count) [self.wall setFrame:NSScreen.screens.firstObject.frame display:YES];
}
- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    self.testing=[NSProcessInfo.processInfo.arguments containsObject:@"--self-test"];
    self.folder=[NSBundle.mainBundle.resourcePath stringByAppendingPathComponent:@"web"];
    self.root=self.testing?[NSTemporaryDirectory() stringByAppendingPathComponent:NSUUID.UUID.UUIDString]:
        [NSHomeDirectory() stringByAppendingPathComponent:@"Library/Application Support/Minazuki"];
    self.state=core(@{@"op":@"init",@"root":self.root,@"web":self.folder});
    if (!self.state[@"prefs"]) {
        NSLog(@"Minazuki startup error. %@",self.state[@"error"]);
        if (!self.testing) {
            NSAlert *a=[NSAlert new];a.messageText=@"Minazuki could not load your settings.";
            a.informativeText=self.state[@"error"]?:@"Check your Application Support folder.";[a runModal];
        }
        exit(1);
    }
    [self menus];
    NSRect bounds=NSScreen.screens.firstObject.frame;
    self.wall=[[WallpaperPanel alloc] initWithContentRect:bounds
        styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel
        backing:NSBackingStoreBuffered defer:NO];
    self.wall.level=CGWindowLevelForKey(kCGDesktopWindowLevelKey)+1;
    self.wall.collectionBehavior=NSWindowCollectionBehaviorCanJoinAllSpaces|
        NSWindowCollectionBehaviorStationary|NSWindowCollectionBehaviorIgnoresCycle;
    self.wall.hidesOnDeactivate=NO;
    self.wall.hasShadow=NO;
    self.wall.ignoresMouseEvents=YES;
    self.wall.releasedWhenClosed=NO;
    self.wall.backgroundColor=NSColor.blackColor;
    self.scene=[self web:entry frame:self.wall.contentView.bounds];
    self.wall.contentView=self.scene;
    [self.wall orderFrontRegardless];
    [self show:nil];
    NSNotificationCenter *notes=NSWorkspace.sharedWorkspace.notificationCenter;
    [notes addObserver:self selector:@selector(sleep:) name:NSWorkspaceScreensDidSleepNotification object:nil];
    [notes addObserver:self selector:@selector(wake:) name:NSWorkspaceScreensDidWakeNotification object:nil];
    [self refresh];
    if (self.testing) {
        NSLog(@"Mac self-test starting. Wallpaper on %@",NSStringFromRect(self.wall.frame));
        [self runTests];
    }
}
- (void)applicationWillTerminate:(NSNotification *)note {
    if (self.monitor) [NSEvent removeMonitor:self.monitor];
    if (self.testing) [NSFileManager.defaultManager removeItemAtPath:self.root error:nil];
}
#include "Smoke.h"
@end

int mz_run(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        __attribute__((objc_precise_lifetime)) Desktop *delegate=[Desktop new];
        NSApp.delegate=delegate;
        [NSApp run];
        (void)delegate;
    }
    return 0;
}
