//! Public entrypoints shared by the unified Windows executable.

pub fn run_app() {
    #[cfg(target_os = "windows")]
    crate::native::run_app();
    #[cfg(not(target_os = "windows"))]
    crate::unsupported::run_app();
}

#[cfg(target_os = "windows")]
pub fn request_existing_update_check() {
    crate::effects::request_existing_update_check();
}

#[cfg(not(target_os = "windows"))]
pub fn request_existing_update_check() {}
