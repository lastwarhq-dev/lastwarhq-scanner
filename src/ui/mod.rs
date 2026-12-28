//! The status window: `window` is the Win32 window itself, `status` turns the shared state
//! into what it shows, and `paint` draws that. `log` is the debug log window, and
//! `tasks_window` the secret tasks map, with its content from `tasks`, and `trucks_window` the
//! trucks map, with its content from `trucks`, and `season_window` the season group's servers,
//! with its content from `season`; all four open from it. `ranking_window` is one server's hero
//! power ranking, with its content from `ranking`, and `graph_window` one or every server's as a
//! graph, with its content from `graph`; both open from the season window. `dock` keeps the status
//! window and the maps docked beside the game window, and the season window under the status one.

pub mod dock;
pub mod graph;
pub mod graph_window;
pub mod log;
pub mod paint;
pub mod ranking;
pub mod ranking_window;
pub mod season;
pub mod season_window;
pub mod status;
pub mod tasks;
pub mod tasks_window;
pub mod trucks;
pub mod trucks_window;
pub mod window;
