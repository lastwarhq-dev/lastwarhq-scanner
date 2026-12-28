//! What the graph window shows, built from the shared state: hero power by place in the
//! ranking, for one server or for the whole season group. Kept apart from the window so it can
//! be tested without one.

use std::cmp::Reverse;

use crate::game::rankings::{Ranking, Rankings};
use crate::game::season::Season;
use crate::ui::ranking::total_text;
use crate::ui::season::servers_text;
use crate::ui::trucks::power_text;

/// Whose rankings the graph shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    Server(u32),
    /// Every server in the season group whose ranking has been seen.
    All,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphScreen {
    pub title: String,
    /// Under the title, while no place is pointed at.
    pub caption: String,
    /// Several servers are compared, so they are listed beside the graph.
    pub compare: bool,
    /// Highest hero power together first.
    pub lines: Vec<GraphLine>,
}

/// One server's line.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphLine {
    pub server: u32,
    /// The server the account's base is on.
    pub home: bool,
    /// Which of the line colours it has: the same in every graph, whatever is loaded.
    pub color: usize,
    /// The players' hero power together.
    pub total: String,
    /// By place, best first.
    pub points: Vec<Point>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// The place in the ranking, from 1.
    pub rank: usize,
    pub power: i64,
    /// The player, as `[TAG] Name`.
    pub player: String,
}

impl GraphLine {
    pub fn at(&self, rank: usize) -> Option<&Point> {
        self.points.iter().find(|p| p.rank == rank)
    }
}

impl GraphScreen {
    /// The last place any line reaches; 0 without lines.
    pub fn ranks(&self) -> usize {
        let last = |l: &GraphLine| l.points.last().map(|p| p.rank);
        self.lines.iter().filter_map(last).max().unwrap_or(0)
    }

    /// The hero power axis: round numbers around every point. `None` without lines.
    pub fn axis(&self) -> Option<Axis> {
        let powers = || self.lines.iter().flat_map(|l| &l.points).map(|p| p.power);
        Some(axis(powers().min()?, powers().max()?))
    }

    /// The caption while the place `rank` is pointed at: on one server's graph, who holds it.
    pub fn caption_at(&self, rank: usize) -> String {
        match self.lines.as_slice() {
            [line] if !self.compare => match line.at(rank) {
                // The name comes last: one written right to left would reorder what follows.
                Some(p) => format!("Rank {rank} · {} · {}", power_text(p.power), p.player),
                None => format!("Rank {rank}"),
            },
            _ => self.caption.clone(),
        }
    }
}

/// A power axis from `bottom` to `top`, marked every `step`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axis {
    pub bottom: f64,
    pub top: f64,
    pub step: f64,
}

