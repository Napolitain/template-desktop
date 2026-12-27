#import "Settings.h"

rust::Box<core::Settings> LoadSettings(NSUserDefaults *defaults) {
    auto settings = core::default_settings();
    id value = [defaults objectForKey:text(core::automatic_updates_key())];
    if (value)
        settings->set_automatic_updates([value isEqual:@YES]);
    return settings;
}

bool SaveAutomaticUpdates(NSUserDefaults *defaults, bool enabled) {
    NSString *key = text(core::automatic_updates_key());
    if ([defaults objectIsForcedForKey:key])
        return false;
    [defaults setBool:enabled forKey:key];
    return [defaults boolForKey:key] == enabled;
}
