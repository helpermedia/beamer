// A plugin's own app on iOS: the editor of the plugin as its one screen,
// the plugin itself between the microphone and the output.
//
// The app carries the plugin's Audio Unit extension for hosts, but does
// not load it (unless a launch argument for development asks for that): it
// links the plugin's framework and creates the unit in its own process (see
// BeamerAppEngine.m). xtask generates BeamerAppConfig.h with
// what this plugin is called and how it is registered.

#import <AVFoundation/AVFoundation.h>
#import <CoreAudioKit/CoreAudioKit.h>
#import <UIKit/UIKit.h>
#import "BeamerAppConfig.h"
#import "BeamerAppEngine.h"
#import "BeamerAppLog.h"

// =============================================================================
// MARK: - The screen
// =============================================================================

// The app's one view controller. It shows the plugin's editor inside the
// safe area, or a message when the plugin cannot run.
@interface BeamerAppViewController : UIViewController
// The scene is in front: the plugin runs.
- (void)sceneBecameActive;
// The scene left the screen: the plugin stops and its state is saved.
- (void)sceneEnteredBackground;
@end

@implementation BeamerAppViewController {
    BeamerAppEngine* _engine;
    // Whether the unit is created and its saved state read.
    BOOL _loaded;
    // Whether the scene is in front.
    BOOL _active;
    UIViewController* _editor;
    UILabel* _message;
    UIButton* _settingsButton;
}

- (void)viewDidLoad {
    [super viewDidLoad];
    // The color of the editor, so that the areas around it (the notch, the
    // home indicator) belong to it.
    self.view.backgroundColor = [UIColor colorWithRed:BEAMER_APP_BACKGROUND_RED / 255.0
                                                green:BEAMER_APP_BACKGROUND_GREEN / 255.0
                                                 blue:BEAMER_APP_BACKGROUND_BLUE / 255.0
                                                alpha:1.0];

    Class unitClass = NSClassFromString(BEAMER_APP_UNIT_CLASS);
    if (unitClass == Nil) {
        [self _showMessage:@"The plugin is missing from the app." offerSettings:NO];
        return;
    }
    AudioComponentDescription description = {
        .componentType = BEAMER_APP_COMPONENT_TYPE,
        .componentSubType = BEAMER_APP_COMPONENT_SUBTYPE,
        .componentManufacturer = BEAMER_APP_COMPONENT_MANUFACTURER,
    };
    _engine = [[BeamerAppEngine alloc] initWithUnitClass:unitClass description:description name:BEAMER_APP_NAME];
    _engine.outputAudible = BEAMER_APP_OUTPUT_AUDIBLE;
    // A launch argument for development: `-BeamerAppLoadsFromExtension YES`.
    _engine.loadsFromExtension = [NSUserDefaults.standardUserDefaults boolForKey:@"BeamerAppLoadsFromExtension"];

    __weak typeof(self) weakSelf = self;
    _engine.restartHandler = ^(NSError* error) {
        if (error == nil) {
            [weakSelf _hideMessage];
        } else {
            [weakSelf _showMessage:error.localizedDescription offerSettings:NO];
        }
    };
    [_engine loadWithCompletionHandler:^(NSError* error) {
        [weakSelf _engineLoaded:error];
    }];
}

// Light text in the status bar over a dark editor, dark text over a light one.
- (UIStatusBarStyle)preferredStatusBarStyle {
    double luminance = 0.2126 * BEAMER_APP_BACKGROUND_RED + 0.7152 * BEAMER_APP_BACKGROUND_GREEN
        + 0.0722 * BEAMER_APP_BACKGROUND_BLUE;
    return luminance < 128.0 ? UIStatusBarStyleLightContent : UIStatusBarStyleDarkContent;
}

