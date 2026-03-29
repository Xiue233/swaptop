use ratatui::{
    prelude::*,
    text::{Line, Span},
    widgets::Paragraph,
};

use super::theme;

pub struct MeterRow<'a> {
    pub label: &'a str,
    pub value: String,
    pub percent: Option<String>,
    pub ratio: Option<f64>,
    pub color: Color,
}

impl<'a> MeterRow<'a> {
    pub fn plain(label: &'a str, value: String, color: Color) -> Self {
        Self {
            label,
            value,
            percent: None,
            ratio: None,
            color,
        }
    }

    pub fn meter(label: &'a str, value: String, percent: String, ratio: f64, color: Color) -> Self {
        Self {
            label,
            value,
            percent: Some(percent),
            ratio: Some(ratio),
            color,
        }
    }
}

pub fn render_panel(
    frame: &mut Frame,
    area: Rect,
    title: String,
    accent: Color,
    rows: &[MeterRow<'_>],
) {
    let card = theme::card_area(frame, area);
    let block = theme::panel_block(Line::from(title), accent);
    let inner = block.inner(card);
    frame.render_widget(block, card);

    if rows.is_empty() || inner.height == 0 {
        return;
    }

    let constraints = vec![Constraint::Length(1); rows.len()];
    let row_areas = Layout::vertical(constraints).split(inner);

    for (row, row_area) in rows.iter().zip(row_areas.into_iter()) {
        render_row(frame, *row_area, row);
    }
}

fn render_row(frame: &mut Frame, area: Rect, row: &MeterRow<'_>) {
    if area.width < 10 {
        return;
    }

    let layouts = if row.ratio.is_some() {
        Layout::horizontal([
            Constraint::Length(13),
            Constraint::Length(12),
            Constraint::Length(8),
            Constraint::Min(8),
        ])
        .split(area)
    } else {
        Layout::horizontal([Constraint::Length(13), Constraint::Min(10)]).split(area)
    };

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!("{}:", row.label),
            Style::default()
                .fg(theme::TEXT)
                .add_modifier(Modifier::BOLD),
        ))),
        layouts[0],
    );

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            row.value.clone(),
            Style::default().fg(row.color).add_modifier(Modifier::BOLD),
        ))),
        layouts[1],
    );

    if let Some(percent) = row.percent.as_ref() {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                percent.clone(),
                Style::default().fg(row.color).add_modifier(Modifier::BOLD),
            ))),
            layouts[2],
        );
    }

    if let Some(ratio) = row.ratio {
        let bar_area = *layouts.last().expect("meter rows include a bar area");
        frame.render_widget(
            Paragraph::new(Line::from(bar_spans(
                bar_area.width as usize,
                ratio,
                row.color,
            ))),
            bar_area,
        );
    }
}

fn bar_spans<'a>(width: usize, ratio: f64, color: Color) -> Vec<Span<'a>> {
    if width == 0 {
        return Vec::new();
    }

    let filled_count = filled_block_count(width, ratio);
    let mut spans = Vec::with_capacity(width);

    for index in 0..width {
        let segment_color = if index < filled_count {
            color
        } else {
            theme::BAR_EMPTY
        };

        spans.push(Span::styled(
            "■",
            Style::default().fg(segment_color).bg(theme::PANEL_BG),
        ));
    }

    spans
}

fn filled_block_count(width: usize, ratio: f64) -> usize {
    ((width as f64) * ratio.clamp(0.0, 1.0))
        .round()
        .min(width as f64) as usize
}

#[cfg(test)]
mod tests {
    use super::filled_block_count;

    #[test]
    fn block_meter_uses_available_width() {
        assert_eq!(filled_block_count(8, 0.5), 4);
        assert_eq!(filled_block_count(9, 0.5), 5);
    }

    #[test]
    fn block_meter_clamps_ratio() {
        assert_eq!(filled_block_count(7, -1.0), 0);
        assert_eq!(filled_block_count(7, 2.0), 7);
    }
}
