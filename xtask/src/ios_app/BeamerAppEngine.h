// The audio side of a plugin's own app: the plugin's Audio Unit in the app's
// process, in an audio engine between the microphone and the output.
//
// AVFoundation only, no UIKit: the app's windows and views are in
// BeamerApp.m.

#import <AVFoundation/AVFoundation.h>
#import <AudioToolbox/AudioToolbox.h>

NS_ASSUME_NONNULL_BEGIN

// The domain of the errors the engine makes itself.
extern NSErrorDomain const BeamerAppEngineErrorDomain;

typedef NS_ERROR_ENUM(BeamerAppEngineErrorDomain, BeamerAppEngineError) {
    // The created unit is not the plugin's own class.
    BeamerAppEngineErrorWrongUnit = 1,
    // The unit is not there: it could not be created, or a start came
    // before it was loaded.
    BeamerAppEngineErrorNotLoaded = 4,
    // The system has no audio input to offer, or none this app may use.
    BeamerAppEngineErrorNoInput = 2,
    // The audio engine refused the connections.
    BeamerAppEngineErrorGraph = 3,
};

@interface BeamerAppEngine : NSObject

// `unitClass` is the plugin's AUAudioUnit subclass, `description` the
// component it registers as and `name` its name.
- (instancetype)initWithUnitClass:(Class)unitClass
                      description:(AudioComponentDescription)description
                             name:(NSString*)name NS_DESIGNATED_INITIALIZER;
- (instancetype)init NS_UNAVAILABLE;

// The plugin's unit, once -loadWithCompletionHandler: succeeded.
@property (nonatomic, readonly, nullable) AUAudioUnit* audioUnit;

// Whether the plugin takes audio in: an effect does, an instrument does not.
@property (nonatomic, readonly) BOOL needsInput;

// Whether the plugin's output is heard. Off, the plugin still renders: its
// output ends in a mixer at volume zero. Set before
// -startWithCompletionHandler:.
@property (nonatomic) BOOL outputAudible;

// Whether the engine renders right now. Not after an interruption or a
// route change stopped it, until it started again.
@property (nonatomic, readonly, getter=isRunning) BOOL running;

// Whether a start is on its way: asked for and not yet answered.
@property (nonatomic, readonly, getter=isStarting) BOOL starting;

// Load the unit from the app's own extension instead, in the extension's
// process, as a host does. For checking the extension while developing:
// the app then shows the editor a host would get. Set before
// -loadWithCompletionHandler:.
@property (nonatomic) BOOL loadsFromExtension;

// Called on the main thread after the engine had to start again by itself
// (the route changed, an interruption ended): without an error when it
// runs again, with one when it could not start.
@property (nonatomic, copy, nullable) void (^restartHandler)(NSError* _Nullable error);

// Create the unit: in this process, or in the extension's with
// `loadsFromExtension`. The handler runs on the main thread.
- (void)loadWithCompletionHandler:(void (^)(NSError* _Nullable error))handler;

// Set up the audio session, connect the unit and start rendering. Starts
// again from scratch when it runs already, which interrupts the audio.
// The audio session is activated off the main thread, where the system
// may take its time. The handler runs on the main thread, with an error
// when the plugin does not render. It does not run for a start that a
// stop or a newer start overtook.
- (void)startWithCompletionHandler:(void (^)(NSError* _Nullable error))handler;

// Stop rendering. The unit keeps its state. Call on the main thread, as
// the start.
- (void)stop;

// Write the unit's state to a file, to read it at the next launch.
- (void)saveStateToURL:(NSURL*)url;

// Give the unit the state of a file -saveStateToURL: wrote, if there is one.
- (void)restoreStateFromURL:(NSURL*)url;

@end

NS_ASSUME_NONNULL_END
