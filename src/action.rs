use crate::event::Event;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Tick,
    Quit,
    RefreshNow,
    PromptKill,
    ConfirmKill,
    CancelKill,
    MoveUp,
    MoveDown,
    SelectFirst,
    SelectLast,
    SortByMemory,
    SortByName,
    SortBySwap,
    SortByDiskPressure,
}

pub fn map_event_to_action(event: Event) -> Option<Action> {
    use crossterm::event::KeyCode;

    match event {
        Event::Tick => Some(Action::Tick),
        Event::Resize => None,
        Event::Mouse => None,
        Event::Key(key) => match key.code {
            KeyCode::Char('q') => Some(Action::Quit),
            KeyCode::Char('r') => Some(Action::RefreshNow),
            KeyCode::Enter => Some(Action::PromptKill),
            KeyCode::Char('y') => Some(Action::ConfirmKill),
            KeyCode::Esc => Some(Action::CancelKill),
            KeyCode::Down | KeyCode::Char('j') => Some(Action::MoveDown),
            KeyCode::Up | KeyCode::Char('k') => Some(Action::MoveUp),
            KeyCode::Home | KeyCode::Char('g') => Some(Action::SelectFirst),
            KeyCode::End | KeyCode::Char('G') => Some(Action::SelectLast),
            KeyCode::Char('m') => Some(Action::SortByMemory),
            KeyCode::Char('n') => Some(Action::SortByName),
            KeyCode::Char('z') => Some(Action::SortBySwap),
            KeyCode::Char('s') => Some(Action::SortByDiskPressure),
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use crate::event::Event;

    use super::{Action, map_event_to_action};

    #[test]
    fn enter_maps_to_prompt_kill() {
        let action = map_event_to_action(Event::Key(KeyEvent::new(
            KeyCode::Enter,
            KeyModifiers::NONE,
        )));

        assert_eq!(action, Some(Action::PromptKill));
    }

    #[test]
    fn confirmation_keys_map_to_kill_actions() {
        let confirm = map_event_to_action(Event::Key(KeyEvent::new(
            KeyCode::Char('y'),
            KeyModifiers::NONE,
        )));
        let cancel =
            map_event_to_action(Event::Key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)));

        assert_eq!(confirm, Some(Action::ConfirmKill));
        assert_eq!(cancel, Some(Action::CancelKill));
    }
}
