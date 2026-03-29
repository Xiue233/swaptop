mod action;
mod app;
mod event;
mod metrics;
mod process_control;
mod state;
mod tui;
mod ui;

use std::error::Error;

use action::map_event_to_action;
use app::App;
use metrics::create_backend;
use tui::Tui;

fn main() -> Result<(), Box<dyn Error>> {
    let mut backend = create_backend();
    let mut app = App::new(backend.platform(), backend.capabilities());
    app.refresh(&mut *backend)?;

    let mut tui = Tui::new()?;

    while app.is_running() {
        tui.draw(&app)?;

        let event = event::next_event(app.tick_rate())?;
        if let Some(action) = map_event_to_action(event) {
            let should_tick_refresh = matches!(action, action::Action::Tick)
                && app.needs_refresh()
                && !app.has_pending_kill_confirmation();
            let should_manual_refresh = matches!(action, action::Action::RefreshNow)
                && !app.has_pending_kill_confirmation();

            if should_tick_refresh {
                if let Err(error) = app.refresh(&mut *backend) {
                    app.set_error(format!("refresh failed: {error}"));
                }
            }

            app.update(action);

            if should_manual_refresh {
                if let Err(error) = app.refresh(&mut *backend) {
                    app.set_error(format!("refresh failed: {error}"));
                }
            }

            if let Some(target) = app.take_pending_kill() {
                match process_control::kill_process(target.pid()) {
                    Ok(()) => {
                        let refresh_error = app.refresh(&mut *backend).err();
                        app.mark_kill_success(&target);
                        if let Some(error) = refresh_error {
                            app.set_error(format!("refresh failed after kill: {error}"));
                        }
                    }
                    Err(error) => app.mark_kill_failure(&target, error.to_string()),
                }
            }
        }
    }

    tui.restore()?;
    Ok(())
}
