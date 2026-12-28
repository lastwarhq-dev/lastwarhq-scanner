//! What the capture thread, the mail loader and the window share.

use std::time::{Duration, Instant};

use crate::app::debug::DebugLog;
use crate::app::export::Seen;
use crate::auth::api::SyncReply;
use crate::game::battle::Battle;
use crate::game::rankings::Rankings;
use crate::game::season::Season;
use crate::game::tasks::World;
use crate::game::trucks::Trucks;
use crate::game::view::View;
use crate::protocol::message::Message;
use crate::update::Version;
use crate::util::time::shifted;

#[derive(Debug, Default)]
pub struct State {
    pub view: View,
    pub capture: Capture,
    pub mail: MailStatus,
    pub update: UpdateStatus,
    pub auth: AuthStatus,
    pub sync: SyncStatus,
    /// The messages recorded while the debug log window is open.
    pub debug: DebugLog,
    /// The secret tasks seen on the world map.
    pub world: World,
    /// The UR and reindeer trucks seen on the world map.
    pub trucks: Trucks,
    /// The servers in the season group.
    pub season: Season,
    /// The hero power rankings seen, per server.
    pub rankings: Rankings,
}

/// Uploads to LastWarHQ, for the view's alliance. Cleared by every sign-in and sign-out, and
/// restarted when the view moves to another alliance (see [`SyncStatus::restart`]).
#[derive(Debug, Default)]
pub struct SyncStatus {
    /// When the last upload was accepted (this PC's clock), and what LastWarHQ said.
    pub synced: Option<Duration>,
    pub reply: Option<SyncReply>,
    /// The content of the last accepted upload; the same content isn't sent again.
    pub sent: Option<String>,
    /// Content LastWarHQ refused as invalid; it isn't sent again until it changes.
    pub refused: Option<String>,
    /// The alliance fields LastWarHQ has accepted (with the value and time they were sent
    /// with), one per field; see the payload's `alliance`.
    pub alliance_sent: Vec<Seen>,
    /// No upload before this instant: LastWarHQ's wait between uploads (a monotonic clock, so
    /// the PC's clock changing can't shorten a wait).
    pub next_at: Option<Instant>,
    /// After LastWarHQ said it doesn't have this alliance for the user: no upload for it
    /// before this instant.
    pub unknown_until: Option<Instant>,
    /// An upload is on its way.
    pub uploading: bool,
    /// Why the last upload failed.
    pub error: Option<String>,
}

impl SyncStatus {
    /// Starts again for another alliance: what was sent, refused or said about the old one
    /// doesn't apply to it. LastWarHQ's wait between uploads, and an upload on its way, still
    /// do.
    pub fn restart(&mut self) {
        *self = SyncStatus {
            next_at: self.next_at,
            uploading: self.uploading,
            ..SyncStatus::default()
        };
    }
}

