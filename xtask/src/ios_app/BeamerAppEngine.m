// The audio side of a plugin's own app. See BeamerAppEngine.h.

#import "BeamerAppEngine.h"

#include <TargetConditionals.h>

#import "BeamerAppLog.h"

NSErrorDomain const BeamerAppEngineErrorDomain = @"BeamerAppEngine";

static NSError* BeamerAppEngineMakeError(BeamerAppEngineError code, NSString* message) {
    return [NSError errorWithDomain:BeamerAppEngineErrorDomain
                               code:code
                           userInfo:@{NSLocalizedDescriptionKey: message}];
}

@implementation BeamerAppEngine {
    Class _unitClass;
    AudioComponentDescription _description;
    NSString* _name;
    AVAudioUnit* _unit;
    AVAudioEngine* _engine;
    // Whether the app wants the engine to render. It stays set while the
    // system interrupts the audio.
    BOOL _wanted;
    // Counts the starts and stops, so that a start knows when another call
    // overtook it while the audio session was being activated.
    NSUInteger _callCount;
    BOOL _starting;
    // Whether the system holds the audio for something else, a call for
    // example, between the start and the end of an interruption.
    BOOL _interrupted;
    // Counts the interruptions that ended, so that a start that failed
    // knows when one ended while it was on its way.
    NSUInteger _interruptionEndCount;
    // The audio session is activated and deactivated here, in the order
    // of the calls.
    dispatch_queue_t _sessionQueue;
}

- (instancetype)initWithUnitClass:(Class)unitClass
                      description:(AudioComponentDescription)description
                             name:(NSString*)name {
    self = [super init];
    if (self) {
        _unitClass = unitClass;
        _description = description;
        _name = [name copy];
        _outputAudible = YES;
        _sessionQueue = dispatch_queue_create("BeamerAppEngine.session", DISPATCH_QUEUE_SERIAL);
    }
    return self;
}

- (void)dealloc {
    [NSNotificationCenter.defaultCenter removeObserver:self];
}

- (AUAudioUnit*)audioUnit {
    return _unit.AUAudioUnit;
}

- (BOOL)isRunning {
    return _engine != nil && _engine.isRunning;
}

- (BOOL)isStarting {
    return _starting;
}

- (BOOL)needsInput {
    return _description.componentType == kAudioUnitType_Effect
        || _description.componentType == kAudioUnitType_MusicEffect;
}

- (void)loadWithCompletionHandler:(void (^)(NSError* _Nullable))handler {
    AudioComponentInstantiationOptions options = kAudioComponentInstantiation_LoadOutOfProcess;
    if (!_loadsFromExtension) {
        // The class of this process wins over the app's own extension
        // wherever the registry lists that one as well: it has the highest
        // version.
        [AUAudioUnit registerSubclass:_unitClass
               asComponentDescription:_description
                                 name:_name
                              version:UINT32_MAX];
        options = 0;
    }
    BOOL fromExtension = _loadsFromExtension;

    [AVAudioUnit instantiateWithComponentDescription:_description
                                             options:options
                                   completionHandler:^(AVAudioUnit* unit, NSError* error) {
        // The system calls this on a thread of its choice.
        dispatch_async(dispatch_get_main_queue(), ^{
            if (unit == nil) {
                handler(error ?: BeamerAppEngineMakeError(BeamerAppEngineErrorNotLoaded,
                                                          @"The plugin could not be created."));
                return;
            }
            // From the extension the app holds a stand-in of the system for
            // the unit in the other process.
            if (!fromExtension && ![unit.AUAudioUnit isKindOfClass:self->_unitClass]) {
                handler(BeamerAppEngineMakeError(BeamerAppEngineErrorWrongUnit,
                                                 @"The system created another unit than the plugin's own."));
                return;
            }
            self->_unit = unit;
            [self _observe];
            handler(nil);
        });
    }];
}

// Follow what stops the engine from outside.
- (void)_observe {
    NSNotificationCenter* center = NSNotificationCenter.defaultCenter;
#if TARGET_OS_IPHONE
    [center addObserver:self
               selector:@selector(_interrupted:)
                   name:AVAudioSessionInterruptionNotification
                 object:AVAudioSession.sharedInstance];
    [center addObserver:self
               selector:@selector(_routeChanged:)
                   name:AVAudioSessionRouteChangeNotification
                 object:AVAudioSession.sharedInstance];
    [center addObserver:self
               selector:@selector(_startAgain:)
                   name:AVAudioSessionMediaServicesWereResetNotification
                 object:AVAudioSession.sharedInstance];
#else
    (void)center;
#endif
    // Each engine is followed from its start to its stop (see
    // -_startEngineAndReturnError:).
}

