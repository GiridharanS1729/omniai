mod app_state;
mod commands;
mod database;
mod error;
mod platform;
mod providers;
mod security;

use std::sync::Arc;

use sqlx::sqlite::SqlitePoolOptions;
use tauri::Manager;

use app_state::AppState;
use providers::ProviderRegistry;
use security::SecretService;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(if cfg!(debug_assertions) {
                    log::LevelFilter::Debug
                } else {
                    log::LevelFilter::Info
                })
                .build(),
        )
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // Resolve the app data directory for the SQLite database
            let app_data_dir = app.path().app_data_dir()
                .expect("Failed to get app data directory");
            std::fs::create_dir_all(&app_data_dir)
                .expect("Failed to create app data directory");
            let db_path = app_data_dir.join("omniai.db");
            let db_url = format!("sqlite://{}?mode=rwc", db_path.display());

            // Initialize SQLite pool + migrations synchronously using a blocking runtime
            let db_pool = tauri::async_runtime::block_on(async {
                let pool = SqlitePoolOptions::new()
                    .max_connections(8)
                    .connect(&db_url)
                    .await
                    .expect("Failed to connect to SQLite database");

                database::run_migrations(&pool)
                    .await
                    .expect("Database migration failed");

                pool
            });

            // Initialize secret service (uses OS keychain)
            let secrets = Arc::new(SecretService::new());

            // Initialize provider registry
            let providers = Arc::new(ProviderRegistry::new());

            // Manage app state
            app.manage(AppState::new(db_pool, secrets, providers));

            // Desktop-only setup
            #[cfg(not(mobile))]
            setup_desktop(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::security::has_provider_key,
            commands::security::get_masked_provider_key,
            commands::security::set_provider_key,
            commands::security::delete_provider_key,
            commands::providers::list_providers,
            commands::providers::get_provider,
            commands::providers::validate_provider,
            commands::providers::list_provider_models,
            commands::providers::save_provider,
            commands::providers::mark_provider_validated,
            commands::providers::delete_provider,
            commands::providers::get_provider_capabilities,
            commands::chat::create_conversation,
            commands::chat::list_conversations,
            commands::chat::get_conversation,
            commands::chat::get_messages,
            commands::chat::update_message,
            commands::chat::delete_message,
            commands::chat::rename_conversation,
            commands::chat::delete_conversation,
            commands::chat::search_conversations,
            commands::chat::send_message,
            commands::chat::cancel_request,
            commands::settings::get_setting,
            commands::settings::set_setting,
            commands::settings::get_settings,
            commands::workspaces::list_workspaces,
            commands::workspaces::get_workspace,
            commands::platform::show_overlay,
            commands::platform::hide_overlay,
            commands::platform::toggle_overlay,
            commands::platform::show_main_window,
            commands::platform::get_platform,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(not(mobile))]
fn setup_desktop(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

    app.handle().plugin(tauri_plugin_global_shortcut::Builder::new().build())?;
    app.handle().plugin(tauri_plugin_window_state::Builder::default().build())?;

    let shortcut = if cfg!(target_os = "macos") {
        Shortcut::new(Some(Modifiers::ALT), Code::Space)
    } else {
        Shortcut::new(Some(Modifiers::CONTROL), Code::Space)
    };

    let app_handle = app.handle().clone();
    app.global_shortcut().on_shortcut(shortcut, move |_app, _shortcut, event| {
        if event.state() == ShortcutState::Pressed {
            let handle = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                let _ = commands::platform::show_main_window(handle).await;
            });
        }
    })?;

    setup_tray(app)?;
    Ok(())
}

#[cfg(not(mobile))]
fn setup_tray(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    use tauri::menu::{Menu, MenuItem};
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-icon.png"))?;
    let open_item = MenuItem::with_id(app, "open", "Open OmniAI", true, None::<&str>)?;
    let sep = tauri::menu::PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quit OmniAI", true, None::<&str>)?;

    let menu = Menu::with_items(app, &[&open_item, &sep, &quit_item])?;

    TrayIconBuilder::with_id("main")
        .icon(icon)
        .icon_as_template(true)
        .title("OmniAI")
        .tooltip("OmniAI Assistant")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => {
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = commands::platform::show_main_window(handle).await;
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let handle = tray.app_handle().clone();
                tauri::async_runtime::spawn(async move {
                    let _ = commands::platform::show_main_window(handle).await;
                });
            }
        })
        .build(app)?;

    Ok(())
}