- (void)_engineLoaded:(NSError*)error {
    if (error != nil) {
        os_log_error(BeamerAppLog(), "The plugin did not load: %{public}@", error.localizedDescription);
        [self _showMessage:error.localizedDescription offerSettings:NO];
        return;
    }
    [_engine restoreStateFromURL:[self _stateURL]];
    _loaded = YES;

    __weak typeof(self) weakSelf = self;
    [_engine.audioUnit requestViewControllerWithCompletionHandler:^(AUViewControllerBase* editor) {
        dispatch_async(dispatch_get_main_queue(), ^{
            [weakSelf _showEditor:editor];
        });
    }];
    [self _startIfReady];
}

// Put the plugin's editor on the screen, inside the safe area. A plugin
// without an editor leaves the screen in its color.
- (void)_showEditor:(UIViewController*)editor {
    if (editor == nil) {
        return;
    }
    _editor = editor;
    [self addChildViewController:editor];
    UIView* editorView = editor.view;
    editorView.translatesAutoresizingMaskIntoConstraints = NO;
    // Under a message, should one show already.
    [self.view insertSubview:editorView atIndex:0];
    UILayoutGuide* safeArea = self.view.safeAreaLayoutGuide;
    [NSLayoutConstraint activateConstraints:@[
        [editorView.topAnchor constraintEqualToAnchor:safeArea.topAnchor],
        [editorView.bottomAnchor constraintEqualToAnchor:safeArea.bottomAnchor],
        [editorView.leadingAnchor constraintEqualToAnchor:safeArea.leadingAnchor],
        [editorView.trailingAnchor constraintEqualToAnchor:safeArea.trailingAnchor],
    ]];
    [editor didMoveToParentViewController:self];
}

- (void)sceneBecameActive {
    _active = YES;
    // The system lets the screen sleep again by itself once another app
    // is in front.
    UIApplication.sharedApplication.idleTimerDisabled = BEAMER_APP_KEEPS_SCREEN_ON;
    [self _startIfReady];
}

- (void)sceneEnteredBackground {
    _active = NO;
    UIApplication.sharedApplication.idleTimerDisabled = NO;
    if (!_loaded) {
        return;
    }
    [_engine saveStateToURL:[self _stateURL]];
    [_engine stop];
}

// Start the plugin once it is loaded and the scene is in front. A plugin
// with an audio input asks for the microphone first.
- (void)_startIfReady {
    if (!_loaded || !_active) {
        return;
    }
    // A scene also becomes active without having been away, after Control
    // Center or an alert of the system. A start would interrupt the audio.
    if (_engine.isRunning || _engine.isStarting) {
        return;
    }
    if (!_engine.needsInput) {
        [self _start];
        return;
    }
    switch (AVAudioApplication.sharedInstance.recordPermission) {
        case AVAudioApplicationRecordPermissionGranted:
            [self _start];
            break;
        case AVAudioApplicationRecordPermissionDenied:
            [self _showMessage:[NSString stringWithFormat:@"%@ needs the microphone. Allow it in Settings.",
                                                         BEAMER_APP_NAME]
                 offerSettings:YES];
            break;
        default: {
            __weak typeof(self) weakSelf = self;
            [AVAudioApplication requestRecordPermissionWithCompletionHandler:^(BOOL granted) {
                (void)granted;
                // The system calls this on a thread of its choice. The
                // answer is read again there.
                dispatch_async(dispatch_get_main_queue(), ^{
                    [weakSelf _startIfReady];
                });
            }];
            break;
        }
    }
}

- (void)_start {
    __weak typeof(self) weakSelf = self;
    [_engine startWithCompletionHandler:^(NSError* error) {
        if (error == nil) {
            [weakSelf _hideMessage];
        } else {
            [weakSelf _showMessage:error.localizedDescription offerSettings:NO];
        }
    }];
}

// The file that keeps the plugin's state between launches.
- (NSURL*)_stateURL {
    NSURL* folder = [NSFileManager.defaultManager URLForDirectory:NSApplicationSupportDirectory
                                                         inDomain:NSUserDomainMask
                                                appropriateForURL:nil
                                                           create:YES
                                                            error:NULL];
    return [folder URLByAppendingPathComponent:@"PluginState.plist"];
}