/// An axis around `min` to `max` marked in steps of 1, 2 or 5 and zeros, a million at least.
fn axis(min: i64, max: i64) -> Axis {
    let (min, max) = (min as f64, max as f64);
    let rough = ((max - min) / 6.0).max(1_000_000.0);
    let unit = 10f64.powf(rough.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .map(|m| m * unit)
        .into_iter()
        .find(|s| *s >= rough)
        .unwrap_or(10.0 * unit);
    let bottom = (min / step).floor() * step;
    let top = (max / step).ceil() * step;
    Axis {
        bottom,
        top: if top > bottom { top } else { bottom + step },
        step,
    }
}

/// The line colour of `server`: the first is the account's own server's, `home`, and the others
/// follow by number, so a server keeps its colour as rankings load.
fn color(season: &Season, server: u32, home: Option<u32>) -> usize {
    let servers = season.servers();
    let home = home.filter(|h| servers.iter().any(|s| s.number == *h));
    if home == Some(server) {
        return 0;
    }
    let before = servers
        .iter()
        .filter(|s| s.number < server && Some(s.number) != home)
        .count();
    before + usize::from(home.is_some())
}

/// The window's content; `home` is the server the account's base is on.
pub fn graph_screen(
    season: &Season,
    rankings: &Rankings,
    home: Option<u32>,
    subject: Subject,
) -> GraphScreen {
    let line = |server: u32, ranking: &Ranking| GraphLine {
        server,
        home: Some(server) == home,
        color: color(season, server, home),
        total: total_text(ranking.total()),
        points: ranking
            .players
            .iter()
            .map(|p| Point {
                rank: p.rank,
                power: p.hero_power,
                player: match &p.alliance {
                    Some(tag) => format!("[{tag}] {}", p.name),
                    None => p.name.clone(),
                },
            })
            .collect(),
    };
    match subject {
        Subject::Server(server) => {
            let lines: Vec<GraphLine> = rankings
                .server(server)
                .map(|r| line(server, r))
                .into_iter()
                .collect();
            GraphScreen {
                title: format!("Server {server} · hero power by rank"),
                caption: match lines.first() {
                    Some(l) => format!("{} together · point at the graph for a player", l.total),
                    None => "Open this server's hero power ranking in the game".to_string(),
                },
                compare: false,
                lines,
            }
        }
        Subject::All => {
            let mut ranked: Vec<(u32, &Ranking)> = season
                .servers()
                .iter()
                .filter_map(|s| Some((s.number, rankings.server(s.number)?)))
                .collect();
            ranked.sort_by_key(|(server, r)| (Reverse(r.total()), *server));
            let (loaded, all) = (ranked.len(), season.servers().len());
            GraphScreen {
                title: "All servers · hero power by rank".to_string(),
                caption: match loaded {
                    0 => "Open the servers' hero power rankings in the game".to_string(),
                    n if n < all => format!("{n} of {} loaded", servers_text(all)),
                    _ => "Point at the graph to compare the servers at a rank".to_string(),
                },
                compare: true,
                lines: ranked.into_iter().map(|(s, r)| line(s, r)).collect(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::game::rankings::{RANKING, tests::ranking};
    use crate::game::season::{OVERVIEW, tests::overview};

    fn group() -> (Season, Rankings) {
        let mut season = Season::default();
        let servers = ["901", "902", "903", "904"].map(|s| (s, None));
        season.apply(OVERVIEW, &overview(&servers));
        let mut rankings = Rankings::default();
        for (server, best) in [(901, 100_000_000), (903, 300_000_000), (905, 900_000_000)] {
            let players = [("A", Some("AAA"), best), ("B", None, best / 2)];
            rankings.apply(RANKING, &ranking(server, &players), Duration::ZERO);
        }
        (season, rankings)
    }

    #[test]
    fn all_servers_are_compared_strongest_first() {
        let (season, rankings) = group();
        let screen = graph_screen(&season, &rankings, Some(903), Subject::All);
        assert_eq!(screen.caption, "2 of 4 servers loaded");
        // 905 isn't in the group.
        let lines: Vec<_> = screen
            .lines
            .iter()
            .map(|l| (l.server, l.home, l.color, l.total.as_str()))
            .collect();
        assert_eq!(lines, [(903, true, 0, "0.45B"), (901, false, 1, "0.15B")]);
        assert_eq!(screen.ranks(), 2);
        assert_eq!(screen.lines[1].at(2).unwrap().power, 50_000_000);
        assert_eq!(screen.lines[1].at(3), None);
        // The list beside the graph has the place pointed at, not the caption.
        assert_eq!(screen.caption_at(1), screen.caption);
    }

    #[test]
    fn a_server_keeps_its_colour() {
        let (season, _) = group();
        let colors = |home| [901, 902, 903, 904].map(|s| color(&season, s, home));
        assert_eq!(colors(Some(903)), [1, 2, 0, 3]);
        assert_eq!(colors(Some(901)), [0, 1, 2, 3]);
        // The account's server is unknown, or in another group.
        assert_eq!(colors(None), [0, 1, 2, 3]);
        assert_eq!(colors(Some(999)), [0, 1, 2, 3]);
    }

    #[test]
    fn one_server_names_the_player_pointed_at() {
        let (season, rankings) = group();
        let screen = graph_screen(&season, &rankings, None, Subject::Server(901));
        assert_eq!(screen.lines.len(), 1);
        assert_eq!(screen.caption_at(1), "Rank 1 · 100.0M · [AAA] A");
        assert_eq!(screen.caption_at(2), "Rank 2 · 50.0M · B");
        let screen = graph_screen(&season, &rankings, None, Subject::Server(902));
        assert!(screen.lines.is_empty());
        assert_eq!((screen.ranks(), screen.axis()), (0, None));
    }

    #[test]
    fn the_axis_has_round_numbers_around_the_powers() {
        let of = |min, max| {
            let a = axis(min, max);
            (a.bottom / 1e6, a.top / 1e6, a.step / 1e6)
        };
        assert_eq!(of(146_398_005, 292_753_025), (100.0, 300.0, 50.0));
        assert_eq!(of(0, 60_000_000), (0.0, 60.0, 10.0));
        // One power only, on a mark.
        assert_eq!(of(5_000_000, 5_000_000), (5.0, 6.0, 1.0));
        let huge = axis(0, i64::MAX);
        assert!((huge.top - huge.bottom) / huge.step <= 10.0);
    }
}
