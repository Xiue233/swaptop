use crate::metrics::common::ProcessSnapshot;

pub fn move_up(current: usize, len: usize) -> usize {
    if len == 0 || current == 0 {
        0
    } else {
        current - 1
    }
}

pub fn move_down(current: usize, len: usize) -> usize {
    if len == 0 {
        0
    } else {
        (current + 1).min(len - 1)
    }
}

pub fn select_first(_len: usize) -> usize {
    0
}

pub fn select_last(len: usize) -> usize {
    len.saturating_sub(1)
}

pub fn restore_selection(
    processes: &[ProcessSnapshot],
    selected_pid: Option<u32>,
    fallback: usize,
) -> usize {
    if processes.is_empty() {
        return 0;
    }

    if let Some(pid) = selected_pid {
        if let Some(index) = processes.iter().position(|process| process.pid == pid) {
            return index;
        }
    }

    fallback.min(processes.len() - 1)
}

#[cfg(test)]
mod tests {
    use crate::metrics::common::{PlatformProcessExt, ProcessMemorySummary, ProcessSnapshot};

    use super::{move_down, move_up, restore_selection};

    #[test]
    fn move_up_stops_at_zero() {
        assert_eq!(move_up(0, 4), 0);
        assert_eq!(move_up(2, 4), 1);
    }

    #[test]
    fn move_down_stops_at_end() {
        assert_eq!(move_down(0, 0), 0);
        assert_eq!(move_down(0, 2), 1);
        assert_eq!(move_down(1, 2), 1);
    }

    #[test]
    fn restore_selection_prefers_pid() {
        let processes = vec![process(100), process(200), process(300)];
        assert_eq!(restore_selection(&processes, Some(200), 0), 1);
        assert_eq!(restore_selection(&processes, Some(999), 2), 2);
    }

    fn process(pid: u32) -> ProcessSnapshot {
        ProcessSnapshot {
            pid,
            name: format!("proc-{pid}"),
            memory: ProcessMemorySummary {
                resident_bytes: 0,
                virtual_bytes: None,
                swap_bytes: None,
            },
            platform_ext: PlatformProcessExt::None,
        }
    }
}
