use tauri::State;

use crate::app_state::AppState;
use crate::database::workspaces::{self, Workspace};
use crate::error::PublicError;

/// List all workspaces
#[tauri::command]
pub async fn list_workspaces(
    state: State<'_, AppState>,
) -> Result<Vec<Workspace>, PublicError> {
    workspaces::list_workspaces(&state.db).await.map_err(|e| e.into())
}

/// Get a single workspace
#[tauri::command]
pub async fn get_workspace(
    id: String,
    state: State<'_, AppState>,
) -> Result<Option<Workspace>, PublicError> {
    workspaces::get_workspace(&state.db, &id).await.map_err(|e| e.into())
}
