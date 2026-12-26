#import <AppKit/AppKit.h>

@interface AppDelegate : NSObject <NSApplicationDelegate, NSMenuDelegate>
@property(nonatomic, readonly) NSWindow *window;
- (void)toggle:(id)sender;
- (void)reset:(id)sender;
- (void)showWindow:(id)sender;
@end
