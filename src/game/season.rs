//! The season group: the servers the season's overview lists, each with its king.
//!
//! `get.cross.server.king.info` brings the overview: `serverInfo` and `serverKing`, objects
//! keyed by server number. A newer overview replaces the last one whole.
//!
//! `view.season.pre.task` lists the tasks of the days before a season, each with the start of
//! its day. The season starts [`PRE_SEASON`] after the first; no message seen gives the start
//! itself.

use std::time::Duration;

use crate::protocol::sfs::Value;

/// The season overview's command.
pub(crate) const OVERVIEW: &str = "get.cross.server.king.info";

/// The command that brings the pre-season tasks.
pub(crate) const PRE_TASKS: &str = "view.season.pre.task";

/// From the first pre-season task's day to the start of the season, as in the one pre-season
/// seen: the game's own countdown ended then.
const PRE_SEASON: Duration = Duration::from_secs(14 * 86_400);

/// The highest server number taken from a message.
const MAX_SERVER: u32 = 99_999;

#[derive(Debug, Default)]
pub struct Season {
    servers: Vec<Server>,
    /// The first day of the pre-season tasks, once they have been seen.
    pre_season: Option<Duration>,
}

/// A server in the season group.
#[derive(Debug, Clone, PartialEq)]
pub struct Server {
    pub number: u32,
    /// `None` if the overview names no king for it.
    pub king: Option<King>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct King {
    pub name: String,
    /// The tag of the king's alliance.
    pub alliance: Option<String>,
}

impl Season {
    /// Takes in a message. Returns false for one that is neither a season overview nor the
    /// pre-season tasks, or that lists nothing, which changes nothing.
    pub fn apply(&mut self, command: &str, data: &Value) -> bool {
        match command {
            OVERVIEW => self.apply_overview(data),
            PRE_TASKS => self.apply_pre_tasks(data),
            _ => false,
        }
    }

    fn apply_overview(&mut self, data: &Value) -> bool {
        let Some(Value::Object(info)) = data.get("serverInfo") else {
            return false;
        };
        let kings = data.get("serverKing");
        let mut servers: Vec<Server> = info
            .iter()
            .filter_map(|(key, _)| {
                let number = key.parse().ok()?;
                (1..=MAX_SERVER).contains(&number).then(|| Server {
                    number,
                    king: kings.and_then(|k| k.get(key)).and_then(king),
                })
            })
            .collect();
        if servers.is_empty() {
            return false;
        }
        servers.sort_by_key(|s| s.number);
        servers.dedup_by_key(|s| s.number);
        self.servers = servers;
        true
    }

    fn apply_pre_tasks(&mut self, data: &Value) -> bool {
        let first = data
            .get("seasonPreTaskArr")
            .and_then(Value::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|task| task.get("dayTime")?.as_i64())
            .filter(|ms| *ms > 0)
            .min();
        let Some(first) = first else {
            return false;
        };
        self.pre_season = Some(Duration::from_millis(first as u64));
        true
    }

    /// How long until the next season starts, at `now` on the game server's clock. `None` once
    /// it has started, or while no pre-season has been seen.
    pub fn starts_in(&self, now: Duration) -> Option<Duration> {
        let start = self.pre_season?.saturating_add(PRE_SEASON);
        start.checked_sub(now).filter(|left| !left.is_zero())
    }

