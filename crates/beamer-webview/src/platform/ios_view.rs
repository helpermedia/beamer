//! The web view of the editor on iOS.
//!
//! The WebKit bindings declare `WKWebView` for macOS only, where it is an
//! `NSView`. On iOS it is a `UIView`, declared here with the methods the
//! editor uses.
//!
//! An editor is not a web page to read: it does not scroll, bounce or zoom
//! and a long press on a link shows no preview. The scroll view of the web
//! view takes care of the first two, a script in the page of the zoom.

use block2::DynBlock;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::{extern_class, extern_methods, msg_send, MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::CGRect;
use objc2_foundation::{NSDictionary, NSError, NSObject, NSString, NSURL, NSURLRequest};
use objc2_ui_kit::{
    UIColor, UIResponder, UIScrollView, UIScrollViewContentInsetAdjustmentBehavior, UIView,
};
use objc2_web_kit::{WKNavigation, WKUserContentController, WKWebViewConfiguration};

extern_class!(
    /// `WKWebView` as iOS has it.
    #[unsafe(super(UIView, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[derive(Debug, PartialEq, Eq, Hash)]
    pub struct WKWebView;
);

// The methods carry the names the WebKit bindings give them on macOS, so the
// shared code calls the same ones on both systems.
#[allow(non_snake_case)]
impl WKWebView {
    extern_methods!(
        /// The configuration the web view was created with.
        #[unsafe(method(configuration))]
        #[unsafe(method_family = none)]
        pub unsafe fn configuration(&self) -> Retained<WKWebViewConfiguration>;

        /// Create a web view with a frame and a configuration.
        #[unsafe(method(initWithFrame:configuration:))]
        #[unsafe(method_family = init)]
        pub unsafe fn initWithFrame_configuration(
            this: Allocated<Self>,
            frame: CGRect,
            configuration: &WKWebViewConfiguration,
        ) -> Retained<Self>;

        /// Load the page of a request.
        #[unsafe(method(loadRequest:))]
        #[unsafe(method_family = none)]
        pub unsafe fn loadRequest(&self, request: &NSURLRequest) -> Option<Retained<WKNavigation>>;

        /// Run a script in the page.
        #[unsafe(method(evaluateJavaScript:completionHandler:))]
        #[unsafe(method_family = none)]
        pub unsafe fn evaluateJavaScript_completionHandler(
            &self,
            java_script_string: &NSString,
            completion_handler: Option<&DynBlock<dyn Fn(*mut AnyObject, *mut NSError)>>,
        );

        /// Let Safari's Develop menu inspect the page.
        #[unsafe(method(setInspectable:))]
        #[unsafe(method_family = none)]
        pub unsafe fn setInspectable(&self, inspectable: bool);

        /// Whether a long press on a link shows a preview of its page.
        #[unsafe(method(setAllowsLinkPreview:))]
        #[unsafe(method_family = none)]
        pub unsafe fn setAllowsLinkPreview(&self, allows_link_preview: bool);

        /// The scroll view that holds the page.
        #[unsafe(method(scrollView))]
        #[unsafe(method_family = none)]
        pub unsafe fn scrollView(&self) -> Retained<UIScrollView>;
    );
}

/// The script that keeps the page from zooming: a pinch or a double tap
/// would scale an editor that is laid out for its view. It adds the limits
/// to the page's viewport, or a viewport when the page has none.
const NO_ZOOM_JS: &str = r#"(function () {
    var limits = 'maximum-scale=1, user-scalable=no';
    var viewport = document.querySelector('meta[name="viewport"]');
    if (viewport) {
        viewport.content = viewport.content ? viewport.content + ', ' + limits : limits;
        return;
    }
    viewport = document.createElement('meta');
    viewport.name = 'viewport';
    viewport.content = 'width=device-width, initial-scale=1, ' + limits;
    document.head.appendChild(viewport);
})();"#;

/// `WKUserScriptInjectionTimeAtDocumentEnd`.
const INJECTION_TIME_AT_DOCUMENT_END: isize = 1;