#if TARGET_OS_IPHONE

- (void)_interrupted:(NSNotification*)notification {
    NSNumber* type = notification.userInfo[AVAudioSessionInterruptionTypeKey];
    BOOL ended = type.unsignedIntegerValue == AVAudioSessionInterruptionTypeEnded;
    dispatch_async(dispatch_get_main_queue(), ^{
        self->_interrupted = !ended;
        // The plugin starts again after every interruption, whether or
        // not the system says it should resume: the app is in front and
        // shares the audio with the others.
        if (ended) {
            self->_interruptionEndCount++;
            [self _startIfStopped];
        }
    });
}

// A device came or went (headphones, an interface): a start that failed
// for want of one may work now. Other reasons, such as the app's own
// change of category, bring nothing new.
- (void)_routeChanged:(NSNotification*)notification {
    NSNumber* reason = notification.userInfo[AVAudioSessionRouteChangeReasonKey];
    AVAudioSessionRouteChangeReason value = reason.unsignedIntegerValue;
    if (value != AVAudioSessionRouteChangeReasonNewDeviceAvailable
        && value != AVAudioSessionRouteChangeReasonOldDeviceUnavailable) {
        return;
    }
    dispatch_async(dispatch_get_main_queue(), ^{
        [self _startIfStopped];
    });
}

// Choose how the app shares the audio hardware and take it. Activating the
// session can take a while, so this runs off the main thread.
static BOOL BeamerAppEngineSetUpSession(BOOL needsInput, BOOL outputAudible, NSError** outError) {
    AVAudioSession* session = AVAudioSession.sharedInstance;
    BOOL ok;
    if (needsInput) {
        // Another app's audio keeps playing and stays on the speaker: the
        // category alone would move everything to the earpiece.
        AVAudioSessionCategoryOptions options =
            AVAudioSessionCategoryOptionMixWithOthers | AVAudioSessionCategoryOptionDefaultToSpeaker;
        if (outputAudible) {
            // Wireless headphones: this category leaves them out unless
            // asked. The output would then stay on the speaker next to the
            // microphone. Not AirPlay, whose delay of seconds is of no use
            // for hearing a live input.
            options |= AVAudioSessionCategoryOptionAllowBluetoothA2DP;
        }
        // A plugin that is not heard only measures its input: the system
        // then leaves the signal as the microphone gives it.
        AVAudioSessionMode mode = outputAudible ? AVAudioSessionModeDefault : AVAudioSessionModeMeasurement;
        ok = [session setCategory:AVAudioSessionCategoryPlayAndRecord mode:mode options:options error:outError];
    } else {
        ok = [session setCategory:AVAudioSessionCategoryPlayback
                             mode:AVAudioSessionModeDefault
                          options:0
                            error:outError];
    }
    return ok && [session setActive:YES error:outError];
}

#endif

// The system stopped the engine, or the engine itself did because the
// route or its format changed: start from scratch, also when an engine
// runs. The notification comes on a thread of the system's choice.
- (void)_startAgain:(NSNotification*)notification {
    id sender = notification.object;
    dispatch_async(dispatch_get_main_queue(), ^{
        // The app stopped the plugin meanwhile, or this is the late word of
        // an engine that a start has replaced since.
        BOOL fromEngine = [sender isKindOfClass:[AVAudioEngine class]];
        if (!self->_wanted || (fromEngine && sender != self->_engine)) {
            return;
        }
        // An engine also changes its configuration when a call takes the
        // audio. A start would fail then: the end of the interruption
        // starts the plugin.
        if (fromEngine && self->_interrupted) {
            return;
        }
        [self _restart];
    });
}

// What kept the plugin from running may be over (an interruption ended,
// a device came or went): start, unless the plugin runs or is on its way.
// A start the app made in the meantime is left alone. So is an engine the
// change did not stop. Not while the system holds the audio: the start
// would fail. On the main thread.
- (void)_startIfStopped {
    if (!_wanted || _interrupted || _starting || self.isRunning) {
        return;
    }
    [self _restart];
}

// Start by itself and tell the app how it went.
- (void)_restart {
    [self startWithCompletionHandler:^(NSError* error) {
        if (self.restartHandler != nil) {
            self.restartHandler(error);
        }
    }];
}