/// Signing in to LastWarHQ. The token itself is kept only in Windows Credential Manager.
#[derive(Debug, Default)]
pub struct AuthStatus {
    /// The LastWarHQ user the stored token belongs to.
    pub user: Option<String>,
    /// The alliances the user manages (and so can sync), as of the last `GET /v1/me`.
    pub alliances: Option<Vec<String>>,
    pub step: AuthStep,
    /// Raised by every sign-in and sign-out. Work started in an earlier generation (a
    /// `me` call still on its way, say) is dropped when it finishes, so it can't undo them.
    pub generation: u64,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub enum AuthStep {
    #[default]
    Idle,
    /// Waiting for the user to approve in the browser.
    SigningIn,
    /// Asking the site who the token belongs to.
    Checking,
    /// The token couldn't be removed here; asking the site to disconnect this PC.
    SigningOut,
    /// Why the last sign-in or check failed.
    Failed(String),
}

/// The mail reads, at start-up and every few minutes.
#[derive(Debug, Default)]
pub struct MailStatus {
    /// When the last successful read finished.
    pub loaded: Option<Duration>,
    /// Why the last read failed, if it did. A failed read keeps what an earlier one loaded.
    pub error: Option<String>,
}

/// New releases, and installing one.
#[derive(Debug, Default)]
pub struct UpdateStatus {
    /// The latest release, as of the last successful check; `None` if it names no version.
    pub latest: Option<Version>,
    /// When the last successful check was.
    pub checked: Option<Duration>,
    pub install: Install,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub enum Install {
    #[default]
    Idle,
    Downloading,
    /// Why the last install failed.
    Failed(String),
    /// This process was started by an update.
    Updated,
}

#[derive(Debug, Default)]
pub struct Capture {
    /// Adapter names being captured on.
    pub adapters: Vec<String>,
    pub running: bool,
    /// Why capture is not running, if it stopped.
    pub error: Option<String>,
    /// The locked game connection's server address, e.g. `203.0.113.10:11234`.
    pub server: Option<String>,
    pub last_heartbeat: Option<Duration>,
    pub messages: u64,
    pub last_message: Option<Duration>,
    /// The game server's clock minus this PC's, in milliseconds, from the last ping reply.
    pub clock_offset_ms: Option<i64>,
}

/// A clock offset larger than this is taken as a misread `serverTime`, not a wrong PC clock.
const MAX_CLOCK_OFFSET_MS: i64 = 24 * 3600 * 1000;
/// Offset changes up to this are network delay, not the clocks moving apart.
const CLOCK_STEADY_MS: i64 = 1000;

/// What the view's data belongs to: the account, its alliance and the VS week.
#[derive(Debug, Clone, PartialEq)]
pub struct Identity {
    account: Option<String>,
    alliance: Option<String>,
    week: Option<u64>,
}

impl Identity {
    /// Whether `later` belongs to another account, alliance or week than `self`. Learning a
    /// value that was unknown is not a change.
    fn moved_on(&self, later: &Identity) -> bool {
        fn changed<T: PartialEq>(before: &Option<T>, after: &Option<T>) -> bool {
            before.is_some() && before != after
        }
        changed(&self.account, &later.account)
            || changed(&self.alliance, &later.alliance)
            || changed(&self.week, &later.week)
    }
}

impl State {
    /// Records one decoded message and merges it into the view. Returns whether it moved the
    /// view to another account, alliance or week, forgetting the mail load: the mail is then
    /// to be read again.
    pub fn record(&mut self, message: &Message) -> bool {
        self.capture.messages += 1;
        self.capture.last_message = Some(message.time);
        let mut forgot = false;
        if let Some(server) = message.server_time() {
            let offset = server.as_millis() as i64 - message.time.as_millis() as i64;
            // Network delay moves each reading by a few milliseconds; keeping the offset until
            // it moves by more than a second keeps the payload's times, and so its content,
            // steady.
            if offset.abs() <= MAX_CLOCK_OFFSET_MS {
                match self.capture.clock_offset_ms {
                    None => forgot = self.calibrate(offset, message.time),
                    Some(old) if (old - offset).abs() > CLOCK_STEADY_MS => {
                        self.capture.clock_offset_ms = Some(offset);
                    }
                    Some(_) => {}
                }
            }
        }
        // The time moves onto the game server's clock now, with the difference known now, so a
        // later correction never moves what was already seen.
        let time = self.game_clock(message.time);
        let before = self.identity();
        self.view.apply_at(message, time);
        // Another account can be on a server in another season group.
        if before.account.is_some() && before.account != self.identity().account {
            self.season = Season::default();
        }
        if let (Some(command), Some(data)) = (message.command(), message.data()) {
            self.world
                .set_account(self.view.account().map(|a| a.uid.as_str()));
            self.world.apply(command, data, time);
            self.trucks.apply(command, data, time);
            self.season.apply(command, data);
            self.rankings.apply(command, data, time);
        }
        // Leaving an alliance (also by switching account) restarts the sync for the next one.
        if before.alliance.is_some() && before.alliance != self.identity().alliance {
            self.sync.restart();
        }
        self.forget_mail_if_changed(&before) || forgot
    }

    /// The server the account's base is on: the game connection's port is 10000 plus its
    /// number. `None` until the game connection is found.
    pub fn home_server(&self) -> Option<u32> {
        let address = self.capture.server.as_deref()?;
        let port: u32 = address.rsplit(':').next()?.parse().ok()?;
        port.checked_sub(10_000).filter(|s| *s > 0)
    }

