// The view type of an editor for the AUv3 wrapper and extension.
//
// Included by auv3_wrapper.m and auv3_extension_editor.m. An editor is an
// AppKit view on macOS and a UIKit view on iOS. The view controller has a
// name for both from the system: AUViewControllerBase.

#pragma once

#include <TargetConditionals.h>

#if TARGET_OS_IPHONE
#import <UIKit/UIKit.h>
@compatibility_alias BeamerAuView UIView;
#else
#import <Cocoa/Cocoa.h>
@compatibility_alias BeamerAuView NSView;
#endif
