use std::time::{Duration, Instant};

use crate::{
    action::Action,
    metrics::{
        MetricsBackend,
        common::{Capabilities, PlatformKind, ProcessSnapshot, SystemSnapshot},
    },
    state::{
        selection,
        sort::{self, SortKey},
    },
};

pub struct App {
    running: bool,
    platform: PlatformKind,
    capabilities: Capabilities,
    sort_key: SortKey,
    descending: bool,
    selected_index: usize,
    tick_rate: Duration,
    refresh_interval: Duration,
    system: Option<SystemSnapshot>,
    processes: Vec<ProcessSnapshot>,
    status: String,
    last_error: Option<String>,
    refresh_count: u64,
    last_refresh_at: Option<Instant>,
    kill_confirmation: Option<KillTarget>,
    pending_kill: Option<KillTarget>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KillTarget {
    pid: u32,
    name: String,
}

impl KillTarget {
    pub const fn pid(&self) -> u32 {
        self.pid
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

impl App {
    pub fn new(platform: PlatformKind, capabilities: Capabilities) -> Self {
        Self {
            running: true,
            platform,
            capabilities,
            sort_key: SortKey::Memory,
            descending: true,
            selected_index: 0,
            tick_rate: Duration::from_millis(250),
            refresh_interval: Duration::from_secs(2),
            system: None,
            processes: Vec::new(),
            status: "waiting for first sample".to_string(),
            last_error: None,
            refresh_count: 0,
            last_refresh_at: None,
            kill_confirmation: None,
            pending_kill: None,
        }
    }

    pub const fn is_running(&self) -> bool {
        self.running
    }

    pub const fn platform(&self) -> PlatformKind {
        self.platform
    }

    pub const fn capabilities(&self) -> &Capabilities {
        &self.capabilities
    }

    pub const fn tick_rate(&self) -> Duration {
        self.tick_rate
    }

    pub const fn sort_key(&self) -> SortKey {
        self.sort_key
    }

    pub const fn descending(&self) -> bool {
        self.descending
    }

    pub fn system(&self) -> Option<&SystemSnapshot> {
        self.system.as_ref()
    }

    pub fn processes(&self) -> &[ProcessSnapshot] {
        &self.processes
    }

    pub fn selected_index(&self) -> Option<usize> {
        if self.processes.is_empty() {
            None
        } else {
            Some(
                self.selected_index
                    .min(self.processes.len().saturating_sub(1)),
            )
        }
    }

    pub fn selected_process(&self) -> Option<&ProcessSnapshot> {
        self.selected_index()
            .and_then(|index| self.processes.get(index))
    }

    fn selected_kill_target(&self) -> Option<KillTarget> {
        self.selected_process().map(|process| KillTarget {
            pid: process.pid,
            name: process.name.clone(),
        })
    }

    fn current_selected_pid(&self) -> Option<u32> {
        self.selected_process().map(|process| process.pid)
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub const fn refresh_count(&self) -> u64 {
        self.refresh_count
    }

    pub fn kill_confirmation(&self) -> Option<&KillTarget> {
        self.kill_confirmation.as_ref()
    }

    pub fn has_pending_kill_confirmation(&self) -> bool {
        self.kill_confirmation.is_some()
    }

    pub fn take_pending_kill(&mut self) -> Option<KillTarget> {
        self.pending_kill.take()
    }

    pub fn needs_refresh(&self) -> bool {
        match self.last_refresh_at {
            Some(last_refresh_at) => last_refresh_at.elapsed() >= self.refresh_interval,
            None => true,
        }
    }

    pub fn set_error(&mut self, message: String) {
        self.last_error = Some(message);
    }

    pub fn refresh(
        &mut self,
        backend: &mut dyn MetricsBackend,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let selected_pid = self.current_selected_pid();

        let system = backend.sample_system()?;
        self.processes = backend.sample_processes()?;
        self.last_refresh_at = Some(system.collected_at);
        self.system = Some(system);
        self.resort(selected_pid);

        self.refresh_count += 1;
        self.status = format!(
            "sampled {} processes on {}",
            self.processes.len(),
            self.platform
        );
        self.last_error = None;

        Ok(())
    }

    pub fn update(&mut self, action: Action) {
        if self.has_pending_kill_confirmation() {
            match action {
                Action::Tick => {}
                Action::Quit => self.running = false,
                Action::PromptKill | Action::ConfirmKill => self.confirm_kill(),
                Action::CancelKill | Action::SortByName => self.cancel_kill(),
                _ => {}
            }
            return;
        }

        match action {
            Action::Tick => {}
            Action::Quit => self.running = false,
            Action::RefreshNow => {}
            Action::PromptKill => self.prompt_kill(),
            Action::ConfirmKill | Action::CancelKill => {}
            Action::MoveUp => {
                self.selected_index = selection::move_up(self.selected_index, self.processes.len());
            }
            Action::MoveDown => {
                self.selected_index =
                    selection::move_down(self.selected_index, self.processes.len());
            }
            Action::SelectFirst => {
                self.selected_index = selection::select_first(self.processes.len());
            }
            Action::SelectLast => {
                self.selected_index = selection::select_last(self.processes.len());
            }
            Action::SortByMemory => {
                self.sort_key = SortKey::Memory;
                self.descending = true;
                self.resort(None);
                self.selected_index = selection::select_first(self.processes.len());
                self.status = "sorted by memory".to_string();
            }
            Action::SortByName => {
                let selected_pid = self.current_selected_pid();
                self.sort_key = SortKey::Name;
                self.descending = false;
                self.resort(selected_pid);
                self.status = "sorted by process name".to_string();
            }
            Action::SortBySwap => {
                if !self.capabilities.per_process_swap {
                    self.status = format!("swap sort is unavailable on {}", self.platform);
                    return;
                }

                self.sort_key = SortKey::Swap;
                self.descending = true;
                self.resort(None);
                self.selected_index = selection::select_first(self.processes.len());
                self.status = "sorted by swap".to_string();
            }
            Action::SortByDiskPressure => {
                if self.platform != PlatformKind::Macos || !self.capabilities.footprint_metric {
                    self.status = format!("disk-pressure sort is unavailable on {}", self.platform);
                    return;
                }

                self.sort_key = SortKey::DiskPressure;
                self.descending = true;
                self.resort(None);
                self.selected_index = selection::select_first(self.processes.len());
                self.status = "sorted by disk-pressure suspicion".to_string();
            }
        }
    }

    pub fn mark_kill_success(&mut self, target: &KillTarget) {
        self.status = format!("killed {} ({})", target.name(), target.pid());
        self.last_error = None;
    }

    pub fn mark_kill_failure(&mut self, target: &KillTarget, message: String) {
        self.status = format!("failed to kill {} ({})", target.name(), target.pid());
        self.last_error = Some(message);
    }

    fn resort(&mut self, selected_pid: Option<u32>) {
        sort::sort_processes(
            &mut self.processes,
            self.sort_key,
            self.descending,
            self.system.as_ref(),
        );
        self.selected_index =
            selection::restore_selection(&self.processes, selected_pid, self.selected_index);
    }

    fn prompt_kill(&mut self) {
        let Some(target) = self.selected_kill_target() else {
            self.status = "no process selected".to_string();
            return;
        };

        self.status = format!(
            "kill {} ({})? Enter/y confirm, n/Esc cancel",
            target.name(),
            target.pid()
        );
        self.kill_confirmation = Some(target);
    }

    fn confirm_kill(&mut self) {
        let Some(target) = self.kill_confirmation.take() else {
            return;
        };

        self.status = format!("killing {} ({})...", target.name(), target.pid());
        self.pending_kill = Some(target);
    }

    fn cancel_kill(&mut self) {
        let Some(target) = self.kill_confirmation.take() else {
            return;
        };

        self.status = format!("cancelled kill for {} ({})", target.name(), target.pid());
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        action::Action,
        metrics::common::{
            Capabilities, LinuxProcessExt, MacosProcessExt, MemorySummary, PlatformKind,
            PlatformProcessExt, PlatformSystemExt, ProcessMemorySummary, ProcessSnapshot,
            SwapActivity, SwapSummary, SystemSnapshot,
        },
    };

    use super::{App, KillTarget};

    #[test]
    fn refresh_action_does_not_overwrite_existing_status() {
        let mut app = App::new(
            PlatformKind::Macos,
            Capabilities::for_platform(PlatformKind::Macos),
        );
        app.status = "refresh failed: timeout".to_string();

        app.update(Action::RefreshNow);

        assert_eq!(app.status(), "refresh failed: timeout");
    }

    #[test]
    fn enter_on_selected_process_opens_kill_confirmation() {
        let mut app = test_app();
        app.selected_index = 1;

        app.update(Action::PromptKill);

        assert_eq!(
            app.kill_confirmation(),
            Some(&KillTarget {
                pid: 30,
                name: "alpha".to_string(),
            })
        );
        assert_eq!(
            app.status(),
            "kill alpha (30)? Enter/y confirm, n/Esc cancel"
        );
    }

    #[test]
    fn confirm_kill_moves_target_into_pending_queue() {
        let mut app = test_app();
        app.selected_index = 1;
        app.update(Action::PromptKill);

        app.update(Action::ConfirmKill);

        assert_eq!(app.kill_confirmation(), None);
        assert_eq!(
            app.take_pending_kill(),
            Some(KillTarget {
                pid: 30,
                name: "alpha".to_string(),
            })
        );
        assert_eq!(app.status(), "killing alpha (30)...");
    }

    #[test]
    fn cancel_kill_clears_confirmation() {
        let mut app = test_app();
        app.selected_index = 1;
        app.update(Action::PromptKill);

        app.update(Action::CancelKill);

        assert_eq!(app.kill_confirmation(), None);
        assert_eq!(app.status(), "cancelled kill for alpha (30)");
    }

    #[test]
    fn non_confirmation_actions_are_ignored_while_kill_prompt_is_open() {
        let mut app = test_app();
        app.selected_index = 1;
        app.update(Action::PromptKill);

        app.update(Action::MoveDown);

        assert_eq!(app.selected_process().map(|process| process.pid), Some(30));
        assert!(app.has_pending_kill_confirmation());
    }

    #[test]
    fn sort_by_memory_selects_first_process() {
        let mut app = test_app();
        app.selected_index = 2; // "beta"

        app.update(Action::SortByMemory);

        assert_eq!(app.selected_process().map(|process| process.pid), Some(30));
    }

    #[test]
    fn sort_by_disk_pressure_selects_first_process() {
        let mut app = test_app();
        app.selected_index = 2; // "beta"

        app.update(Action::SortByDiskPressure);

        assert_eq!(app.selected_process().map(|process| process.pid), Some(30));
    }

    #[test]
    fn sort_by_swap_selects_first_process_on_linux() {
        let mut app = App::new(
            PlatformKind::Linux,
            Capabilities::for_platform(PlatformKind::Linux),
        );
        app.processes = vec![
            linux_process(10, "gamma", 100, Some(40)),
            linux_process(30, "alpha", 300, Some(300)),
            linux_process(20, "beta", 200, Some(120)),
        ];
        app.selected_index = 1;

        app.update(Action::SortBySwap);

        assert_eq!(app.selected_process().map(|process| process.pid), Some(30));
        assert_eq!(app.status(), "sorted by swap");
    }

    #[test]
    fn sort_by_swap_reports_unavailable_on_macos() {
        let mut app = test_app();

        app.update(Action::SortBySwap);

        assert_eq!(app.status(), "swap sort is unavailable on macOS");
    }

    fn test_app() -> App {
        let mut app = App::new(
            PlatformKind::Macos,
            Capabilities::for_platform(PlatformKind::Macos),
        );
        app.system = Some(SystemSnapshot {
            platform: PlatformKind::Macos,
            collected_at: std::time::Instant::now(),
            memory: MemorySummary {
                total_bytes: 100,
                used_bytes: 70,
                available_bytes: 30,
            },
            swap: Some(SwapSummary {
                total_bytes: 100,
                used_bytes: 30,
            }),
            activity: Some(SwapActivity {
                in_per_sec: 1,
                out_per_sec: 12,
            }),
            platform_ext: PlatformSystemExt::None,
        });
        app.processes = vec![
            process(10, "gamma", 100, 200, 1),
            process(30, "alpha", 300, 500, 10),
            process(20, "beta", 200, 350, 4),
        ];

        app
    }

    fn process(
        pid: u32,
        name: &str,
        resident_bytes: u64,
        footprint_bytes: u64,
        pageins: u64,
    ) -> ProcessSnapshot {
        ProcessSnapshot {
            pid,
            name: name.to_string(),
            memory: ProcessMemorySummary {
                resident_bytes,
                virtual_bytes: None,
                swap_bytes: None,
            },
            platform_ext: PlatformProcessExt::Macos(MacosProcessExt {
                footprint_bytes: Some(footprint_bytes),
                pageins: Some(pageins),
            }),
        }
    }

    fn linux_process(
        pid: u32,
        name: &str,
        resident_bytes: u64,
        swap_bytes: Option<u64>,
    ) -> ProcessSnapshot {
        ProcessSnapshot {
            pid,
            name: name.to_string(),
            memory: ProcessMemorySummary {
                resident_bytes,
                virtual_bytes: None,
                swap_bytes,
            },
            platform_ext: PlatformProcessExt::Linux(LinuxProcessExt {
                vm_swap_bytes: swap_bytes,
                pss_bytes: None,
                swap_pss_bytes: None,
            }),
        }
    }
}