// How many channels the plugin gives out when it takes `count` in: one or
// two, since those are what the app connects. 0 when it has no such layout.
- (AVAudioChannelCount)_outputChannelsForInputChannels:(AVAudioChannelCount)count {
    NSArray<NSNumber*>* capabilities = self.audioUnit.channelCapabilities;
    // Without a list the plugin takes what its buses are given.
    if (capabilities == nil) {
        return count;
    }
    // Pairs of an input and an output count. A negative one stands for any.
    AVAudioChannelCount other = 0;
    for (NSUInteger i = 0; i + 1 < capabilities.count; i += 2) {
        NSInteger inputs = capabilities[i].integerValue;
        NSInteger outputs = capabilities[i + 1].integerValue;
        if (inputs >= 0 && inputs != (NSInteger)count) {
            continue;
        }
        // As many out as in when the plugin has that layout.
        if (outputs < 0 || outputs == (NSInteger)count) {
            return count;
        }
        if (other == 0 && (outputs == 1 || outputs == 2)) {
            other = (AVAudioChannelCount)outputs;
        }
    }
    return other;
}

- (void)startWithCompletionHandler:(void (^)(NSError* _Nullable))handler {
    if (_unit == nil) {
        handler(BeamerAppEngineMakeError(BeamerAppEngineErrorNotLoaded, @"The plugin is not loaded."));
        return;
    }
    [self _stopEngine];
    _wanted = YES;
    _starting = YES;
    NSUInteger call = ++_callCount;
    NSUInteger interruptionEnds = _interruptionEndCount;
    BOOL needsInput = self.needsInput;
    BOOL outputAudible = _outputAudible;

    dispatch_async(_sessionQueue, ^{
        NSError* sessionError = nil;
#if TARGET_OS_IPHONE
        BeamerAppEngineSetUpSession(needsInput, outputAudible, &sessionError);
#else
        (void)needsInput;
        (void)outputAudible;
#endif
        dispatch_async(dispatch_get_main_queue(), ^{
            // A stop or a newer start came meanwhile: that call has the
            // word now.
            if (call != self->_callCount) {
                return;
            }
            self->_starting = NO;
            NSError* error = sessionError;
            if (error == nil) {
                [self _startEngineAndReturnError:&error];
            }
            if (error != nil) {
                os_log_error(BeamerAppLog(), "The audio engine did not start: %{public}@", error.localizedDescription);
            } else {
                // The audio is the app's again, whatever became of the end
                // of an interruption.
                self->_interrupted = NO;
            }
            handler(error);
            // An interruption ended while this start was failing: its own
            // start was held back by this one, so it is due now.
            if (error != nil && self->_interruptionEndCount != interruptionEnds) {
                [self _startIfStopped];
            }
        });
    });
}

// Build an engine around the unit and start it, with the audio session
// active.
- (BOOL)_startEngineAndReturnError:(NSError**)outError {
    [self _stopEngine];

    // A new engine for every start: its nodes then have the formats of the
    // hardware as it is now. From here -_stopEngine takes it apart again,
    // also when a step below fails.
    AVAudioEngine* engine = [[AVAudioEngine alloc] init];
    _engine = engine;
    // Posted when the route or its format changed: the engine has stopped
    // and its connections hold the old format.
    [NSNotificationCenter.defaultCenter addObserver:self
                                           selector:@selector(_startAgain:)
                                               name:AVAudioEngineConfigurationChangeNotification
                                             object:engine];

    NSError* error = nil;
    // The engine raises an exception when a node refuses a format or the
    // hardware's format went away under it.
    @try {
        [engine attachNode:_unit];
        AVAudioFormat* format = [self _connectInputOf:engine error:&error];
        if (format == nil && error == nil) {
            // No format without a reason must not pass for a start.
            error = BeamerAppEngineMakeError(BeamerAppEngineErrorGraph, @"The plugin's audio format could not be made.");
        }
        if (format != nil) {
            if (_unit.AUAudioUnit.outputBusses.count > 0) {
                [engine connect:_unit to:engine.mainMixerNode format:format];
            }
            // The mixer keeps pulling the plugin at volume zero.
            engine.mainMixerNode.outputVolume = _outputAudible ? 1.0f : 0.0f;

            [engine prepare];
            if (![engine startAndReturnError:&error] && error == nil) {
                error = BeamerAppEngineMakeError(BeamerAppEngineErrorGraph, @"The audio engine did not start.");
            }
        }
    } @catch (NSException* exception) {
        error = BeamerAppEngineMakeError(
            BeamerAppEngineErrorGraph,
            [NSString stringWithFormat:@"The plugin could not be connected: %@", exception.reason]);
    }

    if (error != nil) {
        [self _stopEngine];
        *outError = error;
        return NO;
    }
    return YES;
}

