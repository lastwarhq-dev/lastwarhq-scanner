//! What the season window shows, built from the shared state. Kept apart from the window so it
//! can be tested without one.

use std::cmp::Reverse;
use std::time::Duration;

use crate::game::rankings::{Ranking, Rankings};
use crate::game::season::{Season, Server};
use crate::ui::ranking::total_text;

/// Server lines shown at once; the list scrolls to the rest. A season group has 8 servers.
pub const MAX_SERVERS: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub struct SeasonScreen {
    pub title: String,
    /// The servers whose ranking has been seen, by the hero power in it, highest first, then
    /// the others by number. Empty until the game has shown the season overview.
    pub lines: Vec<ServerLine>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ServerLine {
    pub server: u32,
    /// The king, as `[TAG] Name`.
    pub king: Option<String>,
    /// The server the account's base is on.
    pub home: bool,
    /// The hero power of the players in the server's ranking together, once it has been seen.
    pub power: Option<String>,
}

/// "8 servers".
pub fn servers_text(count: usize) -> String {
    match count {
        1 => "1 server".to_string(),
        n => format!("{n} servers"),
    }
}

/// A time left: "13d 22h", "22h 45m" in the last day, "45m" in the last hour.
pub fn left_text(left: Duration) -> String {
    let minutes = left.as_secs() / 60;
    match (minutes / 1440, minutes / 60 % 24, minutes % 60) {
        (0, 0, m) => format!("{m}m"),
        (0, h, m) => format!("{h}h {m}m"),
        (d, h, _) => format!("{d}d {h}h"),
    }
}

/// The window's content at `now` on the game server's clock; `home` is the server the account's
/// base is on.
pub fn season_screen(
    season: &Season,
    rankings: &Rankings,
    home: Option<u32>,
    now: Duration,
) -> SeasonScreen {
    let mut servers: Vec<(&Server, Option<i64>)> = season
        .servers()
        .iter()
        .map(|s| (s, rankings.server(s.number).map(Ranking::total)))
        .collect();
    servers.sort_by_key(|(s, total)| (total.is_none(), Reverse(*total), s.number));
    let lines: Vec<ServerLine> = servers
        .into_iter()
        .map(|(s, total)| ServerLine {
            server: s.number,
            king: s.king.as_ref().map(|k| match &k.alliance {
                Some(tag) => format!("[{tag}] {}", k.name),
                None => k.name.clone(),
            }),
            home: Some(s.number) == home,
            power: total.map(total_text),
        })
        .collect();
    let mut title = "Season".to_string();
    if !lines.is_empty() {
        title.push_str(&format!(" · {}", servers_text(lines.len())));
    }
    if let Some(left) = season.starts_in(now) {
        title.push_str(&format!(" · starts in {}", left_text(left)));
    }
    SeasonScreen { title, lines }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::rankings::{RANKING, tests::ranking};
    use crate::game::season::{
        OVERVIEW, PRE_TASKS,
        tests::{overview, pre_tasks},
    };

    /// Monday 2026-12-28 03:15 UTC, the first day of a pre-season.
    const NOW: Duration = Duration::from_secs(1_798_427_700);

    #[test]
    fn the_title_counts_down_to_the_season() {
        let mut season = Season::default();
        season.apply(PRE_TASKS, &pre_tasks(&[1_798_423_200]));
        let title =
            |season: &Season, now| season_screen(season, &Rankings::default(), None, now).title;
        assert_eq!(title(&season, NOW), "Season · starts in 13d 22h");
        season.apply(OVERVIEW, &overview(&[("901", None), ("902", None)]));
        assert_eq!(
            title(&season, NOW),
            "Season · 2 servers · starts in 13d 22h"
        );
        let started = NOW + Duration::from_secs(14 * 86_400);
        assert_eq!(title(&season, started), "Season · 2 servers");
    }

    #[test]
    fn time_left_is_in_its_two_largest_units() {
        let text = |minutes: u64| left_text(Duration::from_secs(minutes * 60 + 59));
        assert_eq!(text(13 * 1440 + 22 * 60 + 45), "13d 22h");
        assert_eq!(text(1440), "1d 0h");
        assert_eq!(text(22 * 60 + 45), "22h 45m");
        assert_eq!(text(45), "45m");
        assert_eq!(text(0), "0m");
    }

    #[test]
    fn the_window_lists_each_server_with_its_king() {
        let mut season = Season::default();
        let mut rankings = Rankings::default();
        let screen = season_screen(&season, &rankings, Some(902), NOW);
        assert_eq!(screen.title, "Season");
        assert!(screen.lines.is_empty());

        season.apply(
            OVERVIEW,
            &overview(&[
                ("902", Some(("Second", "BBB"))),
                ("901", Some(("First", ""))),
                ("903", None),
            ]),
        );
        let players = [("A", None, 2_000_000_000), ("B", None, 500_000_000)];
        rankings.apply(RANKING, &ranking(903, &players), Duration::ZERO);
        let screen = season_screen(&season, &rankings, Some(902), NOW);
        assert_eq!(screen.title, "Season · 3 servers");
        let lines: Vec<_> = screen
            .lines
            .iter()
            .map(|l| (l.server, l.king.as_deref(), l.home, l.power.as_deref()))
            .collect();
        assert_eq!(
            lines,
            [
                (903, None, false, Some("2.50B")),
                (901, Some("First"), false, None),
                (902, Some("[BBB] Second"), true, None),
            ]
        );

        // Once they are all in, the strongest comes first.
        for (server, power) in [(901, 1_000_000_000), (902, 2_000_000_000)] {
            let list = ranking(server, &[("C", None, power), ("D", None, power / 2)]);
            rankings.apply(RANKING, &list, Duration::ZERO);
        }
        let screen = season_screen(&season, &rankings, Some(902), NOW);
        let order: Vec<_> = screen.lines.iter().map(|l| l.server).collect();
        assert_eq!(order, [902, 903, 901]);
    }
}
