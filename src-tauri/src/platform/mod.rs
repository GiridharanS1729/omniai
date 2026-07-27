/// Platform-specific implementations
/// Each platform implements the same interface through conditional compilation.

pub struct PlatformContext;

impl PlatformContext {
    pub fn new() -> Self {
        Self
    }

    /// Get the name of the currently active application (desktop only)
    pub async fn active_application_name(&self) -> Option<String> {
        #[cfg(target_os = "macos")]
        return self.macos_active_application().await;

        #[cfg(target_os = "windows")]
        return self.windows_active_application().await;

        #[allow(unreachable_code)]
        None
    }

    #[cfg(target_os = "macos")]
    async fn macos_active_application(&self) -> Option<String> {
        // Use NSWorkspace to get the frontmost application name
        // This is safe and does not require accessibility permissions
        None // Placeholder — full implementation requires Objective-C bridge
    }

    #[cfg(target_os = "windows")]
    async fn windows_active_application(&self) -> Option<String> {
        None // Placeholder — full implementation requires Win32 API
    }
}

impl Default for PlatformContext {
    fn default() -> Self {
        Self::new()
    }
}
