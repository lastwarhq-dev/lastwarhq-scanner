//! What the hero power window shows, built from the shared state. Kept apart from the window so
//! it can be tested without one.

use crate::game::rankings::{Player, Rankings};
use crate::ui::trucks::power_text;

/// Player lines shown at once; the list scrolls to the rest.
pub const MAX_PLAYERS: usize = 20;

#[derive(Debug, Clone, PartialEq)]
pub struct RankingScreen {
    pub title: String,
    /// The players' hero power together and when the ranking was seen, or what to open to see it.
    pub summary: String,
    /// In the ranking's order. Empty until the game has shown the server's ranking.
    pub lines: Vec<PlayerLine>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlayerLine {
    pub rank: usize,
    /// The alliance's tag; empty for a player in none.
    pub alliance: String,
    pub name: String,
    pub power: String,
}

/// A server's hero power in billions: "32.75B".
pub fn total_text(total: i64) -> String {
    format!("{:.2}B", total as f64 / 1_000_000_000.0)
}

/// The window's content, for `server`.
pub fn ranking_screen(rankings: &Rankings, server: u32) -> RankingScreen {
    let Some(ranking) = rankings.server(server) else {
        return RankingScreen {
            title: format!("Server {server} · hero power"),
            summary: "Open this server's hero power ranking in the game".to_string(),
            lines: Vec::new(),
        };
    };
    let line = |p: &Player| PlayerLine {
        rank: p.rank,
        alliance: p.alliance.clone().unwrap_or_default(),
        name: p.name.clone(),
        power: power_text(p.hero_power),
    };
    let secs = ranking.time.as_secs();
    RankingScreen {
        title: format!(
            "Server {server} · top {} by hero power",
            ranking.players.len()
        ),
        summary: format!(
            "{} together · seen {:02}:{:02} UTC",
            total_text(ranking.total()),
            secs / 3600 % 24,
            secs / 60 % 60
        ),
        lines: ranking.players.iter().map(line).collect(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::game::rankings::{RANKING, tests::ranking};

    #[test]
    fn the_window_lists_the_server_s_players() {
        let mut rankings = Rankings::default();
        let screen = ranking_screen(&rankings, 901);
        assert_eq!(screen.title, "Server 901 · hero power");
        assert!(screen.lines.is_empty());

        let players = [("A", Some("AAA"), 1_234_560_000), ("B", None, 200_000_000)];
        // Saturday 2026-10-03 10:05 UTC.
        let time = Duration::from_secs(1_791_021_600 + 5 * 60);
        rankings.apply(RANKING, &ranking(901, &players), time);
        let screen = ranking_screen(&rankings, 901);
        assert_eq!(screen.title, "Server 901 · top 2 by hero power");
        assert_eq!(screen.summary, "1.43B together · seen 10:05 UTC");
        let lines: Vec<_> = screen
            .lines
            .iter()
            .map(|l| {
                let (tag, name) = (l.alliance.as_str(), l.name.as_str());
                (l.rank, tag, name, l.power.as_str())
            })
            .collect();
        assert_eq!(lines, [(1, "AAA", "A", "1234.6M"), (2, "", "B", "200.0M")]);
        // Another server's ranking hasn't been seen.
        assert!(ranking_screen(&rankings, 902).lines.is_empty());
    }
}