// Connect what the plugin takes in and return the format of its output,
// or nil with an error. An instrument takes nothing in.
- (AVAudioFormat*)_connectInputOf:(AVAudioEngine*)engine error:(NSError**)outError {
    if (!self.needsInput) {
        double sampleRate = [engine.outputNode outputFormatForBus:0].sampleRate;
        return [[AVAudioFormat alloc] initStandardFormatWithSampleRate:sampleRate channels:2];
    }

    AVAudioFormat* inputFormat = [engine.inputNode outputFormatForBus:0];
    if (inputFormat.sampleRate == 0 || inputFormat.channelCount == 0) {
        *outError = BeamerAppEngineMakeError(BeamerAppEngineErrorNoInput, @"There is no audio input.");
        return nil;
    }
    double sampleRate = inputFormat.sampleRate;

    // The microphone as it is, when the plugin has a layout for it. The
    // plugin checks both sides together, so the output gets the count that
    // layout has: a mono microphone is no stereo layout.
    AVAudioChannelCount channels = inputFormat.channelCount;
    AVAudioChannelCount outputs = channels <= 2 ? [self _outputChannelsForInputChannels:channels] : 0;
    if (outputs > 0) {
        [engine connect:engine.inputNode to:_unit format:inputFormat];
        return outputs == channels
            ? inputFormat
            : [[AVAudioFormat alloc] initStandardFormatWithSampleRate:sampleRate channels:outputs];
    }

    // Otherwise through a mixer: an interface with many inputs comes down
    // to stereo, a mono microphone goes up to it for a plugin without a
    // mono layout.
    AVAudioChannelCount wanted = [self _outputChannelsForInputChannels:2] > 0 ? 2 : 1;
    outputs = [self _outputChannelsForInputChannels:wanted];
    if (outputs == 0) {
        *outError = BeamerAppEngineMakeError(
            BeamerAppEngineErrorGraph,
            @"The plugin has no layout with one or two channels in and one or two out.");
        return nil;
    }
    AVAudioFormat* format = [[AVAudioFormat alloc] initStandardFormatWithSampleRate:sampleRate channels:wanted];
    AVAudioMixerNode* mixer = [[AVAudioMixerNode alloc] init];
    [engine attachNode:mixer];
    [engine connect:engine.inputNode to:mixer format:inputFormat];
    [engine connect:mixer to:_unit format:format];
    return outputs == wanted
        ? format
        : [[AVAudioFormat alloc] initStandardFormatWithSampleRate:sampleRate channels:outputs];
}

- (void)stop {
    _wanted = NO;
    _starting = NO;
    // The session is given up below. Whether the audio is free shows at
    // the next start, also when the end of an interruption never came.
    _interrupted = NO;
    // A start on its way gives up when it sees this.
    ++_callCount;
    [self _stopEngine];
#if TARGET_OS_IPHONE
    // Tell the apps this one interrupted that they may go on. After the
    // activation of a start that is still on its way.
    dispatch_async(_sessionQueue, ^{
        [AVAudioSession.sharedInstance setActive:NO
                                     withOptions:AVAudioSessionSetActiveOptionNotifyOthersOnDeactivation
                                           error:NULL];
    });
#endif
}

- (void)_stopEngine {
    if (_engine == nil) {
        return;
    }
    [NSNotificationCenter.defaultCenter removeObserver:self
                                                  name:AVAudioEngineConfigurationChangeNotification
                                                object:_engine];
    [_engine stop];
    // The unit goes to the next engine.
    if (_unit.engine == _engine) {
        [_engine detachNode:_unit];
    }
    _engine = nil;
}

- (void)saveStateToURL:(NSURL*)url {
    NSDictionary<NSString*, id>* state = self.audioUnit.fullState;
    if (state == nil) {
        return;
    }
    NSError* error = nil;
    NSData* data = [NSPropertyListSerialization dataWithPropertyList:state
                                                              format:NSPropertyListBinaryFormat_v1_0
                                                             options:0
                                                               error:&error];
    if (data == nil || ![data writeToURL:url options:NSDataWritingAtomic error:&error]) {
        os_log_error(BeamerAppLog(), "The plugin's state was not saved: %{public}@", error.localizedDescription);
    }
}

- (void)restoreStateFromURL:(NSURL*)url {
    NSData* data = [NSData dataWithContentsOfURL:url];
    if (data == nil) {
        // The first launch.
        return;
    }
    NSError* error = nil;
    id state = [NSPropertyListSerialization propertyListWithData:data options:0 format:NULL error:&error];
    if (![state isKindOfClass:[NSDictionary class]]) {
        os_log_error(BeamerAppLog(), "The plugin's saved state was not read: %{public}@", error.localizedDescription);
        return;
    }
    self.audioUnit.fullState = state;
}

@end
