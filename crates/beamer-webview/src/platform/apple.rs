//! WKWebView implementation for macOS and iOS.
//!
//! What differs between the two is in `macos_view.rs` and `ios_view.rs`:
//! the class of the web view, its background and what an editor turns off
//! in it.

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::MainThreadMarker;
#[cfg(target_os = "macos")]
use objc2_app_kit::NSView as ParentView;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSString, NSURL, NSURLRequest};
#[cfg(target_os = "ios")]
use objc2_ui_kit::UIView as ParentView;
#[cfg(target_os = "macos")]
use objc2_web_kit::WKWebView;
use objc2_web_kit::{WKURLSchemeHandler, WKWebViewConfiguration};

use crate::error::{Result, WebViewError};
use crate::platform::apple_scheme::new_scheme_handler;
#[cfg(target_os = "ios")]
use crate::platform::ios_view::{self as platform_view, WKWebView};
#[cfg(target_os = "macos")]
use crate::platform::macos_view as platform_view;
use crate::{WebViewConfig, BEAMER_RUNTIME_JS};

/// WebView of macOS and iOS, backed by WKWebView.
pub struct AppleWebView {
    webview: Retained<WKWebView>,
    /// Retained reference to the navigation delegate to prevent deallocation.
    _nav_delegate: Retained<AnyObject>,
    /// Retained reference to the message handler to prevent deallocation.
    _msg_handler: Option<Retained<AnyObject>>,
}

impl AppleWebView {
    /// Attach a WKWebView to the given parent view.
    ///
    /// # Safety
    ///
    /// `parent` must be a valid pointer to a view of the host or of the
    /// plugin's wrapper: an `NSView` on macOS, a `UIView` on iOS. Must be
    /// called from the main thread.
    pub unsafe fn attach_to_parent(
        parent: *mut c_void,
        config: &WebViewConfig<'_>,
    ) -> Result<Self> {
        if parent.is_null() {
            return Err(WebViewError::CreationFailed("null parent view".into()));
        }

        let mtm = MainThreadMarker::new().ok_or_else(|| {
            WebViewError::CreationFailed("must be called from the main thread".into())
        })?;

        // SAFETY: caller guarantees `parent` is a valid view pointer.
        let parent_view: &ParentView = unsafe { &*(parent as *const ParentView) };
        let frame = parent_view.frame();

        // SAFETY: WKWebViewConfiguration::new is safe when called on the main thread.
        let wk_config = unsafe { WKWebViewConfiguration::new(mtm) };

        // A new window needs a click or a key, as on iOS by default: each one
        // opens in the browser, so a site in an iframe could open them
        // without end.
        // SAFETY: wk_config is valid; we are on the main thread.
        unsafe { wk_config.preferences().setJavaScriptCanOpenWindowsAutomatically(false) };

        // Register custom scheme handler for embedded assets.
        if let Some(assets) = config.assets {
            // SAFETY: assets is &'static; new_scheme_handler stores the pointer.
            let handler =
                unsafe { new_scheme_handler(assets, mtm) };
            // SAFETY: handler conforms to WKURLSchemeHandler (protocol declared
            // by ClassBuilder). The pointer cast is sound because AnyObject has
            // the same layout as ProtocolObject<dyn WKURLSchemeHandler>.
            let handler_proto: &ProtocolObject<dyn WKURLSchemeHandler> = unsafe {
                &*(&*handler as *const _ as *const ProtocolObject<dyn WKURLSchemeHandler>)
            };
            // SAFETY: handler_proto and wk_config are valid; we are on the main thread.
            unsafe {
                wk_config.setURLSchemeHandler_forURLScheme(
                    Some(handler_proto),
                    &NSString::from_str("beamer"),
                );
            };
        }

        // SAFETY: wk_config is a valid WKWebViewConfiguration on the main thread.
        let content_controller = unsafe { wk_config.userContentController() };

        // Inject the __BEAMER__ runtime script at document start.
        let mut msg_handler_retained = None;
        if config.message_callback.is_some() {
            // SAFETY: WKUserScript alloc+init with valid NSString source.
            // addUserScript on a valid content controller on the main thread.
            unsafe {
                let ns_source = NSString::from_str(BEAMER_RUNTIME_JS);
                let cls = objc2::runtime::AnyClass::get(c"WKUserScript").unwrap();
                let obj: *mut AnyObject = objc2::msg_send![cls, alloc];
                let obj: *mut AnyObject = objc2::msg_send![
                    obj,
                    initWithSource: &*ns_source,
                    // WKUserScriptInjectionTimeAtDocumentStart.
                    injectionTime: 0u64,
                    forMainFrameOnly: true
                ];
                assert!(!obj.is_null(), "WKUserScript alloc+init returned nil");
                let user_script = Retained::from_raw(obj).unwrap();
                let _: () = objc2::msg_send![&*content_controller, addUserScript: &*user_script];
            }

            // Register message handler.
            if let Some(callback) = config.message_callback {
                // SAFETY: callback and context are valid per caller contract.
                let handler = unsafe {
                    crate::platform::apple_ipc::new_message_handler(
                        callback,
                        config.callback_context,
                        mtm,
                    )
                };
                // SAFETY: handler conforms to WKScriptMessageHandler; content
                // controller is valid; we are on the main thread.
                unsafe {
                    let name = NSString::from_str("beamer");
                    let _: () = objc2::msg_send![
                        &*content_controller,
                        addScriptMessageHandler: &*handler,
                        name: &*name
                    ];
                }
                msg_handler_retained = Some(handler);
            }
        }

        // What an editor turns off through the page (see `ios_view.rs`).
        #[cfg(target_os = "ios")]
        platform_view::add_user_scripts(&content_controller, mtm);

        let request = if let Some(url) = config.url {
            let url_str = NSString::from_str(url);
            let nsurl = NSURL::URLWithString(&url_str).ok_or_else(|| {
                WebViewError::CreationFailed(format!("invalid dev server URL: {url}"))
            })?;
            Some(NSURLRequest::requestWithURL(&nsurl))
        } else if config.assets.is_some() {
            let url_str = NSString::from_str("beamer://localhost/index.html");
            let nsurl = NSURL::URLWithString(&url_str).ok_or_else(|| {
                WebViewError::CreationFailed("failed to create scheme URL".into())
            })?;
            Some(NSURLRequest::requestWithURL(&nsurl))
        } else {
            None
        };

        // On macOS a subclass that accepts the first click in a window that
        // is not active (see `macos_view.rs`).
        // SAFETY: frame and wk_config are valid; we are on the main thread.
        let webview = unsafe {
            WKWebView::initWithFrame_configuration(
                platform_view::alloc_web_view(mtm),
                frame,
                &wk_config,
            )
        };

        // The navigation delegate reports a gone page and a finished load,
        // keeps other sites out of the editor and replaces an ended web
        // content process, the last two also without callbacks.
        // SAFETY: page_gone, loaded and context are valid per caller contract.
        let nav_delegate = unsafe {
            crate::platform::apple_ipc::new_navigation_delegate(
                config.page_gone_callback,
                config.loaded_callback,
                request.as_deref(),
                config.callback_context,
                mtm,
            )
        };
        // SAFETY: webview and delegate are valid; we are on the main thread.
        unsafe {
            let _: () = objc2::msg_send![&webview, setNavigationDelegate: &*nav_delegate];
            // WebKit asks the UI delegate about a new window.
            let _: () = objc2::msg_send![&webview, setUIDelegate: &*nav_delegate];
        }

        if config.dev_tools {
            // SAFETY: webview and wk_config are valid; we are on the main
            // thread.
            unsafe { platform_view::enable_dev_tools(&webview, &wk_config, mtm) };
        }

        // The parent shows the background color while the page loads, the
        // web view paints none of its own.
        // SAFETY: parent_view and webview are valid; we are on the main
        // thread.
        unsafe { platform_view::set_background(parent_view, &webview, config.background_color) };

        // SAFETY: webview is valid; we are on the main thread.
        #[cfg(target_os = "ios")]
        unsafe {
            platform_view::turn_off_page_behavior(&webview)
        };

        if let Some(request) = &request {
            // SAFETY: webview and request are valid; we are on the main thread.
            unsafe { webview.loadRequest(request) };
        }

        parent_view.addSubview(&webview);

        Ok(Self {
            webview,
            _nav_delegate: nav_delegate,
            _msg_handler: msg_handler_retained,
        })
    }

