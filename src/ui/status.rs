//! What the window shows, built from the shared state. Kept apart from the window so it can be
//! tested without one.

use std::time::Duration;

use crate::app::state::{AuthStatus, AuthStep, Install, State, SyncStatus, UpdateStatus};
use crate::capture::pipeline::HEARTBEAT_TIMEOUT;
use crate::game::account::Account;
use crate::game::rankings::Rankings;
use crate::game::season::Season;
use crate::game::tasks::{Rarity, ShinyDay, Task, World};
use crate::game::trucks::{Kind, Trucks};
use crate::game::week::{ds_signups_open, vs_day, vs_ranking_shown};
use crate::sync::{self, Hold};
use crate::ui::season::{left_text, servers_text};
use crate::ui::tasks::shiny_text;
use crate::update::Version;

/// How something is doing, drawn as a coloured circle with a symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Green tick.
    Done,
    /// Grey dots: under way, nothing to do.
    Pending,
    /// Amber exclamation mark: something to open in the game.
    Action,
    /// Red cross.
    Failed,
    /// Blue download arrow, for an update.
    Download,
    /// Grey dash: switched off for now, nothing to do.
    Off,
}

/// The whole window's content.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// The big line at the top, and its mark.
    pub headline: String,
    pub mark: Mark,
    /// The game connection, under the headline, with a dot of the mark's colour.
    pub connection: String,
    pub connection_mark: Mark,
    /// The LastWarHQ sign-in, shown above the data rows; clicking it signs in or out. It
    /// doesn't count towards the headline, which is about the game data.
    pub sign_in: Row,
    /// Alliance, roster, DS sign-ups, CS sign-ups, and Desert Storm and Canyon Storm results.
    pub rows: [Row; 5],
    /// The secret tasks seen on the world map, below the data rows; clicking it opens the
    /// map. It doesn't count towards the headline either.
    pub tasks: Row,
    /// The UR and reindeer trucks seen on the world map, below the secret tasks; clicking it
    /// opens their map. It doesn't count towards the headline either.
    pub trucks: Row,
    /// The servers in the season group, below the trucks; clicking it lists them. It doesn't
    /// count towards the headline either.
    pub season: Row,
    /// What to do about missing VS days, if any are missing.
    pub vs_hint: Option<String>,
    /// Monday to Saturday.
    pub vs_days: [Day; 6],
    pub footer: Footer,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub label: &'static str,
    pub mark: Mark,
    pub text: String,
}

/// A VS day's tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Day {
    Loaded,
    /// Today: still in progress, so there is nothing to load yet.
    Today,
    /// Over but not loaded.
    Missing,
    /// Over, not loaded, and no longer shown in the game.
    Gone,
    /// Later this week.
    Later,
}

