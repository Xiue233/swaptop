use std::{io, time::Duration};

use crossterm::event::{self, Event as CrosstermEvent, KeyEvent, KeyEventKind};

#[derive(Debug, Clone, Copy)]
pub enum Event {
    Tick,
    Key(KeyEvent),
    Mouse,
    Resize,
}

pub fn next_event(timeout: Duration) -> io::Result<Event> {
    if !event::poll(timeout)? {
        return Ok(Event::Tick);
    }

    Ok(map_crossterm_event(event::read()?))
}

fn map_crossterm_event(event: CrosstermEvent) -> Event {
    match event {
        CrosstermEvent::Key(key)
            if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) =>
        {
            Event::Key(key)
        }
        CrosstermEvent::Key(_) => Event::Tick,
        CrosstermEvent::Mouse(_mouse) => Event::Mouse,
        CrosstermEvent::Resize(_width, _height) => Event::Resize,
        CrosstermEvent::FocusLost => Event::Tick,
        CrosstermEvent::FocusGained => Event::Tick,
        CrosstermEvent::Paste(_) => Event::Tick,
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::{
        Event as CrosstermEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
    };

    use super::{Event, map_crossterm_event};

    #[test]
    fn repeat_keys_are_treated_as_input() {
        let mut key = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
        key.kind = KeyEventKind::Repeat;
        let mapped = map_crossterm_event(CrosstermEvent::Key(key));

        assert!(matches!(mapped, Event::Key(key) if key.kind == KeyEventKind::Repeat));
    }
}
