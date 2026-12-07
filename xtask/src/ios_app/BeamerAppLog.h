// The log of a plugin's own app: the plugin's subsystem in the system log,
// under the category "app", next to what the plugin itself logs there.

#pragma once

#include <os/log.h>

#import "BeamerAppConfig.h"

static inline os_log_t BeamerAppLog(void) {
    static os_log_t log;
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        log = os_log_create(BEAMER_APP_LOG_SUBSYSTEM, "app");
    });
    return log;
}
