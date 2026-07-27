use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition};

use crate::error::PublicError;

/// Show the overlay window
#[tauri::command]
pub async fn show_overlay(app: AppHandle) -> Result<(), PublicError> {
    if let Some(window) = app.get_webview_window("overlay") {
        window.show().map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
        window.set_focus().map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
    }
    Ok(())
}

/// Hide the overlay window
#[tauri::command]
pub async fn hide_overlay(app: AppHandle) -> Result<(), PublicError> {
    if let Some(window) = app.get_webview_window("overlay") {
        window.hide().map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
    }
    Ok(())
}

/// Toggle overlay visibility
#[tauri::command]
pub async fn toggle_overlay(app: AppHandle) -> Result<(), PublicError> {
    if let Some(window) = app.get_webview_window("overlay") {
        if window.is_visible().unwrap_or(false) {
            if window.is_focused().unwrap_or(false) {
                window.hide().map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
            } else {
                window.set_focus().map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
            }
        } else {
            window.show().map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
            window.set_focus().map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
        }
    }
    Ok(())
}

/// Show the main window
#[tauri::command]
pub async fn show_main_window(app: AppHandle) -> Result<(), PublicError> {
    if let Some(window) = app.get_webview_window("main") {
        window.set_always_on_top(true).map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
        window.set_size(LogicalSize::new(720.0, 700.0)).map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
        if let Ok(cursor) = window.cursor_position() {
            if let Ok(Some(monitor)) = window.monitor_from_point(cursor.x, cursor.y) {
                let scale = monitor.scale_factor();
                let window_width = (720.0 * scale) as i32;
                let x = monitor.position().x + (monitor.size().width as i32 - window_width) / 2;
                let y = monitor.position().y + (40.0 * scale) as i32;
                window.set_position(PhysicalPosition::new(x, y)).map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
            }
        }
        #[cfg(target_os = "macos")]
        {
            app.show().map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
            let ns_window = window.ns_window()
                .map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))? as usize;
            app.run_on_main_thread(move || unsafe {
                use objc2_app_kit::{NSWindow, NSWindowCollectionBehavior};

                let window = &*(ns_window as *mut NSWindow);
                window.orderOut(None);
                let mut behavior = window.collectionBehavior();
                behavior.remove(NSWindowCollectionBehavior::CanJoinAllSpaces);
                behavior.insert(NSWindowCollectionBehavior::MoveToActiveSpace);
                behavior.insert(NSWindowCollectionBehavior::FullScreenAuxiliary);
                window.setCollectionBehavior(behavior);
                if window.isMiniaturized() {
                    window.deminiaturize(None);
                }
                window.makeKeyAndOrderFront(None);
                window.orderFrontRegardless();
            })
            .map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
        }
        #[cfg(not(target_os = "macos"))]
        {
            window.show().map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
            window.unminimize().map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
            window.set_focus().map_err(|e| PublicError::new("PLATFORM_ERROR", "Window Error", e.to_string()))?;
        }
    }
    Ok(())
}

/// Get the current platform identifier
#[tauri::command]
pub fn get_platform() -> String {
    if cfg!(target_os = "macos") {
        "macos".to_string()
    } else if cfg!(target_os = "windows") {
        "windows".to_string()
    } else if cfg!(target_os = "android") {
        "android".to_string()
    } else {
        "unknown".to_string()
    }
}
