#import "AppDelegate.h"
#import "ReleaseUpdater.h"
#include "app-bridge/src/lib.rs.h"
#include <optional>

static NSString *text(const rust::String &value) {
    return [[NSString alloc] initWithBytes:value.data()
                                    length:value.size()
                                  encoding:NSUTF8StringEncoding];
}

@implementation AppDelegate {
    std::optional<rust::Box<core::Timer>> _timer;
    NSStatusItem *_item;
    ReleaseUpdater *_updater;
    NSMenuItem *_status;
    NSMenuItem *_toggle;
    NSTextField *_label;
    NSButton *_button;
    NSTimer *_wake;
    BOOL _sleeping, _screenOff, _locked, _sessionAway;
}

// Unlike the wall clock, uptime never jumps. It stops while the Mac sleeps.
- (uint64_t)clockMilliseconds {
    return (uint64_t)(NSProcessInfo.processInfo.systemUptime * 1000);
}

- (void)applicationDidFinishLaunching:(NSNotification *)note {
    _timer.emplace(core::new_timer());
    NSString *name = NSBundle.mainBundle.infoDictionary[@"CFBundleName"];
    [self addKeyboardShortcuts];
    [self addStatusItem:name];
    [self createWindow:name];
    [self observeSession];
    [self update];
    [_window makeKeyAndOrderFront:nil];
}

// A menu-bar app shows no main menu, but AppKit still reads its shortcuts.
- (void)addKeyboardShortcuts {
    NSMenu *main = [NSMenu new];
    NSMenu *app = [NSMenu new];
    [app addItemWithTitle:@"Close Window"
                   action:@selector(performClose:)
            keyEquivalent:@"w"];
    [app addItemWithTitle:@"Quit"
                   action:@selector(terminate:)
            keyEquivalent:@"q"];
    [main addItemWithTitle:@"" action:nil keyEquivalent:@""].submenu = app;
    NSApp.mainMenu = main;
}

- (void)addStatusItem:(NSString *)name {
    _item = [NSStatusBar.systemStatusBar
        statusItemWithLength:NSSquareStatusItemLength];
    _item.button.image = [NSImage imageWithSystemSymbolName:@"timer"
                                   accessibilityDescription:name];
    _item.button.toolTip = name;
    NSMenu *menu = [[NSMenu alloc] initWithTitle:name];
    menu.delegate = self;
    menu.autoenablesItems = NO;
    _status = [menu addItemWithTitle:@"" action:nil keyEquivalent:@""];
    _status.enabled = NO;
    [menu addItem:NSMenuItem.separatorItem];
    [menu addItemWithTitle:[@"Open " stringByAppendingString:name]
                    action:@selector(showWindow:)
             keyEquivalent:@""]
        .target = self;
    _toggle = [menu addItemWithTitle:@""
                              action:@selector(toggle:)
                       keyEquivalent:@""];
    _toggle.target = self;
    [menu addItemWithTitle:@"Reset" action:@selector(reset:) keyEquivalent:@""]
        .target = self;
    [menu addItem:NSMenuItem.separatorItem];
    if ([NSBundle.mainBundle.infoDictionary[@"AppReleaseBuild"] boolValue])
        _updater = [[ReleaseUpdater alloc] initWithMenu:menu];
    [menu addItemWithTitle:[@"Quit " stringByAppendingString:name]
                    action:@selector(terminate:)
             keyEquivalent:@"q"]
        .target = NSApp;
    _item.menu = menu;
}

- (void)createWindow:(NSString *)name {
    _window = [[NSWindow alloc]
        initWithContentRect:NSMakeRect(0, 0, 360, 180)
                  styleMask:NSWindowStyleMaskTitled | NSWindowStyleMaskClosable
                    backing:NSBackingStoreBuffered
                      defer:YES];
    _window.title = name;
    _window.releasedWhenClosed = NO;
    _label = [NSTextField labelWithString:@""];
    _label.font = [NSFont preferredFontForTextStyle:NSFontTextStyleTitle1
                                            options:@{}];
    _button = [NSButton buttonWithTitle:@""
                                 target:self
                                 action:@selector(toggle:)];
    _button.keyEquivalent = @"\r";
    NSStackView *stack = [NSStackView stackViewWithViews:@[ _label, _button ]];
    stack.orientation = NSUserInterfaceLayoutOrientationVertical;
    stack.spacing = 16;
    stack.translatesAutoresizingMaskIntoConstraints = NO;
    NSView *content = _window.contentView;
    [content addSubview:stack];
    [NSLayoutConstraint activateConstraints:@[
        [stack.centerXAnchor constraintEqualToAnchor:content.centerXAnchor],
        [stack.centerYAnchor constraintEqualToAnchor:content.centerYAnchor]
    ]];
    [_window center];
}