/// Add the scripts of iOS to the pages of a web view, before it is created.
pub fn add_user_scripts(content_controller: &WKUserContentController, _mtm: MainThreadMarker) {
    let source = NSString::from_str(NO_ZOOM_JS);
    // SAFETY: WKUserScript alloc and init with a valid source, added to a
    // valid content controller. The marker proves that this runs on the
    // main thread.
    unsafe {
        let class = AnyClass::get(c"WKUserScript").expect("WebKit has WKUserScript");
        let script: Allocated<AnyObject> = msg_send![class, alloc];
        let script: Retained<AnyObject> = msg_send![
            script,
            initWithSource: &*source,
            injectionTime: INJECTION_TIME_AT_DOCUMENT_END,
            forMainFrameOnly: true
        ];
        let _: () = msg_send![content_controller, addUserScript: &*script];
    }
}

/// Allocate a web view, to be initialized with a frame and a configuration.
pub fn alloc_web_view(mtm: MainThreadMarker) -> Allocated<WKWebView> {
    WKWebView::alloc(mtm)
}

/// Turn the dev tools on: Safari's Develop menu on a Mac then lists the
/// page, of a simulator and of a connected device.
///
/// # Safety
///
/// Must be called on the main thread.
pub unsafe fn enable_dev_tools(
    web_view: &WKWebView,
    _configuration: &WKWebViewConfiguration,
    _mtm: MainThreadMarker,
) {
    // SAFETY: the web view is valid; the caller is on the main thread.
    unsafe { web_view.setInspectable(true) };
}

/// Open a URL in the app the system has for it. Returns whether the request
/// reached the system, which answers later.
///
/// An app extension may not ask for the shared application, but its views
/// have the application at the end of their responder chain, as in an app.
pub fn open_outside(web_view: &WKWebView, url: &NSURL, _mtm: MainThreadMarker) -> bool {
    let application_class = AnyClass::get(c"UIApplication").expect("UIKit has UIApplication");
    let mut responder = web_view.nextResponder();
    while let Some(current) = responder {
        // SAFETY: every responder is an NSObject.
        let is_application: bool = unsafe { msg_send![&*current, isKindOfClass: application_class] };
        if is_application {
            let options = NSDictionary::<NSString, AnyObject>::new();
            // SAFETY: the responder is the UIApplication, whose options
            // and completion handler may be empty. The marker proves that
            // this runs on the main thread.
            let _: () = unsafe {
                msg_send![
                    &*current,
                    openURL: url,
                    options: &*options,
                    completionHandler: None::<&DynBlock<dyn Fn(Bool)>>
                ]
            };
            return true;
        }
        responder = current.nextResponder();
    }
    false
}

/// Paint `rgba` on the parent (unless it is all zero) and let the web view
/// and its scroll view paint no background of their own. That prevents a
/// white flash while the page loads.
///
/// # Safety
///
/// Must be called on the main thread.
pub unsafe fn set_background(parent_view: &UIView, web_view: &WKWebView, rgba: [u8; 4]) {
    let [r, g, b, a] = rgba;
    if r != 0 || g != 0 || b != 0 || a != 0 {
        let color = UIColor::colorWithRed_green_blue_alpha(
            r as f64 / 255.0,
            g as f64 / 255.0,
            b as f64 / 255.0,
            a as f64 / 255.0,
        );
        parent_view.setBackgroundColor(Some(&color));
    }

    let clear = UIColor::clearColor();
    web_view.setOpaque(false);
    web_view.setBackgroundColor(Some(&clear));
    // SAFETY: the web view is valid; the caller is on the main thread.
    unsafe { web_view.scrollView() }.setBackgroundColor(Some(&clear));
}

/// Turn off what a web page does and an editor does not: scrolling,
/// bouncing, insets for the safe area and link previews.
///
/// # Safety
///
/// Must be called on the main thread.
pub unsafe fn turn_off_page_behavior(web_view: &WKWebView) {
    // SAFETY: the web view is valid; the caller is on the main thread.
    let scroll_view = unsafe { web_view.scrollView() };
    scroll_view.setScrollEnabled(false);
    scroll_view.setBounces(false);
    // The view of the editor is laid out inside the safe area already.
    scroll_view
        .setContentInsetAdjustmentBehavior(UIScrollViewContentInsetAdjustmentBehavior::Never);

    // SAFETY: as above.
    unsafe { web_view.setAllowsLinkPreview(false) };
}
