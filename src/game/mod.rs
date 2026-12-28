//! What we know about the game: the account being scanned, what each panel lists, and the VS
//! week everything belongs to. `view` keeps game messages and mail results. `tasks` keeps the
//! secret tasks seen on the world map, and `trucks` the trucks driving across it. `season` keeps
//! the servers in the season group, and `rankings` each server's hero power ranking.

pub mod account;
pub mod battle;
pub mod panel;
pub mod rankings;
pub mod season;
pub mod tasks;
pub mod trucks;
pub mod view;
pub mod week;
