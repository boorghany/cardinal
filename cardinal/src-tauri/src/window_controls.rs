use crate::commands::SearchState;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{ActivationPolicy, AppHandle, Emitter, Manager, Runtime, WebviewWindow};
use tracing::{error, info, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowToggle {
    Hidden,
    Shown,
    Failed,
}

/// Modified by Boorghany: when the tray icon is enabled, the Dock icon is shown only while the
/// window is visible and removed once it is hidden.
static DOCK_FOLLOWS_WINDOW: AtomicBool = AtomicBool::new(false);

pub fn set_dock_follows_window(enabled: bool) {
    DOCK_FOLLOWS_WINDOW.store(enabled, Ordering::SeqCst);
}

fn set_dock_policy<R: Runtime>(window: &WebviewWindow<R>, policy: ActivationPolicy) {
    if !DOCK_FOLLOWS_WINDOW.load(Ordering::SeqCst) {
        return;
    }
    let apply = |app: AppHandle<R>, policy: ActivationPolicy| {
        let app_for_main = app.clone();
        if let Err(err) = app.run_on_main_thread(move || {
            if let Err(err) = app_for_main.set_activation_policy(policy) {
                error!(?err, "Failed to set activation policy");
            }
        }) {
            error!(?err, "Failed to dispatch activation policy change");
        }
    };

    let app = window.app_handle().clone();
    if matches!(policy, ActivationPolicy::Accessory) {
        // Changing the policy while Cardinal is still the active app makes the menu bar jump.
        // Wait until focus has moved on, and skip the change if the window came back meanwhile.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(400));
            let still_hidden = app
                .get_webview_window("main")
                .is_none_or(|w| !w.is_visible().unwrap_or(false));
            if still_hidden {
                apply(app, ActivationPolicy::Accessory);
            }
        });
    } else {
        apply(app, policy);
    }
}

/// Modified by Boorghany: make the window follow the user to the active desktop (Space) instead of
/// letting macOS jump back to the desktop where the window was last shown.
#[cfg(target_os = "macos")]
fn move_window_to_active_space<R: Runtime>(window: &WebviewWindow<R>) {
    use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior};

    let Ok(ns_window_ptr) = window.ns_window() else {
        return;
    };
    let address = ns_window_ptr as usize;
    if let Err(err) = window.run_on_main_thread(move || {
        // SAFETY: the pointer comes from this live window and is used on the main thread only.
        let ns_window = unsafe { &*(address as *const NSWindow) };
        let mut behavior = ns_window.collectionBehavior();
        behavior.remove(NSWindowCollectionBehavior::CanJoinAllSpaces);
        behavior.insert(NSWindowCollectionBehavior::MoveToActiveSpace);
        ns_window.setCollectionBehavior(behavior);
    }) {
        error!(?err, "Failed to update window collection behavior");
    }
}

#[cfg(not(target_os = "macos"))]
fn move_window_to_active_space<R: Runtime>(_window: &WebviewWindow<R>) {}

pub fn activate_window<R: Runtime>(window: &WebviewWindow<R>) {
    move_window_to_active_space(window);
    set_dock_policy(window, ActivationPolicy::Regular);
    if let Ok(true) = window.is_minimized()
        && let Err(err) = window.unminimize()
    {
        error!(?err, "Failed to unminimize window");
    }

    if let Ok(false) = window.is_visible()
        && let Err(err) = window.show()
    {
        error!(?err, "Failed to show window");
    }

    if let Err(err) = window.set_focus() {
        error!(?err, "Failed to focus window");
    }
}

pub fn hide_window<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    if let Err(err) = window.hide() {
        error!(?err, "Failed to hide window");
        return false;
    }
    set_dock_policy(window, ActivationPolicy::Accessory);
    true
}

pub fn trigger_quick_launch<R: Runtime>(window: &WebviewWindow<R>) {
    activate_window(window);

    if let Err(err) = window.emit("quick_launch", ()) {
        error!(?err, "Failed to emit quick launch event");
    }
}

pub fn toggle_window<R: Runtime>(window: &WebviewWindow<R>) -> WindowToggle {
    let is_visible = window.is_visible().unwrap_or(true);
    let is_minimized = window.is_minimized().unwrap_or(false);
    let is_focused = window.is_focused().unwrap_or(false);

    if is_visible && !is_minimized && is_focused {
        if hide_window(window) {
            WindowToggle::Hidden
        } else {
            WindowToggle::Failed
        }
    } else {
        trigger_quick_launch(window);
        WindowToggle::Shown
    }
}

pub fn is_main_window_foreground(app_handle: &AppHandle) -> bool {
    let Some(window) = app_handle.get_webview_window("main") else {
        return false;
    };

    let visible = window.is_visible().unwrap_or(false);
    let focused = window.is_focused().unwrap_or(false);
    let minimized = window.is_minimized().unwrap_or(false);

    visible && focused && !minimized
}

pub fn activate_main_window_impl(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        activate_window(&window);
        info!("Main window activated via command");
        if let Some(state) = app.try_state::<SearchState>() {
            let _ = state.update_window_state_tx.try_send(());
        }
    } else {
        warn!("Activate requested but main window is unavailable");
    }
}

pub fn hide_main_window_impl(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        hide_window(&window);
        info!("Main window hidden via command");
        if let Some(state) = app.try_state::<SearchState>() {
            let _ = state.update_window_state_tx.try_send(());
        }
    }
}

pub fn toggle_main_window_impl(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if matches!(toggle_window(&window), WindowToggle::Hidden) {
            info!("Main window hidden via command");
        } else {
            info!("Main window shown via command");
        }
        if let Some(state) = app.try_state::<SearchState>() {
            let _ = state.update_window_state_tx.try_send(());
        }
    } else {
        warn!("Toggle requested but main window is unavailable");
    }
}
