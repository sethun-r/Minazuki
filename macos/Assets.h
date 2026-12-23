// All resources are served from the app bundle or a validated import.
// No web server is started. Never give an imported document a filesystem URL.
extern char *mz_execute(const char *);
extern void mz_free(char *);

static NSDictionary *core(NSDictionary *message) {
    NSData *data = [NSJSONSerialization dataWithJSONObject:message options:0 error:nil];
    if (!data) return @{@"error": @"Invalid message."};
    NSString *json = [[NSString alloc] initWithData:data encoding:NSUTF8StringEncoding];
    char *result = mz_execute(json.UTF8String);
    if (!result) return nil;
    NSData *response = [NSData dataWithBytes:result length:strlen(result)];
    mz_free(result);
    return [NSJSONSerialization JSONObjectWithData:response options:0 error:nil];
}

@interface LocalAssets : NSObject <WKURLSchemeHandler>
@property(nonatomic,strong) NSMutableSet *running;
@end
@implementation LocalAssets
- (instancetype)init {
    if ((self = [super init])) _running = [NSMutableSet set];
    return self;
}
- (void)webView:(WKWebView *)view stopURLSchemeTask:(id<WKURLSchemeTask>)task {
    [self.running removeObject:task];
}
- (void)webView:(WKWebView *)view startURLSchemeTask:(id<WKURLSchemeTask>)task {
    NSURLRequest *request = task.request;
    NSURL *url = request.URL;
    BOOL head = [request.HTTPMethod isEqual:@"HEAD"];
    NSDictionary *info = core(@{@"op":@"resource", @"url":url.absoluteString,
        @"range":[request valueForHTTPHeaderField:@"Range"] ?: @""});
    if (!info[@"status"] || (!head && ![request.HTTPMethod isEqual:@"GET"])) {
        [task didFailWithError:[NSError errorWithDomain:NSURLErrorDomain
                                      code:NSURLErrorFileDoesNotExist userInfo:nil]];
        return;
    }
    NSInteger status = [info[@"status"] integerValue];
    unsigned long long start = [info[@"start"] unsignedLongLongValue];
    unsigned long long end = [info[@"end"] unsignedLongLongValue];
    NSMutableDictionary *headers = [@{@"Content-Type":info[@"mime"] ?: @"text/plain",
        @"Content-Length":@(end-start).stringValue, @"Accept-Ranges":@"bytes",
        @"X-Content-Type-Options":@"nosniff",@"Cache-Control":@"no-store"} mutableCopy];
    if (status == 206)
        headers[@"Content-Range"] = [NSString stringWithFormat:@"bytes %llu-%llu/%@",start,end-1,info[@"length"]];
    if (status == 416)
        headers[@"Content-Range"] = [NSString stringWithFormat:@"bytes */%@",info[@"length"]];
    if ([info[@"imported"] boolValue]) {
        headers[@"Content-Security-Policy"] = @"default-src 'self' data: blob:; script-src 'self' 'unsafe-inline' blob:; style-src 'self' 'unsafe-inline'; connect-src 'self' blob: data:; object-src 'none'; frame-src 'none'; base-uri 'none'; form-action 'none'; worker-src 'none'";
    }
    NSHTTPURLResponse *response = [[NSHTTPURLResponse alloc] initWithURL:url statusCode:status
        HTTPVersion:@"HTTP/1.1" headerFields:headers];
    [self.running addObject:task];
    [task didReceiveResponse:response];
    if (![self.running containsObject:task]) return;
    if (head || end==start) {
        [self.running removeObject:task];
        [task didFinish];
        return;
    }
    // Keep at most one 128 KiB chunk per request in flight. The stop callback
    // and all WebKit replies run on the main thread, including during seeks.
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED,0), ^{
        @autoreleasepool {
            NSError *err = nil;
            NSFileHandle *input = [NSFileHandle fileHandleForReadingFromURL:
                [NSURL fileURLWithPath:info[@"path"]] error:&err];
            [input seekToOffset:start error:&err];
            unsigned long long left = end - start;
            __block BOOL cancelled = NO;
            while (input && left && !err && !cancelled) {
                @autoreleasepool {
                    NSData *chunk = [input readDataUpToLength:(NSUInteger)MIN(left,131072ULL) error:&err];
                    if (!chunk.length) break;
                    left -= chunk.length;
                    dispatch_sync(dispatch_get_main_queue(), ^{
                        if ([self.running containsObject:task]) [task didReceiveData:chunk];
                        else cancelled = YES;
                    });
                }
            }
            [input closeAndReturnError:nil];
            dispatch_async(dispatch_get_main_queue(), ^{
                if (![self.running containsObject:task]) return;
                [self.running removeObject:task];
                if (err || left) [task didFailWithError:err ?: [NSError errorWithDomain:NSURLErrorDomain
                    code:NSURLErrorCannotDecodeContentData userInfo:nil]];
                else [task didFinish];
            });
        }
    });
}
@end

static NSString *const entry = @"minazuki://app/wallpaper/index.html";
static NSString *const panel = @"minazuki://app/macos/settings.html";
static NSString *const bridge =
 @"(()=>{const listeners=[];window.chrome={webview:{"
  "postMessage:m=>window.webkit.messageHandlers.minazuki.postMessage(m),"
  "addEventListener:(k,f)=>{if(k==='message')listeners.push(f)}"
  "}};window.minazukiReceive=data=>listeners.forEach(f=>f({data}));})();";

static void sendPage(WKWebView *view, NSDictionary *data) {
    [view callAsyncJavaScript:@"window.minazukiReceive(value)" arguments:@{@"value":data}
        inFrame:nil inContentWorld:WKContentWorld.pageWorld completionHandler:nil];
}
