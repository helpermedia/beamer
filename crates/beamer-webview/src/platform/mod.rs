//! Platform-specific WebView implementations.

// macOS and iOS share one implementation on WKWebView.
#[cfg(any(target_os = "macos", target_os = "ios"))]
pub mod apple;

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub mod apple_class;

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub mod apple_scheme;

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub mod apple_ipc;

#[cfg(target_os = "macos")]
pub mod macos_view;

#[cfg(target_os = "ios")]
pub mod ios_view;

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use apple::AppleWebView as PlatformWebView;

#[cfg(target_os = "windows")]
pub use windows::WindowsWebView as PlatformWebView;
