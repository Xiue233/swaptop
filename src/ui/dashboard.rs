use ratatui::prelude::*;

use crate::app::App;

use super::{detail, panels, process_table};

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let columns = Layout::horizontal([
        Constraint::Percentage(38),
        Constraint::Length(1),
        Constraint::Percentage(61),
    ])
    .split(area);

    let left = Layout::vertical([
        Constraint::Length(7),
        Constraint::Length(1),
        Constraint::Length(5),
        Constraint::Length(1),
        Constraint::Length(7),
        Constraint::Length(1),
        Constraint::Min(8),
    ])
    .split(columns[0]);
    let left_mid = Layout::horizontal([
        Constraint::Percentage(50),
        Constraint::Length(1),
        Constraint::Percentage(49),
    ])
    .split(left[2]);

    let right = Layout::vertical([
        Constraint::Min(10),
        Constraint::Length(1),
        Constraint::Length(8),
    ])
    .split(columns[2]);

    panels::common::render_memory(frame, left[0], app);
    panels::common::render_swap(frame, left_mid[0], app);
    panels::common::render_activity(frame, left_mid[2], app);
    panels::common::render_disk(frame, left[4], app);
    panels::common::render_native(frame, left[6], app);

    process_table::render(frame, right[0], app);
    detail::render(frame, right[2], app);
}
