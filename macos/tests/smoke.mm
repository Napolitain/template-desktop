// Runs the real app against the real window server. It supplies only a clock
// offset and the notifications macOS sends when the screen locks.
#import "AppDelegate.h"
#import "ReleaseUpdater.h"

@interface AppDelegate (Tested)
- (uint64_t)clockMilliseconds;
- (void)update;
- (void)lockChanged:(NSNotification *)note;
- (void)workspaceChanged:(NSNotification *)note;
@end

@interface SmokeApp : AppDelegate
@property(nonatomic) uint64_t clockOffset;
@end

static void require(BOOL condition, NSString *message) {
    if (!condition) {
        fprintf(stderr, "FAIL: %s\n", message.UTF8String);
        exit(1);
    }
}
static NSView *find(NSView *root, Class type) {
    if ([root isMemberOfClass:type])
        return root;
    for (NSView *child in root.subviews)
        if (NSView *found = find(child, type))
            return found;
    return nil;
}

@implementation SmokeApp
- (uint64_t)clockMilliseconds {
    return [super clockMilliseconds] + self.clockOffset;
}
- (NSString *)status {
    return ((NSTextField *)find(self.window.contentView, NSTextField.class))
        .stringValue;
}
- (void)shows:(NSString *)expected {
    require([self.status isEqual:expected],
            [NSString stringWithFormat:@"the window shows “%@”, not “%@”",
                                       self.status, expected]);
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
    [super applicationDidFinishLaunching:note];
    auto post = ^(NSString *name) {
      NSNotification *event = [NSNotification notificationWithName:name
                                                            object:nil];
      if ([name hasPrefix:@"com.apple."])
          [self lockChanged:event];
      else
          [self workspaceChanged:event];
    };
    NSArray *absences = @[
        @[ @"com.apple.screenIsLocked", @"com.apple.screenIsUnlocked" ],
        @[ NSWorkspaceWillSleepNotification, NSWorkspaceDidWakeNotification ],
        @[
            NSWorkspaceScreensDidSleepNotification,
            NSWorkspaceScreensDidWakeNotification
        ],
        @[
            NSWorkspaceSessionDidResignActiveNotification,
            NSWorkspaceSessionDidBecomeActiveNotification
        ]
    ];
    // Start from a present user even if this session is locked.
    for (NSArray *absence in absences)
        post(absence[1]);

    require(self.window.isVisible, @"launch opens the window");
    [self shows:@"Ready"];

    NSButton *button =
        (NSButton *)find(self.window.contentView, NSButton.class);
    require([button.title isEqual:@"Start"], @"the button offers Start");
    [button performClick:nil];
    [self shows:@"Running · 0 min"];
    require([button.title isEqual:@"Pause"], @"the button offers Pause");

    self.clockOffset += 5 * 60'000;
    for (NSArray *absence in absences) {
        post(absence[0]);
        self.clockOffset += 60 * 60'000;
        [self update];
        [self shows:@"Waiting for your return · 5 min"];
        post(absence[1]);
        [self shows:@"Running · 5 min"];
    }

    [self.window performClose:nil];
    require(!self.window.isVisible, @"closing hides the window");
    require(![self applicationShouldHandleReopen:NSApp hasVisibleWindows:NO] &&
                self.window.isVisible,
            @"opening the app again shows the window");
    [self toggle:nil];
    [self shows:@"Paused · 5 min"];
    [self reset:nil];
    [self shows:@"Ready"];

    // The text must also change by itself, on a real timer.
    [self toggle:nil];
    self.clockOffset += 59'500;
    [self update];
    [self shows:@"Running · 0 min"];
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC),
                   dispatch_get_main_queue(), ^{
                     [self shows:@"Running · 1 min"];
                     puts("PASS: launch, window, Start and Pause, lock, sleep, "
                          "display and session changes, reopening, Reset and a "
                          "timed change.");
                     [NSApp terminate:nil];
                   });
}
@end

// Drives the updater through its menu item. macos/tests/release-update supplies
// a disposable bundle and a download that fails once.
@interface UpdateApp : NSObject <NSApplicationDelegate>
@end
@implementation UpdateApp {
    NSMenu *_menu;
    ReleaseUpdater *_updater;
}
- (void)after:(NSString *)pending
       expect:(NSString *)title
         then:(dispatch_block_t)next {
    if ([_menu.itemArray.firstObject.title isEqual:pending]) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC / 20),
                       dispatch_get_main_queue(), ^{
                         [self after:pending expect:title then:next];
                       });
        return;
    }
    require([_menu.itemArray.firstObject.title isEqual:title],
            [NSString stringWithFormat:@"the menu offers “%@”, not “%@”",
                                       _menu.itemArray.firstObject.title,
                                       title]);
    next();
}
- (void)applicationDidFinishLaunching:(NSNotification *)note {
    NSString *checking = @"Checking for Updates…";
    _menu = [NSMenu new];
    _menu.autoenablesItems = NO;
    _updater = [[ReleaseUpdater alloc] initWithMenu:_menu];
    require([_menu.itemArray.firstObject.title isEqual:checking],
            @"launch checks for updates");
    [self after:checking
         expect:@"Update Unavailable · Retry"
           then:^{
             [self->_menu performActionForItemAtIndex:0];
             [self after:checking
                  expect:@"Restart to Finish Update"
                    then:^{
                      puts("PASS: a failed check, a retry and a restart from "
                           "the menu.");
                      fflush(stdout);
                      // Opens the new version and quits this one.
                      [self->_menu performActionForItemAtIndex:0];
                    }];
           }];
}
@end

int main() {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        [app setActivationPolicy:NSApplicationActivationPolicyAccessory];
        __attribute__((objc_precise_lifetime)) id<NSApplicationDelegate>
            delegate = getenv("APP_TEST_UPDATER") ? [[UpdateApp alloc] init]
                                                  : [[SmokeApp alloc] init];
        app.delegate = delegate;
        [app run];
    }
    return 0;
}
