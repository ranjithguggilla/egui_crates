//! The script that runs at the start of every document of a wry webview.
//!
//! wry only takes such scripts when it builds the webview, so this uses the engines directly.

#![expect(unsafe_code)] // WebKit and WebView2

cfg_select! {
    target_os = "macos" => {
        use objc2::MainThreadOnly as _;
        use objc2::rc::Retained;
        use objc2_foundation::NSString;
        use objc2_web_kit::{WKUserContentController, WKUserScript, WKUserScriptInjectionTime};
        use wry::WebViewExtMacOS as _;

        /// The user scripts of one `WKWebView`: [`super::ipc::SCRIPT`], and the script of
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
                    for source in [Some(super::ipc::SCRIPT), script].into_iter().flatten() {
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
    }
    _ => {
        use std::cell::{Cell, RefCell};
        use std::rc::Rc;

        use webview2_com::AddScriptToExecuteOnDocumentCreatedCompletedHandler;
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2;
        use windows::core::HSTRING;
        use wry::WebViewExtWindows as _;

        use crate::warn;

        /// The script of [`crate::Backend::set_document_start_script`] of one `WebView2`.
        pub struct StartScript {
            /// `None` if the controller has no `WebView2`, which wry rules out.
            webview: Option<ICoreWebView2>,
            registration: Rc<Registration>,
        }

        /// `WebView2` registers a script asynchronously, and only then tells its id, which
        /// removes the script again.
        #[derive(Default)]
        struct Registration {
            /// Counts the calls of [`StartScript::set`].
            generation: Cell<u64>,

            /// The id of the registered script.
            id: RefCell<Option<String>>,
        }

        impl StartScript {
            pub fn new(webview: &wry::WebView) -> Self {
                // SAFETY: `controller` is a live `ICoreWebView2Controller`.
                let webview = unsafe { webview.controller().CoreWebView2() }
                    .inspect_err(|err| log::warn!("egui_webview: {err}"))
                    .ok();
                Self {
                    webview,
                    registration: Rc::default(),
                }
            }

            pub fn set(&self, script: Option<&str>) {
                let Self {
                    webview,
                    registration,
                } = self;
                let Some(webview) = webview else {
                    return;
                };

                let generation = registration.generation.get() + 1;
                registration.generation.set(generation);
                if let Some(id) = registration.id.take() {
                    remove(webview, &id);
                }
                let Some(script) = script else {
                    return;
                };

                let handler = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(
                    Box::new({
                        let (webview, registration) = (webview.clone(), Rc::clone(registration));
                        move |result, id| {
                            result?;
                            if registration.generation.get() == generation {
                                registration.id.replace(Some(id));
                            } else {
                                // A later call replaced this script while it registered.
                                remove(&webview, &id);
                            }
                            Ok(())
                        }
                    }),
                );
                // SAFETY: `webview` is a live `ICoreWebView2`, which keeps its own reference
                // to the handler.
                warn(unsafe {
                    webview.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), &handler)
                });
            }
        }

        fn remove(webview: &ICoreWebView2, id: &str) {
            // SAFETY: `webview` is a live `ICoreWebView2`, and it ignores an unknown id.
            warn(unsafe { webview.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(id)) });
        }
    }
}