    /// A time from this PC's clock on the game server's clock, once a ping reply has shown the
    /// difference; until then, as it is.
    pub fn game_clock(&self, time: Duration) -> Duration {
        shifted(time, self.capture.clock_offset_ms.unwrap_or(0))
    }

    /// The first ping reply, at `at` on this PC's clock, shows the clocks differ by `offset`
    /// ms. Everything recorded before it is on this PC's clock: it moves onto the server's,
    /// once, and the week is put right in case this PC's clock had already crossed a reset the
    /// server hasn't (mail read under the wrong week is forgotten until the next read).
    /// Everything recorded afterwards is on the server's clock from the start. Returns whether
    /// the mail load was forgotten.
    fn calibrate(&mut self, offset: i64, at: Duration) -> bool {
        self.capture.clock_offset_ms = Some(offset);
        self.view.shift_times(offset);
        self.mail.loaded = self.mail.loaded.map(|t| shifted(t, offset));
        let before = self.identity();
        self.view.recalibrate_week(self.game_clock(at));
        self.forget_mail_if_changed(&before)
    }

    /// Runs the weekly reset from the clock, so it happens even when no messages arrive. `now`
    /// is this PC's time; the reset follows the game server's clock.
    pub fn tick(&mut self, now: Duration) {
        let before = self.identity();
        self.view.roll_vs_week(self.game_clock(now));
        self.forget_mail_if_changed(&before);
    }

    /// Notes what a mail load about to start belongs to; pass it to [`State::finish_mail_load`].
    pub fn start_mail_load(&mut self, now: Duration) -> Identity {
        self.tick(now);
        self.identity()
    }

    /// Applies a finished mail load, read since `started`, as of `now` (this PC's time when
    /// reading finished; recorded on the game server's clock).
    /// If the account, alliance or week changed while reading, the result is dropped; the next
    /// read picks up the change.
    pub fn finish_mail_load(
        &mut self,
        started: &Identity,
        result: Result<Vec<Battle>, String>,
        now: Duration,
    ) {
        self.tick(now);
        let now = self.game_clock(now);
        if started.moved_on(&self.identity()) {
            return;
        }
        match result {
            Ok(battles) => {
                self.view.set_battles(battles, now);
                self.mail = MailStatus {
                    loaded: Some(now),
                    error: None,
                };
            }
            Err(err) => self.mail.error = Some(err),
        }
    }

    fn identity(&self) -> Identity {
        Identity {
            account: self.view.account().map(|a| a.uid.clone()),
            alliance: self.view.alliance_id().map(str::to_string),
            week: self.view.week(),
        }
    }

