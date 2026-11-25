//! The script that runs at the start of every document of a wry webview.
//!
//! wry only takes such scripts when it builds the webview, so this uses the engines directly.

cfg_select! {
    target_os = "macos" => {
        mod macos;
        pub use macos::StartScript;
    }
    _ => {
        mod windows;
        pub use windows::StartScript;
    }
}
