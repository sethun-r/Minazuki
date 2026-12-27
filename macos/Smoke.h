// The --self-test launch always has an isolated library, no desktop mouse
// observer and a nonpersistent WebKit data store.
- (void)failTest:(NSString *)message {
    NSLog(@"MAC TEST FAILED. %@. UI ready %d, desktop ready %d, painted %d, notice %@",
          message,self.uiReady,self.sceneReady,self.painted,self.notice);
    [NSFileManager.defaultManager removeItemAtPath:self.root error:nil];
    exit(1);
}
- (void)check:(WKWebView *)view script:(NSString *)js then:(void (^)(void))next {
    [view evaluateJavaScript:js completionHandler:^(id result,NSError *err){
        if (err || ![result boolValue]) [self failTest:err.localizedDescription ?: js];
        else next();
    }];
}
- (void)later:(double)seconds perform:(void (^)(void))action {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW,(int64_t)(seconds*NSEC_PER_SEC)),dispatch_get_main_queue(),action);
}
- (void)testImport {
    NSString *file=[self.root stringByAppendingPathComponent:@"Smoke.web"];
    NSString *source=@"<!doctype html><body><button>Test</button><script>parent.postMessage('import-loaded','*');</script>";
    [source writeToFile:file atomically:YES encoding:NSUTF8StringEncoding error:nil];
    [self check:self.scene script:@"window.addEventListener('message',e=>{if(e.data==='import-loaded')window.loaded=true});true" then:^{
        NSDictionary *check=core(@{@"op":@"importFile",@"root":self.root,@"source":file});
        NSString *library=[self.root stringByAppendingPathComponent:@"Wallpapers"];
        if ([check[@"review"] length]!=64 || check[@"paper"] ||
            [NSFileManager.defaultManager contentsOfDirectoryAtPath:library error:nil].count)
            [self failTest:@"Web import did not wait for consent"];
        NSLog(@"MAC PASS. Web import produced no files before consent.");
        [self importFile:file approval:check[@"review"]];
        [self later:2.5 perform:^{
            [self check:self.scene script:@"window.loaded===true && document.querySelector('iframe')?.style.pointerEvents==='auto'" then:^{
                NSString *edit=@"document.querySelector('[data-tab=art]').click();"
                  "document.querySelector('#mouseInteraction').click();"
                  "(()=>{const slider=document.getElementById('contrast');slider.value=127;"
                  "slider.dispatchEvent(new Event('input'));return document.getElementById('liveName').textContent==='Smoke'"
                  "&&document.getElementById('sliders').hidden&&!!document.querySelector('#art #mouseInteraction')})()";
                [self check:self.ui script:edit then:^{
                    [self later:1 perform:^{
                        [self check:self.scene script:@"document.querySelector('iframe')?.style.pointerEvents==='none'&&document.querySelector('.mediaLayer').style.filter.includes('contrast(1.27)')" then:^{
                            NSLog(@"MAC PASS. Real WebKit import and mouse interaction switch.");
                            [self.settings close];
                            if(self.ui || self.settings) [self failTest:@"Settings remained open"];
                            [self show:nil];
                            [self later:2 perform:^{
                                if(!self.uiReady || !self.settings.visible)[self failTest:@"Could not reopen settings"];
                                [self check:self.ui script:@"document.querySelector('[data-tab=art]').click();document.getElementById('contrast').value==='127'&&!document.getElementById('mouseInteraction').checked" then:^{
                                    NSLog(@"MAC PASS. Live appearance reached the desktop and survived reopening settings.");
                                    [NSApp terminate:nil];
                                }];
                            }];
                        }];
                    }];
                }];
            }];
        }];
    }];
}
- (void)testColor {
    NSString *pixels=@"(()=>{const c=document.querySelector('canvas'),gl=c.getContext('webgl2');"
      "let a;if(gl){a=new Uint8Array(c.width*c.height*4);gl.readPixels(0,0,c.width,c.height,gl.RGBA,gl.UNSIGNED_BYTE,a)}"
      "else a=c.getContext('2d').getImageData(0,0,c.width,c.height).data;let r=0,lit=0;"
      "for(let i=0;i<a.length;i+=4){if(a[i]>9)lit++;if(a[i]>2*a[i+1]+10)r++}"
      "return lit<300?'empty':r>300?'red':'mono'})()";
    [self.scene evaluateJavaScript:pixels completionHandler:^(id color,NSError *err){
        if(![color isEqual:@"mono"])[self failTest:[NSString stringWithFormat:@"First frame %@ %@",color,err]];
        NSPoint p=NSMakePoint(20,30);
        [self pointer:@"down" at:p time:1 eligible:YES];
        [self pointer:@"up" at:p time:1.1 eligible:YES];
        [self later:4.6 perform:^{
            [self.scene evaluateJavaScript:pixels completionHandler:^(id second,NSError *e){
                if(![second isEqual:@"red"])[self failTest:[NSString stringWithFormat:@"Red frame %@ %@",second,e]];
                [self pointer:@"down" at:p time:8 eligible:YES];
                [self pointer:@"up" at:p time:8.1 eligible:YES];
                [self later:3.6 perform:^{
                    [self.scene evaluateJavaScript:pixels completionHandler:^(id third,NSError *error){
                        if(![third isEqual:@"mono"])[self failTest:[NSString stringWithFormat:@"Return frame %@ %@",third,error]];
                        NSLog(@"MAC PASS. Desktop click controller turned the rendered pixels monochrome, red and back.");
                        [self testImport];
                    }];
                }];
            }];
        }];
    }];
}
- (void)awaitPages {
    if (!self.uiReady || !self.sceneReady || !self.painted) {
        [self later:0.25 perform:^{[self awaitPages];}];
        return;
    }
    [self check:self.ui script:@"document.querySelectorAll('#sliders input').length===11 && document.querySelector('#clicks').checked && !/Power sync|Laptop brand|Windows/.test(document.body.innerText)" then:^{
        NSLog(@"MAC PASS. Settings, appearance controls and desktop launched without power controls.");
        [self testColor];
    }];
}
- (void)runTests {
    if (!self.wall.ignoresMouseEvents || !desktopLayer(self.wall.level) || desktopLayer(NSNormalWindowLevel))
        [self failTest:@"Desktop layer or passive window policy"];
    [self later:55 perform:^{[self failTest:@"Timeout waiting for WebKit"];}];
    [self later:2 perform:^{[self awaitPages];}];
}