    /// The servers in the group, by number. Empty until the overview has been seen.
    pub fn servers(&self) -> &[Server] {
        &self.servers
    }
}

fn king(entry: &Value) -> Option<King> {
    let text = |key| {
        let text = entry.get(key)?.as_str()?;
        (!text.is_empty()).then(|| text.to_string())
    };
    Some(King {
        name: text("name")?,
        alliance: text("allianceAbbr"),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn obj(entries: Vec<(&str, Value)>) -> Value {
        Value::Object(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    fn text(s: &str) -> Value {
        Value::Str(s.into())
    }

    /// A season overview listing `servers`, each with its king's name and alliance tag, if it
    /// has a king.
    pub(crate) fn overview(servers: &[(&str, Option<(&str, &str)>)]) -> Value {
        let info = servers
            .iter()
            .map(|(server, _)| (*server, obj(vec![("cfgId", text("511000"))])))
            .collect();
        let kings = servers
            .iter()
            .filter_map(|(server, king)| {
                let (name, abbr) = (*king)?;
                let king = obj(vec![("name", text(name)), ("allianceAbbr", text(abbr))]);
                Some((*server, king))
            })
            .collect();
        obj(vec![("serverInfo", obj(info)), ("serverKing", obj(kings))])
    }

    /// Pre-season tasks, one for each of `days`, given by their start in seconds.
    pub(crate) fn pre_tasks(days: &[u64]) -> Value {
        let tasks = days
            .iter()
            .map(|day| obj(vec![("dayTime", Value::Long(*day as i64 * 1000))]))
            .collect();
        obj(vec![("seasonPreTaskArr", Value::Array(tasks))])
    }

    #[test]
    fn the_season_starts_two_weeks_after_the_first_pre_season_day() {
        // Monday 2026-12-28 02:00 UTC; the season starts on Monday 2027-01-11 at 02:00.
        const FIRST: u64 = 1_798_423_200;
        const START: u64 = 1_799_632_800;
        let at = Duration::from_secs;
        let mut season = Season::default();
        assert_eq!(season.starts_in(at(FIRST)), None);
        assert!(!season.apply(PRE_TASKS, &pre_tasks(&[])));
        // In any order.
        let days = [FIRST + 86_400, FIRST, FIRST + 2 * 86_400];
        assert!(season.apply(PRE_TASKS, &pre_tasks(&days)));
        assert_eq!(season.starts_in(at(FIRST)), Some(at(14 * 86_400)));
        assert_eq!(season.starts_in(at(START - 1)), Some(at(1)));
        assert_eq!(season.starts_in(at(START)), None);
        assert_eq!(season.starts_in(at(START + 86_400)), None);
        // The overview doesn't touch it.
        season.apply(OVERVIEW, &overview(&[("901", None)]));
        assert_eq!(season.starts_in(at(START - 60)), Some(at(60)));
    }

    #[test]
    fn the_overview_lists_the_servers_by_number() {
        let mut season = Season::default();
        assert!(season.servers().is_empty());
        assert!(season.apply(
            OVERVIEW,
            &overview(&[
                ("903", Some(("Third", "CCC"))),
                ("901", Some(("First", ""))),
                ("902", None),
            ])
        ));
        let king = |name: &str, alliance: Option<&str>| {
            Some(King {
                name: name.into(),
                alliance: alliance.map(str::to_string),
            })
        };
        let servers: Vec<_> = season
            .servers()
            .iter()
            .map(|s| (s.number, s.king.clone()))
            .collect();
        assert_eq!(
            servers,
            [
                (901, king("First", None)),
                (902, None),
                (903, king("Third", Some("CCC"))),
            ]
        );
    }

    #[test]
    fn a_newer_overview_replaces_the_last() {
        let mut season = Season::default();
        season.apply(OVERVIEW, &overview(&[("901", None), ("902", None)]));
        assert!(season.apply(OVERVIEW, &overview(&[("903", None)])));
        assert_eq!(season.servers().len(), 1);
        assert_eq!(season.servers()[0].number, 903);
    }

    #[test]
    fn other_messages_change_nothing() {
        let mut season = Season::default();
        season.apply(OVERVIEW, &overview(&[("901", None)]));
        assert!(!season.apply("get.other.server.info", &overview(&[("902", None)])));
        for data in [
            obj(vec![]),
            obj(vec![("serverInfo", text("902"))]),
            // No readable server number.
            overview(&[("x", None), ("0", None), ("100000", None)]),
        ] {
            assert!(!season.apply(OVERVIEW, &data), "{data:?}");
        }
        assert_eq!(season.servers()[0].number, 901);
    }
}
