#pragma once

#include "app-bridge/src/lib.rs.h"
#import <Foundation/Foundation.h>

inline NSString *text(const rust::String &value) {
    return [[NSString alloc] initWithBytes:value.data()
                                    length:value.size()
                                  encoding:NSUTF8StringEncoding];
}

rust::Box<core::Settings> LoadSettings(NSUserDefaults *defaults);
bool SaveAutomaticUpdates(NSUserDefaults *defaults, bool enabled);