// =============================================================================
// MARK: - Messages
// =============================================================================

// Show why the plugin does not run, over the editor. With `offerSettings`
// a button opens the app's page in Settings.
- (void)_showMessage:(NSString*)text offerSettings:(BOOL)offerSettings {
    if (_message == nil) {
        _message = [[UILabel alloc] init];
        _message.numberOfLines = 0;
        _message.textAlignment = NSTextAlignmentCenter;
        _message.font = [UIFont preferredFontForTextStyle:UIFontTextStyleBody];
        _message.textColor = self.preferredStatusBarStyle == UIStatusBarStyleLightContent
            ? UIColor.whiteColor
            : UIColor.blackColor;
        _message.backgroundColor = [self.view.backgroundColor colorWithAlphaComponent:0.9];
        _message.translatesAutoresizingMaskIntoConstraints = NO;
        [self.view addSubview:_message];

        _settingsButton = [UIButton buttonWithType:UIButtonTypeSystem];
        [_settingsButton setTitle:@"Open Settings" forState:UIControlStateNormal];
        [_settingsButton addTarget:self action:@selector(_openSettings) forControlEvents:UIControlEventTouchUpInside];
        _settingsButton.translatesAutoresizingMaskIntoConstraints = NO;
        [self.view addSubview:_settingsButton];

        UILayoutGuide* margins = self.view.layoutMarginsGuide;
        [NSLayoutConstraint activateConstraints:@[
            [_message.centerYAnchor constraintEqualToAnchor:self.view.centerYAnchor],
            [_message.leadingAnchor constraintEqualToAnchor:margins.leadingAnchor],
            [_message.trailingAnchor constraintEqualToAnchor:margins.trailingAnchor],
            [_settingsButton.topAnchor constraintEqualToAnchor:_message.bottomAnchor constant:16.0],
            [_settingsButton.centerXAnchor constraintEqualToAnchor:self.view.centerXAnchor],
        ]];
    }
    _message.text = text;
    _message.hidden = NO;
    _settingsButton.hidden = !offerSettings;
}

- (void)_hideMessage {
    _message.hidden = YES;
    _settingsButton.hidden = YES;
}

- (void)_openSettings {
    NSURL* url = [NSURL URLWithString:UIApplicationOpenSettingsURLString];
    [UIApplication.sharedApplication openURL:url options:@{} completionHandler:nil];
}

@end

// =============================================================================
// MARK: - The scene and the app
// =============================================================================

// The app's one scene: a window with the screen above. The app's Info.plist
// names this class as the delegate of its scene.
@interface BeamerAppSceneDelegate : UIResponder <UIWindowSceneDelegate>
@property (nonatomic, strong) UIWindow* window;
@end

@implementation BeamerAppSceneDelegate

- (void)scene:(UIScene*)scene
    willConnectToSession:(UISceneSession*)session
                 options:(UISceneConnectionOptions*)connectionOptions {
    (void)session;
    (void)connectionOptions;
    if (![scene isKindOfClass:[UIWindowScene class]]) {
        return;
    }
    self.window = [[UIWindow alloc] initWithWindowScene:(UIWindowScene*)scene];
    self.window.rootViewController = [[BeamerAppViewController alloc] init];
    [self.window makeKeyAndVisible];
}

- (BeamerAppViewController*)_screen {
    return (BeamerAppViewController*)self.window.rootViewController;
}

- (void)sceneDidBecomeActive:(UIScene*)scene {
    (void)scene;
    [[self _screen] sceneBecameActive];
}

- (void)sceneDidEnterBackground:(UIScene*)scene {
    (void)scene;
    [[self _screen] sceneEnteredBackground];
}

@end

@interface BeamerAppDelegate : UIResponder <UIApplicationDelegate>
@end

@implementation BeamerAppDelegate
@end

int main(int argc, char* argv[]) {
    @autoreleasepool {
        return UIApplicationMain(argc, argv, nil, NSStringFromClass([BeamerAppDelegate class]));
    }
}