    /// Update the WebView frame.
    pub fn set_frame(&self, x: i32, y: i32, width: i32, height: i32) {
        let frame = CGRect::new(
            CGPoint::new(x as f64, y as f64),
            CGSize::new(width as f64, height as f64),
        );
        self.webview.setFrame(frame);
    }

    /// Evaluate JavaScript in the WebView.
    ///
    /// Must be called from the main thread. Fire-and-forget (no completion handler).
    pub fn evaluate_js(&self, script: &str) {
        let ns_script = NSString::from_str(script);
        // SAFETY: webview is valid; fire-and-forget with no completion handler.
        unsafe {
            self.webview
                .evaluateJavaScript_completionHandler(&ns_script, None);
        }
    }

    /// Remove the WebView from its parent and clean up IPC handlers.
    fn detach(&mut self) {
        // SAFETY: Remove message handler and user scripts to break retain cycles.
        // webview and its configuration are valid on the main thread.
        unsafe {
            let config = self.webview.configuration();
            let controller = config.userContentController();
            let name = NSString::from_str("beamer");
            let _: () = objc2::msg_send![&*controller, removeScriptMessageHandlerForName: &*name];
            let _: () = objc2::msg_send![&*controller, removeAllUserScripts];
        }
        // The parent may keep the web view longer than this: without its
        // delegate it calls no callback with a context that is gone.
        // SAFETY: webview is valid; we are on the main thread.
        unsafe {
            let _: () = objc2::msg_send![&self.webview, setUIDelegate: std::ptr::null::<AnyObject>()];
            let _: () = objc2::msg_send![&self.webview, setNavigationDelegate: std::ptr::null::<AnyObject>()];
        }
        self.webview.removeFromSuperview();
    }
}

// Dropping the WebView detaches it. The parent view retains the WKWebView, so
// without this it would stay on screen and keep calling the IPC callbacks with
// a context pointer its owner has already freed.
impl Drop for AppleWebView {
    fn drop(&mut self) {
        self.detach();
    }
}