- (void)observeSession {
    auto workspace = NSWorkspace.sharedWorkspace.notificationCenter;
    for (NSString *name in @[
             NSWorkspaceWillSleepNotification, NSWorkspaceDidWakeNotification,
             NSWorkspaceSessionDidResignActiveNotification,
             NSWorkspaceSessionDidBecomeActiveNotification,
             NSWorkspaceScreensDidSleepNotification,
             NSWorkspaceScreensDidWakeNotification
         ]) {
        [workspace addObserver:self
                      selector:@selector(workspaceChanged:)
                          name:name
                        object:nil];
    }
    for (NSString *name in
         @[ @"com.apple.screenIsLocked", @"com.apple.screenIsUnlocked" ]) {
        [NSDistributedNotificationCenter.defaultCenter
                   addObserver:self
                      selector:@selector(lockChanged:)
                          name:name
                        object:nil
            suspensionBehavior:
                NSNotificationSuspensionBehaviorDeliverImmediately];
    }
    NSDictionary *session = CFBridgingRelease(CGSessionCopyCurrentDictionary());
    _locked = [session[@"CGSSessionScreenIsLocked"] boolValue];
    _sessionAway =
        ![session[(__bridge NSString *)kCGSessionOnConsoleKey] boolValue];
}

- (void)workspaceChanged:(NSNotification *)note {
    NSString *name = note.name;
    if ([name isEqual:NSWorkspaceWillSleepNotification])
        _sleeping = YES;
    else if ([name isEqual:NSWorkspaceDidWakeNotification])
        _sleeping = NO;
    else if ([name isEqual:NSWorkspaceScreensDidSleepNotification])
        _screenOff = YES;
    else if ([name isEqual:NSWorkspaceScreensDidWakeNotification])
        _screenOff = NO;
    else
        _sessionAway =
            [name isEqual:NSWorkspaceSessionDidResignActiveNotification];
    [self update];
}
- (void)lockChanged:(NSNotification *)note {
    _locked = [note.name isEqual:@"com.apple.screenIsLocked"];
    [self update];
}
- (BOOL)present {
    return !_sleeping && !_screenOff && !_locked && !_sessionAway;
}

// Tell the core what is happening now, then wake again when its text changes.
- (void)update {
    auto &timer = **_timer;
    timer.set_present(self.clockMilliseconds, self.present);
    [_wake invalidate];
    _wake = nil;
    if (uint64_t delay = timer.next_change(self.clockMilliseconds)) {
        __weak AppDelegate *weakSelf = self;
        _wake = [NSTimer timerWithTimeInterval:(double)delay / 1000
                                       repeats:NO
                                         block:^(NSTimer *) {
                                           [weakSelf update];
                                         }];
        [NSRunLoop.mainRunLoop addTimer:_wake forMode:NSRunLoopCommonModes];
    }
    [self refresh];
}
- (void)refresh {
    auto &timer = **_timer;
    NSString *status = text(timer.status(self.clockMilliseconds));
    NSString *action = text(timer.action());
    _status.title = status;
    _toggle.title = action;
    _label.stringValue = status;
    _button.title = action;
}
- (void)menuWillOpen:(NSMenu *)menu {
    [self refresh];
}

- (void)toggle:(id)sender {
    (*_timer)->toggle(self.clockMilliseconds);
    [self update];
}
- (void)reset:(id)sender {
    (*_timer)->reset();
    [self update];
}
- (void)showWindow:(id)sender {
    [NSApp activateIgnoringOtherApps:YES];
    [_window makeKeyAndOrderFront:nil];
}
// Opening the app again brings its window back.
- (BOOL)applicationShouldHandleReopen:(NSApplication *)app
                    hasVisibleWindows:(BOOL)visible {
    [self showWindow:nil];
    return NO;
}
- (BOOL)applicationSupportsSecureRestorableState:(NSApplication *)app {
    return YES;
}

- (void)applicationWillTerminate:(NSNotification *)note {
    [_wake invalidate];
    [NSDistributedNotificationCenter.defaultCenter removeObserver:self];
    [NSWorkspace.sharedWorkspace.notificationCenter removeObserver:self];
}
@end
