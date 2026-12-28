//! Each server's hero power ranking: its top 200 players by Total Hero Power, as the game's
//! ranking lists them.
//!
//! `rank.get` brings any of the game's rankings, one server's at a time and whole; its `type`
//! says which. Only the hero power one is kept, the newest for each server.

use std::collections::HashMap;
use std::time::Duration;

use crate::protocol::sfs::Value;

/// The command that brings a ranking.
pub(crate) const RANKING: &str = "rank.get";
/// The `type` of the hero power ranking.
const HERO_POWER: i64 = 13;

#[derive(Debug, Default)]
pub struct Rankings {
    servers: HashMap<u32, Ranking>,
}

/// One server's hero power ranking.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranking {
    /// When it was seen, on the game server's clock.
    pub time: Duration,
    /// In the game's order, highest first.
    pub players: Vec<Player>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    /// The place in the ranking, from 1.
    pub rank: usize,
    pub name: String,
    /// The tag of the player's alliance, if they are in one.
    pub alliance: Option<String>,
    pub hero_power: i64,
}

impl Ranking {
    /// The players' hero power added up.
    pub fn total(&self) -> i64 {
        self.players
            .iter()
            .fold(0, |sum, p| sum.saturating_add(p.hero_power))
    }
}

impl Rankings {
    /// Takes in a message seen at `time`. Returns false for one that isn't a hero power
    /// ranking, or lists nobody, which changes nothing.
    pub fn apply(&mut self, command: &str, data: &Value, time: Duration) -> bool {
        if command != RANKING || int(data, "type") != Some(HERO_POWER) {
            return false;
        }
        let Some(server) = int(data, "serverId")
            .and_then(|s| u32::try_from(s).ok())
            .filter(|s| *s > 0)
        else {
            return false;
        };
        // An entry that can't be read is left out, and those after it keep their places.
        let players: Vec<Player> = data
            .get("serverRanking")
            .and_then(Value::as_array)
            .unwrap_or_default()
            .iter()
            .enumerate()
            .filter_map(|(i, entry)| player(i + 1, entry))
            .collect();
        if players.is_empty() {
            return false;
        }
        self.servers.insert(server, Ranking { time, players });
        true
    }

    /// The newest ranking seen for `server`.
    pub fn server(&self, server: u32) -> Option<&Ranking> {
        self.servers.get(&server)
    }
}

fn int(value: &Value, key: &str) -> Option<i64> {
    value.get(key)?.as_i64()
}

fn player(rank: usize, entry: &Value) -> Option<Player> {
    let text = |key| entry.get(key)?.as_str().map(str::to_string);
    Some(Player {
        rank,
        name: text("name")?,
        alliance: text("abbr").filter(|tag| !tag.is_empty()),
        hero_power: int(entry, "heroPower").filter(|p| *p >= 0)?,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn obj(entries: Vec<(&str, Value)>) -> Value {
        Value::Object(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    /// A ranking of `kind` for `server`: each player's name, alliance tag and hero power.
    fn ranking_of(kind: i32, server: i32, players: &[(&str, Option<&str>, i32)]) -> Value {
        let players = players
            .iter()
            .map(|(name, tag, power)| {
                let mut entry = vec![
                    ("name", Value::Str((*name).into())),
                    ("heroPower", Value::Int(*power)),
                ];
                entry.extend(tag.map(|t| ("abbr", Value::Str(t.into()))));
                obj(entry)
            })
            .collect();
        obj(vec![
            ("serverRanking", Value::Array(players)),
            ("type", Value::Int(kind)),
            ("serverId", Value::Int(server)),
        ])
    }

    /// A hero power ranking for `server`.
    pub(crate) fn ranking(server: i32, players: &[(&str, Option<&str>, i32)]) -> Value {
        ranking_of(HERO_POWER as i32, server, players)
    }

    const T: Duration = Duration::from_secs(1_791_021_600);

    #[test]
    fn each_server_keeps_its_newest_ranking() {
        let mut rankings = Rankings::default();
        let old = ranking(901, &[("Old", None, 1)]);
        assert!(rankings.apply(RANKING, &old, T));
        let first = ranking(901, &[("A", Some("AAA"), 300), ("B", None, 200)]);
        let later = T + Duration::from_secs(60);
        assert!(rankings.apply(RANKING, &first, later));
        assert!(rankings.apply(RANKING, &ranking(902, &[("C", Some(""), 100)]), T));

        let seen = rankings.server(901).unwrap();
        assert_eq!((seen.time, seen.total()), (later, 500));
        let players: Vec<_> = seen
            .players
            .iter()
            .map(|p| (p.rank, p.name.as_str(), p.alliance.as_deref(), p.hero_power))
            .collect();
        assert_eq!(players, [(1, "A", Some("AAA"), 300), (2, "B", None, 200)]);
        assert_eq!(rankings.server(902).unwrap().players[0].alliance, None);
        assert_eq!(rankings.server(903), None);
    }

    #[test]
    fn an_unreadable_player_leaves_a_gap() {
        let mut data = ranking(901, &[("A", None, 300), ("B", None, 200), ("C", None, 100)]);
        let Value::Object(entries) = &mut data else {
            unreachable!()
        };
        let Value::Array(players) = &mut entries[0].1 else {
            unreachable!()
        };
        players[1] = obj(vec![("name", Value::Str("B".into()))]);
        let mut rankings = Rankings::default();
        assert!(rankings.apply(RANKING, &data, T));
        let players = &rankings.server(901).unwrap().players;
        let ranks: Vec<_> = players.iter().map(|p| p.rank).collect();
        assert_eq!(ranks, [1, 3]);
    }

    #[test]
    fn other_messages_change_nothing() {
        let mut rankings = Rankings::default();
        let players = [("A", None, 300)];
        assert!(!rankings.apply("al.rank", &ranking(901, &players), T));
        for data in [
            ranking_of(1, 901, &players),
            ranking(0, &players),
            ranking(-1, &players),
            ranking(901, &[]),
            obj(vec![]),
        ] {
            assert!(!rankings.apply(RANKING, &data, T), "{data:?}");
        }
        assert_eq!(rankings.server(901), None);
    }
}