/// The line at the bottom: the version, or an update.
#[derive(Debug, Clone, PartialEq)]
pub struct Footer {
    pub mark: Option<Mark>,
    pub text: String,
    /// The update button's label and whether it can be pressed; `None` hides it.
    pub button: Option<(&'static str, bool)>,
}

pub const DAY_NAMES: [&str; 6] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

const IN_SYNC: &str = "In sync";

/// The window's content at `now` (this PC's time). The heartbeat is timed on this PC's clock,
/// like the heartbeat itself; VS days and the Desert Storm weekend follow the game server's.
pub fn screen(state: &State, now: Duration) -> Screen {
    let c = &state.capture;
    let view = &state.view;
    let game_now = state.game_clock(now);

    let (connection, connection_mark) = if !c.running {
        match &c.error {
            Some(err) => (err.clone(), Mark::Failed),
            None => (
                "Approve the Windows admin prompt if one is shown".to_string(),
                Mark::Pending,
            ),
        }
    } else if c.server.is_some() {
        match c.last_heartbeat.map(|t| now.saturating_sub(t)) {
            Some(age) if age <= HEARTBEAT_TIMEOUT => ("Game connected".to_string(), Mark::Done),
            Some(age) => (
                format!("No heartbeat from the game for {}s", age.as_secs()),
                Mark::Pending,
            ),
            None => (
                "Game found · waiting for its heartbeat".to_string(),
                Mark::Pending,
            ),
        }
    } else {
        ("Start the game and log in".to_string(), Mark::Pending)
    };

    let alliance = match view.alliance_id() {
        Some(id) => (Mark::Done, alliance_text(view.account(), id)),
        None => (Mark::Action, "Open the member list".to_string()),
    };
    let roster = match view.roster {
        Some(_) => (Mark::Done, IN_SYNC.to_string()),
        None => (Mark::Action, "Open the member list".to_string()),
    };
    let signups = match view.ds_signups {
        _ if !ds_signups_open(game_now) => (Mark::Off, "Closed until Monday".to_string()),
        Some(_) => (Mark::Done, IN_SYNC.to_string()),
        None => (Mark::Action, "Open the DS participants".to_string()),
    };
    let results = match (&state.mail.loaded, &state.mail.error) {
        // The last read failed: the earlier read's results are kept, but may be out of date.
        (Some(_), Some(err)) => (Mark::Failed, format!("Stale · mail: {err}")),
        (Some(_), None) if view.unattributed_battles() > 0 => {
            (Mark::Action, "Open the member list".to_string())
        }
        (Some(_), None) => (Mark::Done, IN_SYNC.to_string()),
        (None, Some(err)) => (Mark::Failed, format!("Mail: {err}")),
        (None, None) => (Mark::Pending, "Reading mail…".to_string()),
    };
    // Canyon Storm sign-ups open on Saturday for the next week's battles. Once the game lists
    // battles later than the sign-ups held, the panel has moved on to them.
    let open = (Mark::Action, "Open the CS participants".to_string());
    let canyon = match (&view.cs_signups, view.cs_battle_week()) {
        (Some(s), Some(battles)) if battles > s.week && view.cs_week_kept(battles) => open,
        (Some(s), _) if Some(s.week) != view.week() => {
            (Mark::Done, "In sync · next week's battles".to_string())
        }
        (Some(_), _) => (Mark::Done, IN_SYNC.to_string()),
        (None, Some(battles)) if view.cs_week_kept(battles) => open,
        (None, _) => (Mark::Off, "Not seen this week".to_string()),
    };
    let row = |label, (mark, text)| Row { label, mark, text };
    let rows = [
        row("Alliance", alliance),
        row("Roster", roster),
        row("DS sign-ups", signups),
        row("CS sign-ups", canyon),
        row("Storm results", results),
    ];

    let (_, today) = vs_day(game_now);
    let vs_days: [Day; 6] = std::array::from_fn(|d| {
        let day = d as i64 + 1;
        if view.vs_days[d].is_some() {
            Day::Loaded
        } else if day == today {
            Day::Today
        } else if day < today && !vs_ranking_shown(day, today) {
            Day::Gone
        } else if day < today {
            Day::Missing
        } else {
            Day::Later
        }
    });
    let vs_missing = vs_days.contains(&Day::Missing);
    let vs_hint = vs_missing.then(|| "Open the VS day tabs".to_string());

    let (headline, mark) = if !c.running {
        match c.error {
            Some(_) => ("Not capturing", Mark::Failed),
            None => ("Starting capture", Mark::Pending),
        }
    } else if connection_mark != Mark::Done {
        ("Waiting for the game", Mark::Pending)
    } else if rows
        .iter()
        .all(|r| matches!(r.mark, Mark::Done | Mark::Off))
        && !vs_missing
    {
        ("All in sync", Mark::Done)
    } else {
        ("Open the game panels", Mark::Action)
    };

    Screen {
        headline: headline.to_string(),
        mark,
        connection,
        connection_mark,
        sign_in: sign_in_row(
            &state.auth,
            view.alliance_id(),
            &state.sync,
            sync::ready(state),
        ),
        rows,
        tasks: tasks_row(&state.world, game_now, state.home_server()),
        trucks: trucks_row(
            &state.trucks,
            state.world.last_look().map(|l| l.server),
            view.alliance_id(),
        ),
        season: season_row(&state.season, &state.rankings, game_now),
        vs_hint,
        vs_days,
        footer: footer(&state.update, Version::current()),
    }
}

/// The secret tasks row: the server last looked at, where it is in its shiny cycle if known,
/// and how many shiny tasks it can loot there (not counting those it has looted). A shiny day
/// with none found yet is amber: go and scan. The account's own server (`home`) is amber
/// too: it isn't to be looted.
fn tasks_row(world: &World, now: Duration, home: Option<u32>) -> Row {
    let (mark, text) = match world.last_look() {
        None => (Mark::Off, "Click to open the map".to_string()),
        Some(look) if Some(look.server) == home => (
            Mark::Action,
            format!("Server {} · your server, don't loot", look.server),
        ),
        Some(look) => {
            let shiny: Vec<&Task> = world
                .tasks(look.server)
                .filter(|t| t.rarity() == Rarity::Shiny && t.open(now) && !t.mine)
                .collect();
            let ready = shiny.iter().filter(|t| t.lootable(now)).count();
            let day = world.shiny_day(look.server, now);
            let mut text = format!("Server {}", look.server);
            if let Some(day) = day {
                text.push_str(&format!(" · {}", shiny_text(day)));
            }
            let mark = match (ready, shiny.len()) {
                (0, 0) => {
                    text.push_str(" · no shiny seen");
                    if day == Some(ShinyDay::Today) {
                        Mark::Action
                    } else {
                        Mark::Off
                    }
                }
                (0, waiting) => {
                    text.push_str(&format!(" · {waiting} shiny in progress"));
                    Mark::Pending
                }
                (ready, _) => {
                    text.push_str(&format!(" · {ready} shiny to loot"));
                    Mark::Done
                }
            };
            (mark, text)
        }
    };
    Row {
        label: "Secret tasks",
        mark,
        text,
    }
}

/// The trucks row: the server last looked at, and how many reindeer and UR trucks have been
/// seen on it that can still be raided, leaving out our alliance's (`ours`).
fn trucks_row(trucks: &Trucks, server: Option<u32>, ours: Option<&str>) -> Row {
    let (mark, text) = match server {
        None => (Mark::Off, "Click to open the map".to_string()),
        Some(server) => {
            let theirs: Vec<Kind> = trucks
                .trucks(server)
                .filter(|t| ours.is_none() || t.alliance.as_deref() != ours)
                .map(|t| t.kind)
                .collect();
            let reindeer = theirs.iter().filter(|k| **k == Kind::Reindeer).count();
            let ur = theirs.len() - reindeer;
            match (reindeer, ur) {
                (0, 0) => (Mark::Off, format!("Server {server} · none seen yet")),
                (0, ur) => (Mark::Pending, format!("Server {server} · {ur} UR")),
                (reindeer, ur) => (
                    Mark::Done,
                    format!("Server {server} · {reindeer} reindeer · {ur} UR"),
                ),
            }
        }
    };
    Row {
        label: "Trucks",
        mark,
        text,
    }
}

/// The season row: how many servers the season overview listed and how many of their hero power
/// rankings have been seen, or what to open to see them, and in a pre-season, how long until the
/// season starts. Green once every ranking has been seen.
fn season_row(season: &Season, rankings: &Rankings, now: Duration) -> Row {
    let servers = season.servers();
    let ranked = servers
        .iter()
        .filter(|s| rankings.server(s.number).is_some())
        .count();
    let (mark, text) = match (servers.len(), ranked) {
        (0, _) => (Mark::Off, "Open the season overview".to_string()),
        (n, 0) => (Mark::Pending, servers_text(n)),
        (n, ranked) => (
            if ranked == n {
                Mark::Done
            } else {
                Mark::Pending
            },
            format!("{} · {ranked} ranked", servers_text(n)),
        ),
    };
    // The countdown leaves less room for the rest.
    let text = match season.starts_in(now).map(left_text) {
        None => text,
        Some(left) => match (servers.len(), ranked) {
            (0, _) => format!("Starts in {left} · open the overview"),
            (n, 0) => format!("{} · starts in {left}", servers_text(n)),
            (n, ranked) => format!("{ranked} of {n} ranked · starts in {left}"),
        },
    };
    Row {
        label: "Season",
        mark,
        text,
    }
}

/// The LastWarHQ row: who is signed in, or what clicking it does. Once signed in, it also says
/// if the alliance the game shows isn't one the user manages, as that one can't be synced.
fn sign_in_row(
    auth: &AuthStatus,
    alliance: Option<&str>,
    sync: &SyncStatus,
    hold: Result<(), Hold>,
) -> Row {
    let (mark, text) = match (&auth.user, &auth.step) {
        (_, AuthStep::SigningIn) => (Mark::Pending, "Finish signing in in the browser".into()),
        (Some(user), AuthStep::SigningOut) => (Mark::Pending, format!("{user} · signing out")),
        (None, AuthStep::Failed(why)) => (Mark::Failed, format!("{why} · click to sign in")),
        (None, _) => (Mark::Action, "Click to sign in".into()),
        (Some(user), AuthStep::Checking) => (Mark::Pending, format!("{user} · checking")),
        (Some(user), AuthStep::Failed(why)) => (Mark::Failed, format!("{user} · {why}")),
        (Some(user), AuthStep::Idle) => {
            let unmanaged = match (&auth.alliances, alliance) {
                (Some(managed), Some(ours)) => {
                    !managed.iter().any(|id| id.eq_ignore_ascii_case(ours))
                }
                _ => false,
            };
            if sync.uploading {
                (Mark::Pending, format!("{user} · syncing"))
            } else if let Some(why) = &sync.error {
                (Mark::Failed, format!("{user} · sync failed: {why}"))
            } else if unmanaged && sync.synced.is_none() {
                (
                    Mark::Action,
                    format!("{user} · doesn't manage this alliance"),
                )
            } else if let Err(hold) = hold {
                let waiting = match hold {
                    Hold::NoAlliance => "waiting for the alliance",
                    Hold::NoFullRoster | Hold::SignedOut => "waiting for the member list",
                    Hold::NoGameClock => "waiting for the game's clock",
                };
                (Mark::Pending, format!("{user} · {waiting}"))
            } else if let Some(t) = sync.synced {
                let secs = t.as_secs();
                (
                    Mark::Done,
                    format!(
                        "{user} · synced {:02}:{:02} UTC",
                        secs / 3600 % 24,
                        secs / 60 % 60
                    ),
                )
            } else {
                (Mark::Done, user.clone())
            }
        }
    };
    Row {
        label: "LastWarHQ",
        mark,
        text,
    }
}

/// "[ABC] Alliance name", from the account's own messages. The member list carries only the
/// alliance id, so until a name arrives the id stands in.
fn alliance_text(account: Option<&Account>, id: &str) -> String {
    let name = account.and_then(Account::alliance_name);
    let abbr = account.and_then(Account::alliance_abbr);
    match (abbr, name) {
        (Some(abbr), Some(name)) => format!("[{abbr}] {name}"),
        (None, Some(name)) => name.to_string(),
        (Some(abbr), None) => format!("[{abbr}]"),
        (None, None) => id.to_string(),
    }
}

/// The footer for the update status, running version `current`.
fn footer(update: &UpdateStatus, current: Version) -> Footer {
    let newer = update.latest.filter(|v| *v > current);
    match (newer, &update.install) {
        (Some(v), Install::Downloading) => Footer {
            mark: Some(Mark::Pending),
            text: format!("Downloading version {v}…"),
            button: Some(("Updating…", false)),
        },
        (Some(_), Install::Failed(err)) => Footer {
            mark: Some(Mark::Failed),
            text: format!("Update failed: {err}"),
            button: Some(("Try again", true)),
        },
        (Some(v), _) => Footer {
            mark: Some(Mark::Download),
            text: format!("Update available · version {v}"),
            button: Some(("Update now", true)),
        },
        (None, Install::Updated) => Footer {
            mark: Some(Mark::Done),
            text: format!("Updated to version {current}"),
            button: None,
        },
        (None, _) => Footer {
            mark: None,
            text: match update.checked {
                Some(_) => format!("Version {current} · up to date"),
                None => format!("Version {current}"),
            },
            button: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::battle::{Battle, Event};
    use crate::game::panel::Panel;
    use crate::game::view::CsSignups;
    use crate::protocol::message::Message;
    use crate::protocol::sfs::Value;

    /// Saturday 2026-10-03 10:00 UTC.
    const SATURDAY: u64 = 1_791_021_600;

    fn connected(now: Duration) -> State {
        let mut state = State::default();
        state.capture.running = true;
        state.capture.server = Some("203.0.113.10:11234".into());
        state.capture.last_heartbeat = Some(now - Duration::from_secs(3));
        state
    }

    /// Records the messages that identify account 7, "Example Player" of "[EXA] Example
    /// Alliance", alliance id "ours".
    fn identify(state: &mut State, secs: u64) {
        let object = |entries: Vec<(&str, Value)>| {
            Value::Object(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
        };
        let text = |s: &str| Value::Str(s.into());
        let mail = object(vec![("toUser", text("7"))]);
        state.record(&Message::command_for_test("push.mail", mail, secs));
        let profile = object(vec![
            ("uid", text("7")),
            ("name", text("Example Player")),
            ("allianceId", text("ours")),
            ("allianceName", text("Example Alliance")),
            ("abbr", text("EXA")),
        ]);
        state.record(&Message::command_for_test(
            "get.new.user.info",
            profile,
            secs,
        ));
    }

    /// Everything loaded at `now`, with no VS day missing on a Monday.
    fn loaded(now: Duration) -> State {
        let mut state = connected(now);
        identify(&mut state, now.as_secs());
        state.view.roster = Some(empty_panel(now));
        state.view.ds_signups = Some(empty_panel(now));
        state.mail.loaded = Some(now);
        state
    }

    fn empty_panel<T>(time: Duration) -> Panel<T> {
        Panel {
            time,
            complete: true,
            entries: Vec::new(),
        }
    }

    #[test]
    fn connection_and_headline() {
        let now = Duration::from_secs(SATURDAY);
        let mut state = State::default();
        let s = screen(&state, now);
        assert_eq!(
            (s.headline.as_str(), s.mark),
            ("Starting capture", Mark::Pending)
        );

        state.capture.running = true;
        let s = screen(&state, now);
        assert_eq!(
            (s.headline.as_str(), s.connection.as_str()),
            ("Waiting for the game", "Start the game and log in")
        );

        let mut state = connected(now);
        let s = screen(&state, now);
        assert_eq!(
            (s.connection.as_str(), s.connection_mark),
            ("Game connected", Mark::Done)
        );
        assert_eq!(
            (s.headline.as_str(), s.mark),
            ("Open the game panels", Mark::Action)
        );

        state.capture.last_heartbeat = Some(now - Duration::from_secs(30));
        let s = screen(&state, now);
        assert_eq!(s.connection, "No heartbeat from the game for 30s");
        assert_eq!(s.headline, "Waiting for the game");

        state.capture.running = false;
        state.capture.error = Some("Npcap is not installed".into());
        let s = screen(&state, now);
        assert_eq!(
            (s.headline.as_str(), s.mark),
            ("Not capturing", Mark::Failed)
        );
        assert_eq!(s.connection, "Npcap is not installed");
    }

    #[test]
    fn all_in_sync_needs_every_row_and_finished_vs_day() {
        // Monday 10:00 UTC: no VS day is over yet.
        let monday = Duration::from_secs(SATURDAY + 2 * 86_400);
        let s = screen(&loaded(monday), monday);
        let texts: Vec<_> = s.rows.iter().map(|r| (r.mark, r.text.as_str())).collect();
        assert_eq!(
            texts,
            [
                (Mark::Done, "[EXA] Example Alliance"),
                (Mark::Done, "In sync"),
                (Mark::Done, "In sync"),
                (Mark::Off, "Not seen this week"),
                (Mark::Done, "In sync"),
            ]
        );
        assert_eq!(s.vs_hint, None);
        assert_eq!((s.headline.as_str(), s.mark), ("All in sync", Mark::Done));

        let now = Duration::from_secs(SATURDAY);
        let s = screen(&loaded(now), now);
        // Saturday: Monday to Friday are over, none loaded.
        assert_eq!(
            s.vs_days,
            [
                Day::Missing,
                Day::Missing,
                Day::Missing,
                Day::Missing,
                Day::Missing,
                Day::Today
            ]
        );
        assert_eq!(s.vs_hint.as_deref(), Some("Open the VS day tabs"));
        assert_eq!(s.headline, "Open the game panels");
    }

    #[test]
    fn ds_signups_are_closed_at_the_weekend() {
        let now = Duration::from_secs(SATURDAY);
        let s = screen(&connected(now), now);
        assert_eq!(
            (s.rows[2].mark, s.rows[2].text.as_str()),
            (Mark::Off, "Closed until Monday")
        );
        // Sunday, with everything else loaded: the closed row doesn't hold back the headline.
        let sunday = Duration::from_secs(SATURDAY + 86_400);
        let mut state = loaded(sunday);
        state.view.ds_signups = None;
        for day in &mut state.view.vs_days {
            *day = Some(empty_panel(sunday));
        }
        let s = screen(&state, sunday);
        assert_eq!(s.rows[2].mark, Mark::Off);
        assert_eq!(s.headline, "All in sync");
    }

    #[test]
    fn the_cs_row_follows_the_week_of_the_battles() {
        // Battle times for the week starting Monday 2026-10-05: Thursday 14:00 UTC.
        let thursday = SATURDAY + 5 * 86_400 + 4 * 3600;
        let info = Value::Object(vec![(
            "battleTimes".into(),
            Value::Array(vec![Value::Object(vec![(
                "startTime".into(),
                Value::Long(thursday as i64 * 1000),
            )])]),
        )]);
        let cs_row = |state: &State, now: Duration| {
            let row = &screen(state, now).rows[3];
            (row.mark, row.text.clone())
        };

        let open = (Mark::Action, "Open the CS participants".to_string());

        // Saturday: sign-ups are open for next week's battles.
        let now = Duration::from_secs(SATURDAY);
        let mut state = loaded(now);
        assert_eq!(
            cs_row(&state, now),
            (Mark::Off, "Not seen this week".to_string())
        );
        state.record(&Message::command_for_test(
            "quarantine.act.info",
            info.clone(),
            SATURDAY,
        ));
        assert_eq!(cs_row(&state, now), open);
        let battles = vs_day(Duration::from_secs(thursday)).0;
        state.view.cs_signups = Some(CsSignups {
            week: battles,
            panel: empty_panel(now),
        });
        assert_eq!(
            cs_row(&state, now),
            (Mark::Done, "In sync · next week's battles".to_string())
        );

        // Monday: the same sign-ups are this week's.
        let monday = Duration::from_secs(SATURDAY + 2 * 86_400);
        state.tick(monday);
        assert_eq!(cs_row(&state, monday), (Mark::Done, "In sync".to_string()));

        // The next Saturday the game lists the following week's battles: open the panel again.
        let next_saturday = Duration::from_secs(SATURDAY + 7 * 86_400);
        state.tick(next_saturday);
        let next_info = Value::Object(vec![(
            "battleTimes".into(),
            Value::Array(vec![Value::Object(vec![(
                "startTime".into(),
                Value::Long((thursday + 7 * 86_400) as i64 * 1000),
            )])]),
        )]);
        state.record(&Message::command_for_test(
            "quarantine.act.info",
            next_info,
            SATURDAY + 7 * 86_400,
        ));
        assert_eq!(cs_row(&state, next_saturday), open);
    }

    #[test]
    fn on_sunday_only_saturdays_ranking_can_be_opened() {
        let sunday = Duration::from_secs(SATURDAY + 86_400);
        let mut state = loaded(sunday);
        state.view.vs_days[1] = Some(empty_panel(sunday));
        let s = screen(&state, sunday);
        assert_eq!(
            s.vs_days,
            [
                Day::Gone,
                Day::Loaded,
                Day::Gone,
                Day::Gone,
                Day::Gone,
                Day::Missing
            ]
        );
        assert_eq!(s.vs_hint.as_deref(), Some("Open the VS day tabs"));
        // Once Saturday is in, the days that are gone don't hold back the headline.
        state.view.vs_days[5] = Some(empty_panel(sunday));
        let s = screen(&state, sunday);
        assert_eq!(s.vs_hint, None);
        assert_eq!(s.headline, "All in sync");
    }

    #[test]
    fn rows_say_what_to_open() {
        // Friday 10:00 UTC, while sign-ups are open.
        let now = Duration::from_secs(SATURDAY - 86_400);
        let mut state = connected(now);
        let s = screen(&state, now);
        let texts: Vec<_> = s.rows.iter().map(|r| (r.mark, r.text.as_str())).collect();
        assert_eq!(
            texts,
            [
                (Mark::Action, "Open the member list"),
                (Mark::Action, "Open the member list"),
                (Mark::Action, "Open the DS participants"),
                (Mark::Off, "Not seen this week"),
                (Mark::Pending, "Reading mail…"),
            ]
        );

        state.mail.error = Some("mail database not found".into());
        let s = screen(&state, now);
        assert_eq!(
            (s.rows[4].mark, s.rows[4].text.as_str()),
            (Mark::Failed, "Mail: mail database not found")
        );

        // Battles read before the alliance is known can't be told apart yet.
        let started = state.start_mail_load(now);
        let battle = Battle {
            event: Event::DesertStorm,
            time: now - Duration::from_secs(3600),
            won: true,
            alliance_id: "ours".into(),
            score: 1,
            enemy_abbr: "X".into(),
            enemy_name: "X".into(),
            enemy_score: 0,
            players: vec![("1".into(), 5)],
            players_complete: true,
        };
        state.finish_mail_load(&started, Ok(vec![battle]), now);
        let s = screen(&state, now);
        assert_eq!(
            (s.rows[4].mark, s.rows[4].text.as_str()),
            (Mark::Action, "Open the member list")
        );
    }

    #[test]
    fn a_failed_mail_refresh_shows_the_results_are_stale() {
        let now = Duration::from_secs(SATURDAY);
        let mut state = loaded(now);
        let s = screen(&state, now);
        assert_eq!(
            (s.rows[4].mark, s.rows[4].text.as_str()),
            (Mark::Done, "In sync")
        );
        // The next read, 5 minutes later, is refused.
        let later = now + Duration::from_secs(300);
        let started = state.start_mail_load(later);
        state.finish_mail_load(
            &started,
            Err("cannot open the mail database: Access is denied. (os error 5)".into()),
            later,
        );
        assert_eq!(state.mail.loaded, Some(now), "the earlier read is kept");
        let s = screen(&state, later);
        assert_eq!(
            (s.rows[4].mark, s.rows[4].text.as_str()),
            (
                Mark::Failed,
                "Stale · mail: cannot open the mail database: Access is denied. (os error 5)"
            )
        );
    }

    #[test]
    fn the_sign_in_row_shows_the_sync() {
        let auth = AuthStatus {
            user: Some("example".into()),
            ..AuthStatus::default()
        };
        let ours = Some("0123456789abcdef0123456789abcdef");
        let row = |sync: &SyncStatus, hold| {
            let r = sign_in_row(&auth, ours, sync, hold);
            (r.mark, r.text)
        };
        let mut sync = SyncStatus::default();
        assert_eq!(
            row(&sync, Err(Hold::NoFullRoster)),
            (
                Mark::Pending,
                "example · waiting for the member list".into()
            )
        );
        assert_eq!(row(&sync, Ok(())), (Mark::Done, "example".into()));
        sync.uploading = true;
        assert_eq!(
            row(&sync, Ok(())),
            (Mark::Pending, "example · syncing".into())
        );
        sync.uploading = false;
        sync.synced = Some(Duration::from_secs(SATURDAY + 5 * 60));
        assert_eq!(
            row(&sync, Ok(())),
            (Mark::Done, "example · synced 10:05 UTC".into())
        );
        sync.error = Some("lastwarhq.dev: no connection".into());
        assert_eq!(
            row(&sync, Ok(())),
            (
                Mark::Failed,
                "example · sync failed: lastwarhq.dev: no connection".into()
            )
        );
    }

    #[test]
    fn the_sign_in_row_follows_the_sign_in() {
        let row = |auth: &AuthStatus, alliance| {
            let r = sign_in_row(auth, alliance, &SyncStatus::default(), Ok(()));
            (r.mark, r.text)
        };
        let mut auth = AuthStatus::default();
        assert_eq!(row(&auth, None), (Mark::Action, "Click to sign in".into()));
        auth.step = AuthStep::SigningIn;
        assert_eq!(
            row(&auth, None),
            (Mark::Pending, "Finish signing in in the browser".into())
        );
        auth.step = AuthStep::Failed("timed out waiting for the browser".into());
        assert_eq!(
            row(&auth, None),
            (
                Mark::Failed,
                "timed out waiting for the browser · click to sign in".into()
            )
        );

        let ours = "0123456789abcdef0123456789abcdef";
        auth = AuthStatus {
            user: Some("example".into()),
            alliances: None,
            step: AuthStep::Checking,
            generation: 0,
        };
        assert_eq!(
            row(&auth, Some(ours)),
            (Mark::Pending, "example · checking".into())
        );
        auth.step = AuthStep::Idle;
        auth.alliances = Some(vec![ours.to_uppercase()]);
        assert_eq!(row(&auth, Some(ours)), (Mark::Done, "example".into()));
        assert_eq!(row(&auth, None), (Mark::Done, "example".into()));
        auth.alliances = Some(vec![]);
        assert_eq!(
            row(&auth, Some(ours)),
            (
                Mark::Action,
                "example · doesn't manage this alliance".into()
            )
        );
        auth.step = AuthStep::SigningOut;
        assert_eq!(
            row(&auth, Some(ours)),
            (Mark::Pending, "example · signing out".into())
        );
        // A failed sign-out still shows the user: they are not signed out.
        auth.step = AuthStep::Failed("sign-out failed: Credential Manager refused it".into());
        assert_eq!(
            row(&auth, Some(ours)),
            (
                Mark::Failed,
                "example · sign-out failed: Credential Manager refused it".into()
            )
        );
        auth.step = AuthStep::Failed("lastwarhq.dev: no connection".into());
        assert_eq!(
            row(&auth, Some(ours)),
            (
                Mark::Failed,
                "example · lastwarhq.dev: no connection".into()
            )
        );
        // Not shown as a reason for the headline: a signed-out PC still collects.
        let now = Duration::from_secs(SATURDAY + 2 * 86_400);
        assert_eq!(screen(&loaded(now), now).headline, "All in sync");
    }

    #[test]
    fn alliance_from_the_member_list_has_only_its_id() {
        let account = Account {
            uid: "7".into(),
            alliance_abbr: Some(("EXA".into(), Duration::ZERO)),
            ..Account::default()
        };
        assert_eq!(alliance_text(Some(&account), "ours"), "[EXA]");
        assert_eq!(
            alliance_text(None, "0123456789abcdef0123456789abcdef"),
            "0123456789abcdef0123456789abcdef"
        );
    }

    #[test]
    fn footer_follows_the_update() {
        let v = |s| Version::parse(s).unwrap();
        let current = v("0.2.0");
        let mut update = UpdateStatus::default();
        assert_eq!(footer(&update, current).text, "Version 0.2.0");
        update.checked = Some(Duration::from_secs(SATURDAY));
        update.latest = Some(current);
        let f = footer(&update, current);
        assert_eq!(
            (f.text.as_str(), f.button),
            ("Version 0.2.0 · up to date", None)
        );

        update.latest = Some(v("0.3.0"));
        let f = footer(&update, current);
        assert_eq!(f.text, "Update available · version 0.3.0");
        assert_eq!(f.button, Some(("Update now", true)));

        update.install = Install::Downloading;
        assert_eq!(footer(&update, current).button, Some(("Updating…", false)));
        update.install = Install::Failed("no connection".into());
        let f = footer(&update, current);
        assert_eq!(f.text, "Update failed: no connection");
        assert_eq!(f.button, Some(("Try again", true)));

        // Started by an update, and nothing newer since.
        let update = UpdateStatus {
            latest: Some(current),
            checked: None,
            install: Install::Updated,
        };
        assert_eq!(footer(&update, current).text, "Updated to version 0.2.0");
        // An older latest release is no update.
        let update = UpdateStatus {
            latest: Some(v("0.1.9")),
            ..UpdateStatus::default()
        };
        assert_eq!(footer(&update, current).button, None);
    }

    #[test]
    fn the_tasks_row_counts_shiny_tasks_to_loot() {
        use crate::game::tasks::tests::{block, task_point};
        // Wednesday 2026-10-21 23:00 UTC.
        const NOW: u64 = 1_792_623_600_000;
        const HOUR: u64 = 3_600_000;
        let now = Duration::from_millis(NOW);
        let mut world = World::default();
        assert_eq!(tasks_row(&world, now, None).text, "Click to open the map");

        let seen = |points| block(901, 0, points);
        world.apply("world.get.block", &seen(vec![]), now);
        let row = tasks_row(&world, now, None);
        assert_eq!(
            (row.mark, row.text.as_str()),
            (Mark::Off, "Server 901 · no shiny seen")
        );
        // Entering the server's map gives its open time: its shiny day is today, and none
        // found yet.
        let opened = Value::Object(vec![
            ("server".into(), Value::Int(901)),
            ("openTime".into(), Value::Long((NOW - 13 * HOUR) as i64)),
        ]);
        world.apply("get.other.server.info", &opened, now);
        let row = tasks_row(&world, now, None);
        assert_eq!(
            (row.mark, row.text.as_str()),
            (Mark::Action, "Server 901 · shiny today · no shiny seen")
        );
        let waiting = task_point(250, 750, 60_000_601, 0, NOW + HOUR, NOW + 51 * HOUR);
        world.apply("world.get.block", &seen(vec![waiting]), now);
        let row = tasks_row(&world, now, None);
        assert_eq!(
            (row.mark, row.text.as_str()),
            (
                Mark::Pending,
                "Server 901 · shiny today · 1 shiny in progress"
            )
        );
        let ready = task_point(120, 300, 60_000_501, 2, NOW - HOUR, NOW + 51 * HOUR);
        world.apply("world.get.block", &seen(vec![ready]), now);
        let row = tasks_row(&world, now, None);
        assert_eq!(
            (row.mark, row.text.as_str()),
            (Mark::Done, "Server 901 · shiny today · 1 shiny to loot")
        );
        // The account's own server: a warning instead.
        let row = tasks_row(&world, now, Some(901));
        assert_eq!(
            (row.mark, row.text.as_str()),
            (Mark::Action, "Server 901 · your server, don't loot")
        );
    }

    #[test]
    fn the_season_row_counts_the_servers() {
        use crate::game::rankings::{RANKING, tests::ranking};
        use crate::game::season::{OVERVIEW, tests::overview};
        let mut season = Season::default();
        let mut rankings = Rankings::default();
        let row = season_row(&season, &rankings, Duration::ZERO);
        assert_eq!(
            (row.mark, row.text.as_str()),
            (Mark::Off, "Open the season overview")
        );
        season.apply(OVERVIEW, &overview(&[("901", None), ("902", None)]));
        let row = season_row(&season, &rankings, Duration::ZERO);
        assert_eq!((row.mark, row.text.as_str()), (Mark::Pending, "2 servers"));
        // A ranking of a server outside the group doesn't count.
        for (server, mark, text) in [
            (903, Mark::Pending, "2 servers"),
            (901, Mark::Pending, "2 servers · 1 ranked"),
            (902, Mark::Done, "2 servers · 2 ranked"),
        ] {
            let list = ranking(server, &[("A", None, 1)]);
            rankings.apply(RANKING, &list, Duration::ZERO);
            let row = season_row(&season, &rankings, Duration::ZERO);
            assert_eq!((row.mark, row.text.as_str()), (mark, text));
        }
    }

    #[test]
    fn the_season_row_counts_down_in_the_pre_season() {
        use crate::game::rankings::{RANKING, tests::ranking};
        use crate::game::season::{OVERVIEW, PRE_TASKS, tests};
        // Monday 2026-12-28 02:00 UTC, two weeks before the season.
        const FIRST: u64 = 1_798_423_200;
        let now = Duration::from_secs(FIRST + 3600);
        let (mut season, mut rankings) = (Season::default(), Rankings::default());
        season.apply(PRE_TASKS, &tests::pre_tasks(&[FIRST]));
        let text = |s: &Season, r: &Rankings, now| season_row(s, r, now).text;
        assert_eq!(
            text(&season, &rankings, now),
            "Starts in 13d 23h · open the overview"
        );
        season.apply(OVERVIEW, &tests::overview(&[("901", None), ("902", None)]));
        assert_eq!(
            text(&season, &rankings, now),
            "2 servers · starts in 13d 23h"
        );
        let list = ranking(901, &[("A", None, 1)]);
        rankings.apply(RANKING, &list, Duration::ZERO);
        assert_eq!(
            text(&season, &rankings, now),
            "1 of 2 ranked · starts in 13d 23h"
        );
        let started = Duration::from_secs(FIRST + 14 * 86_400);
        assert_eq!(text(&season, &rankings, started), "2 servers · 1 ranked");
    }

    #[test]
    fn the_trucks_row_counts_reindeer_and_ur() {
        use crate::game::trucks::tests::{OTHERS, Run, SERVER, T0, march};
        let server = SERVER as u32;
        let mut trucks = Trucks::default();
        assert_eq!(
            trucks_row(&trucks, None, None).text,
            "Click to open the map"
        );
        assert_eq!(
            trucks_row(&trucks, Some(server), None).text,
            format!("Server {server} · none seen yet")
        );
        let time = Duration::from_millis(T0);
        let ur = Run {
            cfg_id: 5031,
            id: 1,
            ..Run::default()
        };
        trucks.apply("push.world.march.new", &march(&ur), time);
        let row = trucks_row(&trucks, Some(server), None);
        assert_eq!(
            (row.mark, row.text),
            (Mark::Pending, format!("Server {server} · 1 UR"))
        );
        trucks.apply("push.world.march.new", &march(&Run::default()), time);
        let row = trucks_row(&trucks, Some(server), None);
        assert_eq!(
            (row.mark, row.text),
            (Mark::Done, format!("Server {server} · 1 reindeer · 1 UR"))
        );
        // Our own alliance's trucks aren't counted.
        let row = trucks_row(&trucks, Some(server), Some(OTHERS));
        assert_eq!(row.text, format!("Server {server} · none seen yet"));
    }
}