    /// A mail load belongs to one account, alliance and week; the view drops its battles when
    /// any of them changes, and the load status goes with them. Returns whether it did.
    fn forget_mail_if_changed(&mut self, before: &Identity) -> bool {
        let moved = before.moved_on(&self.identity());
        if moved {
            self.mail = MailStatus::default();
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::battle::Event;
    use crate::protocol::sfs::Value;

    /// Saturday 2026-10-03 10:00 UTC.
    const SATURDAY: u64 = 1_791_021_600;

    /// Monday 2026-10-05 02:00 UTC, the weekly reset after `SATURDAY`.
    const RESET: u64 = SATURDAY + 2 * 86_400 - 8 * 3600;

    fn obj(entries: Vec<(&str, Value)>) -> Value {
        Value::Object(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    /// An `al.rank` member list of `alliance` with one member, uid 1.
    fn roster(alliance: &str, secs: u64) -> Message {
        let member = obj(vec![("uid", Value::Str("1".into()))]);
        let data = obj(vec![
            ("allianceId", Value::Str(alliance.into())),
            ("list", Value::Array(vec![member])),
        ]);
        Message::command_for_test("al.rank", data, secs)
    }

    fn battle(alliance: &str, secs: u64) -> Battle {
        Battle {
            event: Event::DesertStorm,
            time: Duration::from_secs(secs),
            won: true,
            alliance_id: alliance.into(),
            score: 1,
            enemy_abbr: "X".into(),
            enemy_name: "X".into(),
            enemy_score: 0,
            players: vec![("1".into(), 5)],
            players_complete: true,
        }
    }

    #[test]
    fn the_home_server_is_the_game_connection_s_port_less_10000() {
        let mut state = State::default();
        assert_eq!(state.home_server(), None);
        state.capture.server = Some("203.0.113.10:10901".into());
        assert_eq!(state.home_server(), Some(901));
        state.capture.server = Some("[2001:db8::1]:10902".into());
        assert_eq!(state.home_server(), Some(902));
    }

    #[test]
    fn mail_load_is_applied_as_of_when_it_finished() {
        let mut state = State::default();
        state.record(&roster("ours", SATURDAY));
        let started = state.start_mail_load(Duration::from_secs(SATURDAY));
        let finished = Duration::from_secs(SATURDAY + 3);
        state.finish_mail_load(
            &started,
            Ok(vec![battle("ours", SATURDAY - 3600)]),
            finished,
        );
        assert_eq!(state.mail.loaded, Some(finished));
        assert_eq!(state.view.ds_battles().count(), 1);
    }

    #[test]
    fn mail_load_crossing_the_weekly_reset_is_dropped() {
        let last_week = || Ok(vec![battle("ours", SATURDAY)]);
        // The window's clock runs the reset while the file is being read.
        let mut state = State::default();
        state.record(&roster("ours", SATURDAY));
        let started = state.start_mail_load(Duration::from_secs(RESET - 1));
        state.tick(Duration::from_secs(RESET));
        state.finish_mail_load(&started, last_week(), Duration::from_secs(RESET + 1));
        assert_eq!(state.mail.loaded, None);
        assert_eq!(state.view.ds_battles().count(), 0);
        assert_eq!(state.view.unattributed_battles(), 0);

        // Reading finishes after the reset, before the window's clock has run it.
        let mut state = State::default();
        state.record(&roster("ours", SATURDAY));
        let started = state.start_mail_load(Duration::from_secs(RESET - 1));
        state.finish_mail_load(&started, last_week(), Duration::from_secs(RESET + 1));
        assert_eq!(state.mail.loaded, None);
        assert_eq!(state.view.ds_battles().count(), 0);
    }

    #[test]
    fn mail_load_across_an_alliance_change_is_dropped() {
        let mut state = State::default();
        state.record(&roster("ours", SATURDAY));
        let started = state.start_mail_load(Duration::from_secs(SATURDAY));
        state.record(&roster("theirs", SATURDAY + 1));
        state.finish_mail_load(
            &started,
            Ok(vec![battle("ours", SATURDAY - 3600)]),
            Duration::from_secs(SATURDAY + 2),
        );
        assert_eq!(state.mail.loaded, None);
        assert_eq!(state.view.ds_battles().count(), 0);
    }

    #[test]
    fn alliance_change_forgets_mail_load() {
        let mut state = State::default();
        // Loaded before the alliance was known: learning it keeps the load.
        let started = state.start_mail_load(Duration::from_secs(SATURDAY));
        state.finish_mail_load(
            &started,
            Ok(vec![battle("ours", SATURDAY - 3600)]),
            Duration::from_secs(SATURDAY),
        );
        assert_eq!(state.view.unattributed_battles(), 1);
        state.record(&roster("ours", SATURDAY + 1));
        assert!(state.mail.loaded.is_some());
        assert_eq!(state.view.ds_battles().count(), 1);
        // Another alliance's roster replaces ours: the load belonged to the old alliance.
        state.record(&roster("theirs", SATURDAY + 2));
        assert_eq!(state.mail.loaded, None);
    }

    #[test]
    fn switching_account_wants_the_mail_read_again() {
        let mut state = State::default();
        let mail_to = |uid: &str, secs| {
            let data = obj(vec![("toUser", Value::Str(uid.into()))]);
            Message::command_for_test("push.mail", data, secs)
        };
        assert!(
            !state.record(&mail_to("7", SATURDAY)),
            "the first account is no switch"
        );
        let started = state.start_mail_load(Duration::from_secs(SATURDAY));
        state.finish_mail_load(&started, Ok(vec![]), Duration::from_secs(SATURDAY + 1));
        assert!(!state.record(&mail_to("7", SATURDAY + 30)));
        assert!(state.record(&mail_to("8", SATURDAY + 60)));
        assert_eq!(state.mail.loaded, None);
    }

    #[test]
    fn switching_account_forgets_the_season_group() {
        use crate::game::season::{OVERVIEW, tests::overview};
        let mut state = State::default();
        let mail_to = |uid: &str, secs| {
            let data = obj(vec![("toUser", Value::Str(uid.into()))]);
            Message::command_for_test("push.mail", data, secs)
        };
        // Seen before the account is known: learning it keeps the group.
        let season = overview(&[("901", None), ("902", None)]);
        state.record(&Message::command_for_test(OVERVIEW, season, SATURDAY));
        state.record(&mail_to("7", SATURDAY + 1));
        assert_eq!(state.season.servers().len(), 2);
        state.record(&mail_to("8", SATURDAY + 2));
        assert!(state.season.servers().is_empty());
    }

    #[test]
    fn failed_mail_load_keeps_the_last_good_one() {
        let mut state = State::default();
        state.record(&roster("ours", SATURDAY));
        let started = state.start_mail_load(Duration::from_secs(SATURDAY));
        let loaded = Duration::from_secs(SATURDAY + 1);
        state.finish_mail_load(&started, Ok(vec![battle("ours", SATURDAY - 3600)]), loaded);
        let started = state.start_mail_load(Duration::from_secs(SATURDAY + 300));
        state.finish_mail_load(
            &started,
            Err("the game is saving its mail".into()),
            Duration::from_secs(SATURDAY + 301),
        );
        assert_eq!(state.mail.loaded, Some(loaded));
        assert_eq!(
            state.mail.error.as_deref(),
            Some("the game is saving its mail")
        );
        assert_eq!(state.view.ds_battles().count(), 1);
        // The next good read clears the error.
        let started = state.start_mail_load(Duration::from_secs(SATURDAY + 600));
        state.finish_mail_load(&started, Ok(vec![]), Duration::from_secs(SATURDAY + 601));
        assert_eq!(state.mail.error, None);
    }

    #[test]
    fn times_move_to_the_game_servers_clock() {
        let mut state = State::default();
        let t = Duration::from_secs(SATURDAY);
        assert_eq!(state.game_clock(t), t, "no ping reply yet");
        // The PC is 90 s behind the server.
        state.record(&Message::ping_for_test(
            (SATURDAY as i64 + 90) * 1000,
            SATURDAY,
        ));
        assert_eq!(state.capture.clock_offset_ms, Some(90_000));
        assert_eq!(state.game_clock(t), t + Duration::from_secs(90));
        // A reading 300 ms off is network delay: the offset stays put.
        state.record(&Message::ping_for_test(
            (SATURDAY as i64 + 90) * 1000 + 300,
            SATURDAY,
        ));
        assert_eq!(state.capture.clock_offset_ms, Some(90_000));
        // Two seconds off is the clocks moving apart.
        state.record(&Message::ping_for_test(
            (SATURDAY as i64 + 92) * 1000,
            SATURDAY,
        ));
        assert_eq!(state.capture.clock_offset_ms, Some(92_000));
        // A serverTime two days off is a misreading, not a clock: the last good one stays.
        state.record(&Message::ping_for_test(
            (SATURDAY as i64 + 2 * 86_400) * 1000,
            SATURDAY,
        ));
        assert_eq!(state.capture.clock_offset_ms, Some(92_000));
    }

    #[test]
    fn weekly_reset_forgets_mail_load() {
        let mut state = State::default();
        state.tick(Duration::from_secs(SATURDAY));
        state.mail.loaded = Some(Duration::from_secs(SATURDAY));
        state.tick(Duration::from_secs(SATURDAY + 86_400));
        assert!(state.mail.loaded.is_some(), "Sunday is the same week");
        state.tick(Duration::from_secs(SATURDAY + 2 * 86_400));
        assert!(state.mail.loaded.is_none(), "Monday 10:00 is a new week");
    }
}
