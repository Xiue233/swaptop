pub mod common;
#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod mock;
#[cfg(target_os = "windows")]
mod windows;

use common::{Capabilities, PlatformKind, ProcessSnapshot, SystemSnapshot};

pub trait MetricsBackend {
    fn platform(&self) -> PlatformKind;
    fn capabilities(&self) -> Capabilities;
    fn sample_system(&mut self) -> Result<SystemSnapshot, Box<dyn std::error::Error>>;
    fn sample_processes(&mut self) -> Result<Vec<ProcessSnapshot>, Box<dyn std::error::Error>>;
}

pub fn create_backend() -> Box<dyn MetricsBackend> {
    #[cfg(target_os = "linux")]
    {
        return Box::new(linux::LinuxBackend::new());
    }

    #[cfg(target_os = "macos")]
    {
        return Box::new(macos::MacosBackend::new());
    }

    #[cfg(target_os = "windows")]
    {
        return Box::new(windows::WindowsBackend::new());
    }

    #[allow(unreachable_code)]
    Box::new(mock::MockBackend::new(PlatformKind::current()))
}
