//! The user scripts of a `WKWebView`.

#![expect(unsafe_code)] // WebKit

use objc2::MainThreadOnly as _;
use objc2::rc::Retained;
use objc2_foundation::NSString;
use objc2_web_kit::{WKUserContentController, WKUserScript, WKUserScriptInjectionTime};
use wry::WebViewExtMacOS as _;

/// The user scripts of one `WKWebView`: [`crate::wry_page::ipc::SCRIPT`], and the script of
/// [`crate::Backend::set_document_start_script`].
pub struct StartScript(Retained<WKUserContentController>);

impl StartScript {
    pub fn new(webview: &wry::WebView) -> Self {
        let this = Self(webview.manager());
        this.set(None);
        this
    }

    pub fn set(&self, script: Option<&str>) {
        let Self(controller) = self;
        // `WebKit` can't remove a single user script, so add them all again.
        // SAFETY: This controller is private to the webview, and `WKUserScript` takes
        // any source text.
        unsafe {
            controller.removeAllUserScripts();
            for source in [Some(crate::wry_page::ipc::SCRIPT), script].into_iter().flatten() {
                let user_script =
                    WKUserScript::initWithSource_injectionTime_forMainFrameOnly(
                        WKUserScript::alloc(controller.mtm()),
                        &NSString::from_str(source),
                        WKUserScriptInjectionTime::AtDocumentStart,
                        true,
                    );
                controller.addUserScript(&user_script);
            }
        }
    }
}
