//! Games the Rust host plays (docs/rust/GameHost.md, step D). Java sends `HOST_GAME` instead of starting a game of
//! its own; the gateway starts it on the host and takes the game's calls from then on (`gameJoin`, `sendPlayer*`,
//! `sendPlayerAction`, `matchQuit`, `gameAdvise`, `gamePractice`, the game chat's), each from the seat of the user who
//! sent it. The host's callbacks go to the connections of the seat they're for (every tab of that player's), numbered
//! and patched as Java's are; the game log goes to both players. At each turn's start of a solo table's game the
//! gateway passes Java the game's line (`hostGameTurn`), which its saves keep. At the end the gateway tells Java
//! (`hostGameEnded`), which ends the game and carries on with the table.

use playmat_engine::card::{CardDb, CardType};
use playmat_engine::decide::{Answer, Decider, Query};
use playmat_engine::rng::JavaRandom;
use playmat_engine::rules;
use playmat_engine::state::{CommanderRules, Game, MultiplayerAttackOption, Seat, Step, Zone};
use playmat_host::{AiEvalInbox, Call, Event, HostedGame, SeatStart, Start, Timer};
use playmat_platform::solo::{HostRuntime, SimGameRequest, SimGameResult};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::mpsc::UnboundedSender;
use tracing::{info, warn};

/// a connection that gets a game's callbacks: its number, and where its host events go
#[derive(Clone)]
pub struct Subscriber {
    pub connection: u64,
    pub events: UnboundedSender<Value>,
}

/// A seat as the gateway knows it: whose calls are its
#[derive(Clone, Debug)]
pub struct SeatInfo {
    pub player_id: String,
    pub name: String,
    pub human: bool,
}

pub struct Hosted {
    calls: Mutex<Sender<(usize, Call)>>,
    seats: Vec<SeatInfo>,
    /// each human's connections that joined, with their seat: every tab of theirs gets the game (a closed one drops
    /// off)
    subscribers: Mutex<Vec<(usize, Subscriber)>>,
    /// the spectators' connections (`gameWatchStart`), by user name; they get the board without the human's secrets
    watchers: Mutex<Vec<(Subscriber, String)>>,
    /// the last board as spectators see it, for one who starts watching
    watched: Mutex<Option<Value>>,
    /// latest raw `gameView` per seat, used by `gamePuzzleExport` to snapshot live boards
    latest_views: Mutex<HashMap<usize, Value>>,
    /// the seat spectators see the board as (the first human's), and its player id, whose draws they don't see
    watch: usize,
    human: String,
    pub chat_id: String,
    /// what `hostGameTurn` and `hostGameEnded` carry to Java
    token: String,
    /// true when the game is rated, ladder, career, tournament, or has practice tools disabled
    competitive: bool,
    /// whether spectators are allowed to watch this game (`spectatorsAllowed`, defaults to true)
    spectators_allowed: bool,
    /// whether the game's table is password protected
    password_protected: bool,
    /// user name permitted to send `aiEvalReply` when browser neural AI is configured
    local_ai_owner: Option<String>,
    /// prevents more than one concurrent in-flight `gameAdvise` / `gamePractice` call on this game
    assist_in_flight: Arc<AtomicBool>,
    /// direct inbox for `aiEvalReply` RPCs when a seat uses browser neural AI
    ai_eval_inbox: Mutex<Option<AiEvalInbox>>,
}

/// RAII guard releasing the single in-flight `gameAdvise` / `gamePractice` slot for a hosted game.
pub struct AssistGuard {
    flag: Arc<AtomicBool>,
}

impl Drop for AssistGuard {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::Release);
    }
}

impl Hosted {
    /// A call from a seat's player
    pub fn call(&self, seat: usize, call: Call) {
        let _ = self.calls.lock().unwrap().send((seat, call));
    }

    /// Delivers a browser neural evaluation reply directly to the waiting `BrowserRemoteNet`.
    pub fn ai_eval_reply(&self, request_id: u64, outputs: &Value, error: Option<&str>) -> bool {
        let inbox = self.ai_eval_inbox.lock().unwrap().clone();
        inbox.is_some_and(|i| i.deliver_json(request_id, outputs, error))
    }

    /// The seat of a user's player: the human seat of that name. An unidentified caller never matches any seat.
    pub fn seat_of(&self, user: Option<&str>) -> Option<usize> {
        let u = user?;
        self.seats.iter().position(|s| s.human && s.name.eq_ignore_ascii_case(u))
    }

    /// Number of human seats in this game.
    pub fn human_count(&self) -> usize {
        self.seats.iter().filter(|s| s.human).count()
    }

    /// Whether this game is competitive (rated, ladder, career, tournament, or practice tools disabled).
    pub fn is_competitive(&self) -> bool {
        self.competitive
    }

    /// Whether spectators are permitted to watch this game.
    pub fn spectators_allowed(&self) -> bool {
        self.spectators_allowed
    }

    /// Whether the game's table is password protected.
    pub fn password_protected(&self) -> bool {
        self.password_protected
    }

    /// Owner user name permitted to submit `aiEvalReply` when `localAi` is configured.
    pub fn local_ai_owner(&self) -> Option<&str> {
        self.local_ai_owner.as_deref()
    }

    /// Attempts to claim the single in-flight `gameAdvise` / `gamePractice` slot for this game.
    pub fn try_begin_assist(&self) -> Option<AssistGuard> {
        self.assist_in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| AssistGuard { flag: self.assist_in_flight.clone() })
    }

    /// Whether `user` is currently watching this game (case-insensitive).
    pub fn is_watcher(&self, user: &str) -> bool {
        self.watchers.lock().unwrap().iter().any(|(_, u)| u.eq_ignore_ascii_case(user))
    }

    /// Whether `user` is a seated human player or a current watcher of this game.
    pub fn is_participant(&self, user: &str) -> bool {
        self.seat_of(Some(user)).is_some() || self.is_watcher(user)
    }

    /// a callback for a seat's tabs; none: every player's
    pub fn echo(&self, seat: Option<usize>, event: Value) {
        self.subscribers
            .lock()
            .unwrap()
            .retain(|(s, t)| (seat.is_some() && seat != Some(*s)) || t.events.send(event.clone()).is_ok());
    }

    /// a chat line, to everyone in the game's chat: the players' tabs and the spectators
    pub fn say(&self, event: Value) {
        self.to_watchers(event.clone());
        self.echo(None, event);
    }

    /// a callback for the spectators
    fn to_watchers(&self, event: Value) {
        self.watchers.lock().unwrap().retain(|(s, _)| s.events.send(event.clone()).is_ok());
    }

    /// A host callback: to its seat's tabs as it is (every player's for the log), and as spectators see it to them
    /// when it's the seat they watch
    fn forward(&self, game_id: &str, e: &Event) {
        let json = e.json();
        if let Some(seat) = e.to {
            let raw_view = match e.method.as_str() {
                "GAME_INIT" | "GAME_UPDATE" => Some(&json["data"]),
                _ => json["data"].get("gameView"),
            };
            if let Some(view) = raw_view.filter(|v| v.is_object()) {
                self.latest_views.lock().unwrap().insert(seat, view.clone());
            }
        }
        if e.to.is_none() || e.to == Some(self.watch) {
            if let Some(w) = watcher_event(game_id, &self.human, &json) {
                // held while it goes to the spectators, so one who starts watching meanwhile (`watch`) gets it once
                let mut watched = self.watched.lock().unwrap();
                if w["method"] != "CHATMESSAGE" && w["method"] != "GAME_OVER" {
                    *watched = Some(w["data"].clone());
                }
                // a player's own log lines (a rollback that isn't available) aren't the spectators'
                if e.to.is_none() || w["method"] != "CHATMESSAGE" {
                    self.to_watchers(w);
                }
            }
        }
        self.echo(e.to, json);
    }

    /// `gameJoin` from a connection: it gets its seat's callbacks from now on, beside that player's other tabs
    pub fn subscribe(&self, seat: usize, s: Subscriber) {
        let mut subscribers = self.subscribers.lock().unwrap();
        subscribers.retain(|(_, t)| t.connection != s.connection && !t.events.is_closed());
        subscribers.push((seat, s));
    }

    /// `gameWatchStart`: a spectator, sent the board at once. One who comes before the game's first board (they
    /// watch as soon as the table starts) gets it with the players, as the host sends it.
    pub fn watch(&self, game_id: &str, s: Subscriber, user: String) -> bool {
        // the board and the list under one lock order (watched, then watchers), as `forward` takes them, so a
        // board sent in between reaches the spectator either way
        let watched = self.watched.lock().unwrap();
        if let Some(view) = watched.clone() {
            let _ = s.events.send(json!({"objectId": game_id, "method": "GAME_INIT", "data": view}));
        }
        let mut watchers = self.watchers.lock().unwrap();
        watchers.retain(|(t, _)| t.connection != s.connection && !t.events.is_closed());
        watchers.push((s, user));
        true
    }

    pub fn unwatch(&self, connection: u64) {
        self.watchers.lock().unwrap().retain(|(t, _)| t.connection != connection);
    }

    /// the token Java gave the game (`HOST_GAME`), which the gateway's calls to Java carry
    pub fn token(&self) -> &str {
        &self.token
    }

    /// `gameWatchers`: the spectators' names
    pub fn watcher_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.watchers.lock().unwrap().iter().map(|(_, u)| u.clone()).collect();
        names.sort();
        names.dedup();
        names
    }

    fn export_puzzle_for_seat(
        &self,
        seat: usize,
        name: Option<&str>,
        text: Option<&str>,
        objective: Option<&str>,
    ) -> Result<Value, String> {
        if self.human_count() != 1 || self.competitive {
            return Err("Puzzles can only be saved from non-competitive solo games.".into());
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let sent = self
            .calls
            .lock()
            .unwrap()
            .send((
                seat,
                Call::ExportPuzzle {
                    name: name.map(str::to_string),
                    text: text.map(str::to_string),
                    objective: objective.map(str::to_string),
                    reply: tx,
                },
            ))
            .is_ok();
        if sent {
            match rx.recv_timeout(std::time::Duration::from_secs(5)) {
                Ok(Ok(mut exported)) => {
                    if let Some(puzzle) = exported.get_mut("puzzle").and_then(Value::as_object_mut) {
                        let obj = puzzle.get("objective").and_then(Value::as_str).unwrap_or("win");
                        let hash_input = json!([
                            obj,
                            puzzle.get("you").unwrap_or(&Value::Null),
                            puzzle.get("opponent").unwrap_or(&Value::Null),
                        ])
                        .to_string();
                        let hash = playmat_platform::session::sha256_hex(hash_input.as_bytes());
                        puzzle.insert("id".into(), json!(format!("p-{}", &hash[..12])));
                    }
                    return Ok(exported);
                }
                Ok(Err(e)) => return Err(e),
                Err(_) => {
                    // Fall back to latest_views when no host thread is actively servicing calls.
                }
            }
        }
        let views = self.latest_views.lock().unwrap().clone();
        let Some(view) = views.get(&seat) else {
            return Err("Save the puzzle when the game is waiting for you to act.".into());
        };
        let players =
            view.get("players").and_then(Value::as_array).ok_or_else(|| "Board state unavailable.".to_string())?;
        let my_id = view
            .get("myPlayerId")
            .and_then(Value::as_str)
            .or_else(|| self.seats.get(seat).map(|s| s.player_id.as_str()))
            .unwrap_or("");
        let you_player = players.iter().find(|p| p.get("playerId").and_then(Value::as_str) == Some(my_id));
        let opp_player = players.iter().find(|p| p.get("playerId").and_then(Value::as_str) != Some(my_id));
        let opp_seat = opp_player
            .and_then(|p| p.get("playerId").and_then(Value::as_str))
            .and_then(|pid| self.seats.iter().position(|s| s.player_id == pid));

        let mut left = Vec::new();
        let you_hand = card_map_names(view.get("myHand"));
        let opp_hand = opp_seat
            .filter(|&s| self.seats.get(s).is_some_and(|si| !si.human))
            .and_then(|s| views.get(&s))
            .map(|v| card_map_names(v.get("myHand")))
            .unwrap_or_default();

        let you_side = extract_puzzle_side(you_player, you_hand, &mut left, "your");
        let opp_side = extract_puzzle_side(opp_player, opp_hand, &mut left, "the opponent's");
        let opp_life = opp_side.get("life").and_then(Value::as_i64).unwrap_or(20);
        let obj = if objective == Some("survive") { "survive" } else { "win" };
        let puzzle_name = name.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Puzzle");
        let puzzle_text = text.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| {
            if obj == "survive" {
                "Survive their turn.".into()
            } else {
                format!("Your opponent is at {opp_life} life. Win this turn.")
            }
        });

        let hash_input = json!([obj, &you_side, &opp_side]).to_string();
        let hash = playmat_platform::session::sha256_hex(hash_input.as_bytes());
        let id = format!("p-{}", &hash[..12]);
        let mut puzzle = json!({
            "id": id,
            "name": puzzle_name,
            "text": puzzle_text,
            "objective": obj,
            "you": you_side,
            "opponent": opp_side,
        });
        if obj == "survive" {
            puzzle["firstTurn"] = json!("opponent");
        }
        Ok(json!({
            "puzzle": puzzle,
            "left": left,
        }))
    }
}

fn card_map_names(map: Option<&Value>) -> Vec<String> {
    let Some(obj) = map.and_then(Value::as_object) else {
        return Vec::new();
    };
    obj.values()
        .filter_map(|c| c.get("name").and_then(Value::as_str).map(str::trim))
        .filter(|n| !n.is_empty())
        .map(str::to_string)
        .collect()
}

fn extract_puzzle_side(player: Option<&Value>, hand: Vec<String>, left: &mut Vec<String>, whose: &str) -> Value {
    let life = player.and_then(|p| p.get("life")).and_then(Value::as_i64).unwrap_or(20);
    let graveyard = card_map_names(player.and_then(|p| p.get("graveyard")));
    let mut battlefield = Vec::new();
    if let Some(bf) = player.and_then(|p| p.get("battlefield")).and_then(Value::as_object) {
        for perm in bf.values() {
            let name = perm.get("name").and_then(Value::as_str).unwrap_or("").trim();
            if name.is_empty() {
                continue;
            }
            if perm.get("isToken").and_then(Value::as_bool).unwrap_or(false) {
                left.push(format!("a {name} token ({whose})"));
                continue;
            }
            if perm.get("transformed").and_then(Value::as_bool).unwrap_or(false)
                || perm.get("faceDown").and_then(Value::as_bool).unwrap_or(false)
                || perm.get("isFaceDown").and_then(Value::as_bool).unwrap_or(false)
            {
                left.push(format!("{name}, transformed or face down ({whose})"));
                continue;
            }
            let is_aura = perm
                .get("subTypes")
                .and_then(Value::as_array)
                .is_some_and(|st| st.iter().any(|s| s.as_str().is_some_and(|t| t.eq_ignore_ascii_case("Aura"))));
            if is_aura {
                left.push(format!("{name}, an aura ({whose})"));
                continue;
            }
            let has_counters = perm.get("counters").is_some_and(|c| match c {
                Value::Array(a) => !a.is_empty(),
                Value::Object(m) => !m.is_empty(),
                _ => false,
            });
            if has_counters {
                left.push(format!("counters on {name} ({whose})"));
            }
            let tapped = perm.get("tapped").and_then(Value::as_bool).unwrap_or(false);
            if tapped {
                battlefield.push(format!("{name}|tapped"));
            } else {
                battlefield.push(name.to_string());
            }
        }
    }
    json!({
        "life": life,
        "hand": hand,
        "battlefield": battlefield,
        "graveyard": graveyard,
        "library": [],
    })
}

struct CancellableDecider<'a> {
    inner: &'a mut playmat_ai::search::Table,
    cancelled: Arc<AtomicBool>,
}

impl Decider for CancellableDecider<'_> {
    fn answer(&mut self, game: &Game, seat: Seat, q: &Query) -> Answer {
        if self.cancelled.load(Ordering::Relaxed) {
            return Answer::Stop;
        }
        self.inner.answer(game, seat, q)
    }

    fn stopped(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed) || self.inner.stopped()
    }
}

fn simulate_ai_game(db: &CardDb, req: SimGameRequest, cancelled: Arc<AtomicBool>) -> SimGameResult {
    let n_seats = req.seats.len();
    if n_seats < 2 {
        return SimGameResult {
            winner: None,
            first: 0,
            turns: 0,
            life_by_seat: Vec::new(),
            error: Some("a game needs at least two seats".into()),
        };
    }
    if cancelled.load(Ordering::Relaxed) {
        return SimGameResult {
            winner: None,
            first: 0,
            turns: 0,
            life_by_seat: vec![0; n_seats],
            error: Some("cancelled".into()),
        };
    }
    let run = catch_unwind(AssertUnwindSafe(|| -> SimGameResult {
        let commander_rules = CommanderRules::from_game_type(&req.game_type);
        let starting_life = if commander_rules.enabled {
            let lower = req.game_type.to_ascii_lowercase();
            if lower.contains("brawl") {
                if n_seats > 2 {
                    30
                } else {
                    25
                }
            } else if lower.contains("oathbreaker") {
                20
            } else {
                40
            }
        } else {
            20
        };
        let mut game = Game::new(n_seats, JavaRandom::new(req.seed).state());
        game.starting_life = starting_life;
        game.commander_rules = commander_rules;
        if req.seats.iter().any(|s| !s.commanders.is_empty()) && !game.commander_rules.enabled {
            game.commander_rules.enabled = true;
            game.commander_rules.check_commander_damage = true;
        }
        if n_seats > 2 {
            game.attack_option = MultiplayerAttackOption::Multiple;
        }
        for seat in 0..n_seats {
            game.player_mut(seat).life = starting_life;
        }
        for (seat, s) in req.seats.iter().enumerate() {
            let mut library = Vec::new();
            for name in &s.deck {
                let Some(def) = db.get(name) else {
                    return SimGameResult {
                        winner: None,
                        first: 0,
                        turns: 0,
                        life_by_seat: vec![starting_life; n_seats],
                        error: Some(format!("card not in the engine: {name}")),
                    };
                };
                library.push(game.create_obj(def, seat, Zone::Library));
            }
            game.rng.shuffle(&mut library);
            game.player_mut(seat).library = library;
            for name in &s.commanders {
                let Some(def) = db.get(name) else {
                    return SimGameResult {
                        winner: None,
                        first: 0,
                        turns: 0,
                        life_by_seat: vec![starting_life; n_seats],
                        error: Some(format!("commander not in the engine: {name}")),
                    };
                };
                let is_sig =
                    game.commander_rules.is_oathbreaker && (def.is(CardType::Instant) || def.is(CardType::Sorcery));
                let id = game.create_obj(def, seat, Zone::Command);
                game.register_commander(seat, id, is_sig);
            }
            for name in &s.sideboard {
                if let Some(def) = db.get(name) {
                    let id = game.create_obj(def, seat, Zone::Outside);
                    game.player_mut(seat).outside.push(id);
                }
            }
            game.player_mut(seat).sideboard = s.sideboard.len();
        }
        let first = game.rng.next_int_bound(n_seats as i32) as usize;
        for seat in 0..n_seats {
            rules::draw(&mut game, seat, 7);
        }
        let configs: Vec<Option<playmat_ai::search::Config>> = req
            .seats
            .iter()
            .map(|s| {
                playmat_ai::entrants::seat(Some(s.skill.clamp(1, 10)), None).map(|mut c| {
                    c.threads = 1;
                    if s.ai_type == "COMPUTER_MONTE_CARLO" {
                        c.policy = playmat_ai::decision::PolicyKind::Mcts;
                    }
                    c
                })
            })
            .collect();
        let free_mulligans = if n_seats > 2 || game.commander_rules.enabled { 1 } else { 0 };
        playmat_ai::mulligan::london(
            &mut game,
            first,
            free_mulligans,
            &mut |g, seat, taken| playmat_ai::mulligan::wants(g, seat, taken, configs[seat].as_ref()),
            &mut |g, seat| playmat_ai::mulligan::bottom(g, seat, configs[seat].as_ref()),
        );
        game.turn = 1;
        game.active = Some(first);
        game.priority = Some(first);
        game.step = Some(Step::Upkeep);

        let mut table = playmat_ai::search::Table::new(configs);
        let mut decider = CancellableDecider { inner: &mut table, cancelled: cancelled.clone() };
        rules::play_from_priority(&mut game, &mut decider, req.max_turns);

        let life_by_seat: Vec<i32> = (0..n_seats).map(|s| game.player(s).life).collect();
        if cancelled.load(Ordering::Relaxed) {
            return SimGameResult {
                winner: None,
                first,
                turns: game.turn,
                life_by_seat,
                error: Some("cancelled".into()),
            };
        }
        let alive: Vec<usize> = (0..n_seats).filter(|&s| !game.player(s).lost).collect();
        let winner = if alive.len() == 1 { Some(alive[0]) } else { None };
        SimGameResult { winner, first, turns: game.turn, life_by_seat, error: None }
    }));
    match run {
        Ok(res) => res,
        Err(e) => {
            let why = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "panic during simulation".into());
            SimGameResult { winner: None, first: 0, turns: 0, life_by_seat: vec![0; n_seats], error: Some(why) }
        }
    }
}

impl HostRuntime for Hosts {
    fn simulate_game(&self, req: SimGameRequest, cancelled: Arc<AtomicBool>) -> SimGameResult {
        let card_db = db();
        simulate_ai_game(&card_db, req, cancelled)
    }

    fn export_puzzle(
        &self,
        game_id: &str,
        user: &str,
        name: Option<&str>,
        text: Option<&str>,
        objective: Option<&str>,
    ) -> Result<Value, String> {
        let Some(hosted) = self.get(game_id) else {
            return Err("That game isn't running.".into());
        };
        let Some(seat) = hosted.seat_of(Some(user)) else {
            return Err("You are not seated in that game.".into());
        };
        if hosted.human_count() != 1 || hosted.is_competitive() {
            return Err("Puzzles can only be saved from non-competitive solo games.".into());
        }
        if let Some(table) = self.lobby.as_ref().and_then(|l| l.table_for_game(game_id)) {
            if is_competitive_options(&table.options) {
                return Err("Puzzles can only be saved from non-competitive solo games.".into());
            }
        }
        hosted.export_puzzle_for_seat(seat, name, text, objective)
    }
}

/// True when a table's options or `HOST_GAME` data mark a game as competitive or practice-restricted.
pub(crate) fn is_competitive_options(obj: &Value) -> bool {
    let Some(map) = obj.as_object() else { return false };
    if map.get("rated").and_then(Value::as_bool).unwrap_or(false)
        || map.get("ladder").and_then(Value::as_bool).unwrap_or(false)
        || map.get("careerPayout").and_then(Value::as_bool).unwrap_or(false)
    {
        return true;
    }
    if map.get("career").is_some_and(|v| !v.is_null() && *v != Value::Bool(false))
        || map.get("payout").is_some_and(|v| !v.is_null() && *v != Value::Bool(false))
    {
        return true;
    }
    if map.get("tournamentId").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty()) {
        return true;
    }
    match map.get("noPractice") {
        Some(Value::Bool(true)) => true,
        Some(Value::String(s)) if !s.trim().is_empty() => true,
        _ => false,
    }
}

/// True when `HOST_GAME` data or its backing lobby table carries a password.
fn is_password_protected(data: &Value, table: Option<&playmat_platform::lobby::TableEntry>) -> bool {
    if table.is_some_and(|t| !t.password.is_empty()) {
        return true;
    }
    if data.get("passworded").and_then(Value::as_bool).unwrap_or(false)
        || data.get("passwordProtected").and_then(Value::as_bool).unwrap_or(false)
    {
        return true;
    }
    data.get("password").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
}

/// Strips hidden face-down card identities (`secondCardFace`, `original`, `alternateName`, controller-revealed names)
/// for spectators.
fn scrub_face_down_map(map: &mut Value) {
    let Some(objs) = map.as_object_mut() else { return };
    for card in objs.values_mut() {
        let Some(c) = card.as_object_mut() else { continue };
        let face_down = c.get("faceDown").and_then(Value::as_bool).unwrap_or(false)
            || c.get("isFaceDown").and_then(Value::as_bool).unwrap_or(false);
        if face_down {
            c.remove("secondCardFace");
            c.remove("original");
            c.remove("alternateName");
            if let Some(prefix) =
                c.get("name").and_then(Value::as_str).and_then(|name| name.split_once(": ")).map(|(p, _)| p.to_string())
            {
                c.insert("name".into(), json!(prefix));
                c.insert("displayName".into(), json!(prefix));
                c.insert("displayFullName".into(), json!(prefix));
            }
        }
    }
}

/// The board as a spectator sees it (`GameSessionWatcher`: a view for no player): no hand, nothing to play, nothing
/// looked at, the human's draws hidden, and face-down card identities scrubbed
fn watcher_view(human: &str, mut view: Value) -> Value {
    if let Some(v) = view.as_object_mut() {
        v.insert("myHand".into(), json!({}));
        v.insert("myPlayerId".into(), Value::Null);
        v.insert("special".into(), json!(false));
        v.insert("lookedAt".into(), json!([]));
        v.insert("opponentHands".into(), json!({}));
        v.insert("watchedHands".into(), json!({}));
        v.remove("canPlayObjects");
        if let Some(stack) = v.get_mut("stack") {
            scrub_face_down_map(stack);
        }
        if let Some(Value::Array(exiles)) = v.get_mut("exiles") {
            for zone in exiles.iter_mut() {
                scrub_face_down_map(zone);
            }
        }
        if let Some(Value::Array(events)) = v.get_mut("events") {
            for e in events.iter_mut() {
                if e["kind"] == "DRAW" && e["playerId"] == human {
                    if let Some(e) = e.as_object_mut() {
                        e.remove("targetId");
                    }
                }
            }
        }
        if let Some(Value::Array(players)) = v.get_mut("players") {
            for p in players {
                p["controlled"] = json!(false);
                if let Some(po) = p.as_object_mut() {
                    po.remove("libraryCards");
                    po.remove("topCard");
                }
                if let Some(bf) = p.get_mut("battlefield") {
                    scrub_face_down_map(bf);
                }
                if let Some(exile) = p.get_mut("exile") {
                    scrub_face_down_map(exile);
                }
            }
        }
    }
    view
}

/// A host callback as spectators get it: the board (a question's too, as an update), the log and the end; none for
/// what's only the human's (the questions, their own log lines)
fn watcher_event(game_id: &str, human: &str, e: &Value) -> Option<Value> {
    let method = e["method"].as_str()?;
    let data = &e["data"];
    match method {
        "GAME_INIT" | "GAME_UPDATE" => {
            Some(json!({"objectId": game_id, "method": method, "data": watcher_view(human, data.clone())}))
        }
        "CHATMESSAGE" | "GAME_OVER" | "GAME_ERROR" => Some(e.clone()),
        _ => {
            let view = data.get("gameView").filter(|v| v.is_object())?;
            Some(json!({"objectId": game_id, "method": "GAME_UPDATE", "data": watcher_view(human, view.clone())}))
        }
    }
}

#[derive(Default)]
pub struct Hosts {
    pub enabled: bool,
    /// this gateway's id, which Java compares for the two players of a game between people (`gameHost:<id>`)
    pub instance: String,
    games: Mutex<HashMap<String, Arc<Hosted>>>,
    /// the games started here: a game between people comes in a `HOST_GAME` on each player's connection, and starts
    /// once
    seen: Mutex<HashSet<String>>,
    /// each hosted game's chat id, to its game
    chats: Mutex<HashMap<String, String>>,
    /// games started, and ended by how (`end_kind`): step E's gate is a week with no `error` or `panic`
    started: Mutex<u64>,
    /// where each game's record goes (`XMAGE_RUST_HOST_RECORDS`, a folder; playmat-host's `record.rs`), and how many
    /// records are kept (`XMAGE_RUST_HOST_RECORDS_KEEP`, 500 by default; the oldest go first)
    records: Option<PathBuf>,
    keep: usize,
    /// where each game's replay goes (`XMAGE_RUST_HOST_REPLAYS`: Java's `xmage.replays.dir`; playmat-host's
    /// `replay.rs`); none: hosted games have no replay
    replays: Option<PathBuf>,
    ended: Mutex<BTreeMap<&'static str, u64>>,
    /// Standalone lobby manager to report finished games when `java_url` is `None`.
    lobby: Option<Arc<playmat_platform::lobby::LobbyManager>>,
    /// Full standalone platform services (`games`, `lobby`, `ladder`, `events`, `career_modes`, `admin`).
    platform: Option<Arc<playmat_platform::Platform>>,
}

/// Deletes the oldest game records (`*.jsonl`) in `dir` past the newest `keep`
fn prune(dir: &Path, keep: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "jsonl"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if files.len() <= keep {
        return;
    }
    files.sort();
    for (_, path) in &files[..files.len() - keep] {
        let _ = std::fs::remove_file(path);
    }
}

/// How a hosted game ended, from its reason: `over` (played out), `conceded` (the game, or the match: `quit`),
/// `timed out` (a player's priority timer ran out), `stopped` (no answer for 30 minutes, or the player left), `error`
/// (the host stopped on an error, or couldn't start) or `panic`
pub fn end_kind(reason: &str) -> &'static str {
    match reason {
        "over" => "over",
        "conceded" | "quit" => "conceded",
        "timed out" => "timed out",
        "stopped" => "stopped",
        r if r.starts_with("error") => "error",
        _ => "panic",
    }
}

fn db() -> Arc<CardDb> {
    static DB: OnceLock<Arc<CardDb>> = OnceLock::new();
    DB.get_or_init(|| Arc::new(playmat_engine::cards())).clone()
}

impl Hosts {
    pub fn new(enabled: bool) -> Hosts {
        Self::with_lobby(enabled, None)
    }

    pub fn with_lobby(enabled: bool, lobby: Option<Arc<playmat_platform::lobby::LobbyManager>>) -> Hosts {
        Self::build(enabled, lobby, None)
    }

    pub fn with_platform(enabled: bool, platform: Arc<playmat_platform::Platform>) -> Hosts {
        let lobby = platform.lobby.clone();
        Self::build(enabled, lobby, Some(platform))
    }

    fn build(
        enabled: bool,
        lobby: Option<Arc<playmat_platform::lobby::LobbyManager>>,
        platform: Option<Arc<playmat_platform::Platform>>,
    ) -> Hosts {
        if enabled {
            // the card pool loads in the background, so the first game doesn't wait for it
            std::thread::spawn(db);
        }
        let records = std::env::var_os("XMAGE_RUST_HOST_RECORDS").filter(|v| !v.is_empty()).map(PathBuf::from);
        let keep = std::env::var("XMAGE_RUST_HOST_RECORDS_KEEP").ok().and_then(|v| v.parse().ok()).unwrap_or(500);
        if let (true, Some(dir)) = (enabled, &records) {
            info!("Rust host: game records in {} (the last {keep})", dir.display());
        }
        let replays = std::env::var_os("XMAGE_RUST_HOST_REPLAYS").filter(|v| !v.is_empty()).map(PathBuf::from);
        let instance = format!("{:016x}", {
            use std::hash::{BuildHasher, Hasher};
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u128(
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(),
            );
            h.write_u32(std::process::id());
            h.finish()
        });
        Hosts { enabled, instance, records, keep, replays, lobby, platform, ..Hosts::default() }
    }

    pub fn with_replays(mut self, replays: Option<PathBuf>) -> Self {
        if self.replays.is_none() {
            self.replays = replays;
        }
        self
    }

    pub fn get(&self, game_id: &str) -> Option<Arc<Hosted>> {
        self.games.lock().unwrap().get(game_id).cloned()
    }

    /// A player changed their settings (`connectSetUserData`): their games under way follow
    pub fn change_settings(&self, user: &str, user_data: &Value) {
        let games: Vec<Arc<Hosted>> = self.games.lock().unwrap().values().cloned().collect();
        for hosted in games {
            if let Some(seat) = hosted.seat_of(Some(user)) {
                hosted.call(seat, Call::Settings(user_data.clone(), None));
            }
        }
    }

    pub fn game_of_chat(&self, chat_id: &str) -> Option<String> {
        self.chats.lock().unwrap().get(chat_id).cloned()
    }

    pub fn count(&self) -> usize {
        self.games.lock().unwrap().len()
    }

    fn ended(&self, reason: &str) {
        *self.ended.lock().unwrap().entry(end_kind(reason)).or_default() += 1;
    }

    /// the counters `totals.rs` keeps across restarts
    pub fn counts(&self, into: &mut crate::totals::Counts) {
        into.host_games_started = *self.started.lock().unwrap();
        into.host_games_ended = self.ended.lock().unwrap().iter().map(|(k, v)| (k.to_string(), *v)).collect();
    }

    /// Starts the counters from what an earlier run counted
    pub fn restore(&self, counts: &crate::totals::Counts) {
        *self.started.lock().unwrap() = counts.host_games_started;
        let mut ended = self.ended.lock().unwrap();
        for (how, n) in &counts.host_games_ended {
            ended.insert(end_kind(how), *n);
        }
    }

    /// The counters for `/metrics`: games playing, started, and ended by how
    pub fn render(&self, out: &mut String) {
        let _ = writeln!(out, "# TYPE playmat_gateway_host_games_open gauge");
        let _ = writeln!(out, "playmat_gateway_host_games_open {}", self.count());
        let _ = writeln!(out, "# TYPE playmat_gateway_host_games_started_total counter");
        let _ = writeln!(out, "playmat_gateway_host_games_started_total {}", self.started.lock().unwrap());
        let _ = writeln!(out, "# TYPE playmat_gateway_host_games_ended_total counter");
        let ended = self.ended.lock().unwrap();
        for how in ["over", "conceded", "timed out", "stopped", "error", "panic"] {
            let n = ended.get(how).copied().unwrap_or(0);
            let _ = writeln!(out, "playmat_gateway_host_games_ended_total{{how=\"{how}\"}} {n}");
        }
    }

    /// Java's `HOST_GAME`, on the connection of `user` (each human player's in a game between people): starts the
    /// game once; its callbacks for that user's seat go to `subscriber`. The game's lines and its end are reported to
    /// Java at `java_url`.
    pub fn start(
        self: &Arc<Self>,
        event: &Value,
        subscriber: Subscriber,
        user: Option<String>,
        java_url: Option<url::Url>,
    ) {
        let Some(game_id) = event["objectId"].as_str().map(str::to_string) else { return };
        {
            let mut seen = self.seen.lock().unwrap();
            if seen.len() > 10_000 {
                seen.clear();
            }
            if !seen.insert(game_id.clone()) {
                // the other player's copy: their connection joins it with gameJoin
                if let Some(hosted) = self.get(&game_id) {
                    if let Some(seat) = hosted.seat_of(user.as_deref()) {
                        hosted.subscribe(seat, subscriber);
                    }
                }
                return;
            }
        }
        let data = &event["data"];
        let token = data["token"].as_str().unwrap_or("").to_string();
        let seed = data["seed"].as_i64().unwrap_or(0);
        let pairs = |names_v: &Value, prints_v: &Value| -> (Vec<String>, Vec<String>) {
            let names_raw: Vec<&str> =
                names_v.as_array().map(|d| d.iter().filter_map(|c| c.as_str()).collect()).unwrap_or_default();
            let prints_raw: Vec<&str> =
                prints_v.as_array().map(|d| d.iter().filter_map(|c| c.as_str()).collect()).unwrap_or_default();
            let mut names = Vec::with_capacity(names_raw.len());
            let mut prints = Vec::with_capacity(names_raw.len());
            for (idx, raw) in names_raw.into_iter().enumerate() {
                let trimmed = raw.trim();
                if !trimmed.is_empty() {
                    names.push(trimmed.to_string());
                    if let Some(p) = prints_raw.get(idx) {
                        prints.push((*p).to_string());
                    }
                }
            }
            (names, prints)
        };
        let seats: Vec<SeatStart> = data["seats"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|s| {
                        let (deck, printings) = pairs(&s["deck"], &s["printings"]);
                        let (commanders, commander_printings) = pairs(&s["commanders"], &s["commanderPrintings"]);
                        let (sideboard, sideboard_printings) = pairs(&s["sideboard"], &s["sideboardPrintings"]);
                        SeatStart {
                            player_id: s["playerId"].as_str().unwrap_or("").to_string(),
                            name: s["name"].as_str().unwrap_or("").to_string(),
                            human: s["human"].as_bool().unwrap_or(false),
                            deck,
                            printings,
                            commanders,
                            commander_printings,
                            sideboard,
                            sideboard_printings,
                            user_data: s.get("userData").cloned(),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let players: Vec<String> = seats.iter().map(|s| s.player_id.clone()).collect();
        let seat_names: Vec<String> = seats.iter().map(|s| s.name.clone()).collect();
        let secs = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok());
        let left: Vec<Option<u32>> =
            data["seats"].as_array().into_iter().flatten().map(|s| secs(&s["priorityTimeLeft"])).collect();
        let timer = Timer {
            priority_secs: secs(&data["priorityTime"]).unwrap_or(0),
            buffer_secs: secs(&data["bufferTime"]).unwrap_or(0),
            left,
        };
        // a match's next game: its last loser chooses who plays first
        let chooser = data["chooser"].as_str().filter(|c| !c.is_empty()).map(str::to_string);
        let record = self.records.as_ref().map(|dir| {
            prune(dir, self.keep.saturating_sub(1));
            dir.join(format!("{game_id}.jsonl"))
        });
        // (a saved game carried on keeps its own: `Host` plays it by its first game's rules)
        let rules = playmat_host::TableRules { alike_runs: true, ..playmat_host::TableRules::of(data) };
        // the replay goes where Java keeps its games' (XMAGE_RUST_HOST_REPLAYS: its xmage.replays.dir), listed at the end
        let replay = self.replays.as_ref().map(|dir| dir.join(format!("{game_id}.ndjson.gz.part")));
        // a saved game carried on: the earlier game's line to the turn
        let prelude = match data.get("prelude").filter(|p| p.is_object()) {
            Some(p) => match playmat_host::record::prelude_of(p) {
                Some(p) => Some(p),
                None => {
                    warn!("Rust host: game {game_id}'s saved line can't be read");
                    None
                }
            },
            None => None,
        };
        let infos: Vec<SeatInfo> = seats
            .iter()
            .map(|s| SeatInfo { player_id: s.player_id.clone(), name: s.name.clone(), human: s.human })
            .collect();
        let table_entry = self.lobby.as_ref().and_then(|l| l.table_for_game(&game_id));
        let table_opts = table_entry.as_ref().map(|t| &t.options);
        let competitive = is_competitive_options(data) || table_opts.is_some_and(is_competitive_options);
        let spectators_allowed = data.get("spectatorsAllowed").and_then(Value::as_bool).unwrap_or(true)
            && table_opts.and_then(|o| o.get("spectatorsAllowed").and_then(Value::as_bool)).unwrap_or(true);
        let password_protected = is_password_protected(data, table_entry.as_ref());
        let local_ai_owner = data.get("localAi").filter(|v| v.is_object()).and_then(|v| {
            v.get("ownerUser")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| table_entry.as_ref().map(|t| t.owner.clone()))
        });
        let replay_ctx = ReplayContext {
            replays_dir: self.replays.clone(),
            table_id: data["tableId"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
            game_type: data["gameType"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
            players: infos
                .iter()
                .map(|s| playmat_platform::game_api::HostedReplayPlayer { name: s.name.clone(), human: s.human })
                .collect(),
            started_at: playmat_platform::session::now_ms(),
            private: password_protected || !spectators_allowed,
            spectators_allowed,
        };
        let standalone_meta = StandaloneMeta {
            match_id: data["matchId"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
            tournament_id: data["tournamentId"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
            career: data.get("career").filter(|v| v.is_object()).cloned(),
        };
        let allow_unverified = match std::env::var("XMAGE_RUST_HOST_ALLOW_UNVERIFIED") {
            Ok(v) if matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "on" | "yes") => true,
            Ok(v) if matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "0" | "off" | "no") => false,
            _ => java_url.is_none(),
        };
        let start = Start {
            game_id: game_id.clone(),
            seed,
            seats,
            rules,
            timer,
            chooser,
            record,
            replay,
            log_to: None,
            drop_stale: true,
            prelude,
            lines: data["lines"].as_bool().unwrap_or(false),
            allow_unverified,
        };
        // known before the game starts, so its calls (the client joins at once) wait for it
        let chat_id = playmat_host::ids::Ids::chat_of(&game_id);
        let (calls, calls_in) = std::sync::mpsc::channel();
        let watch = infos.iter().position(|s| s.human).unwrap_or(0);
        let human = infos.get(watch).map(|s| s.player_id.clone()).unwrap_or_default();
        let mut hosted = Hosted {
            calls: Mutex::new(calls.clone()),
            seats: infos,
            subscribers: Mutex::new(Vec::new()),
            watchers: Mutex::new(Vec::new()),
            watched: Mutex::new(None),
            latest_views: Mutex::new(HashMap::new()),
            watch,
            human,
            chat_id: chat_id.clone(),
            token: token.clone(),
            competitive,
            spectators_allowed,
            password_protected,
            local_ai_owner,
            assist_in_flight: Arc::new(AtomicBool::new(false)),
            ai_eval_inbox: Mutex::new(None),
        };
        if let Some(seat) = hosted.seat_of(user.as_deref()) {
            hosted.subscribers = Mutex::new(vec![(seat, subscriber.clone())]);
        }
        let hosted = Arc::new(hosted);
        self.games.lock().unwrap().insert(game_id.clone(), hosted.clone());
        *self.started.lock().unwrap() += 1;
        self.chats.lock().unwrap().insert(chat_id.clone(), game_id.clone());
        let handle = tokio::runtime::Handle::current();
        let hosts = self.clone();
        // a thread of its own: it waits on the game's events
        std::thread::Builder::new()
            .name(format!("host events {game_id}"))
            .spawn(move || {
                if start.allow_unverified {
                    let mut warned = std::collections::HashSet::new();
                    for s in start.seats.iter().chain(start.prelude.iter().flat_map(|p| p.start.seats.iter())) {
                        for c in s.deck.iter().chain(s.commanders.iter()).chain(s.sideboard.iter()) {
                            if db().get(c).is_some() && !playmat_engine::is_verified(c) && warned.insert(c.as_str()) {
                                warn!("Rust host: allowing unverified translated card in standalone mode: {c}");
                            }
                        }
                    }
                }
                let game = match HostedGame::start_with(start, db(), (calls, calls_in)) {
                    Ok(g) => g,
                    Err(why) => {
                        hosts.games.lock().unwrap().remove(&game_id);
                        hosts.chats.lock().unwrap().remove(&chat_id);
                        warn!("Rust host: game {game_id} can't start: {why}");
                        let over = json!({"objectId": game_id, "method": "GAME_OVER",
                            "data": {"message": format!("The game couldn't start on the Rust host: {why}")}});
                        let _ = subscriber.events.send(over.clone());
                        hosted.echo(None, over);
                        hosts.ended("error: can't start");
                        let end = Report {
                            winner: None,
                            turns: 0,
                            reason: format!("error: {why}"),
                            time_left: Value::Null,
                            summary: Value::Null,
                        };
                        handle.spawn(report(
                            java_url,
                            hosts.lobby.clone(),
                            hosts.platform.clone(),
                            game_id,
                            token,
                            end,
                            None,
                            Some(replay_ctx),
                            hosted.watcher_names(),
                            Some(standalone_meta),
                        ));
                        return;
                    }
                };
                *hosted.ai_eval_inbox.lock().unwrap() = Some(game.ai_eval_inbox());
                let (_, events, thread) = game.split();
                info!("Rust host: game {game_id} started");
                while let Ok(e) = events.recv() {
                    let e: Event = e;
                    if e.method == "HOST_TURN" {
                        // the gateway's own: the game's line to this turn, for Java's saves / standalone GameManager
                        handle.spawn(turn(
                            java_url.clone(),
                            hosts.platform.clone(),
                            game_id.clone(),
                            hosted.token.clone(),
                            e.data,
                        ));
                        continue;
                    }
                    hosted.forward(&game_id, &e);
                }
                let ended = thread.join().unwrap_or(playmat_host::Ended {
                    reason: "panic: the host's thread".into(),
                    ..playmat_host::Ended::default()
                });
                hosts.games.lock().unwrap().remove(&game_id);
                hosts.chats.lock().unwrap().remove(&chat_id);
                let winner = ended.winner.and_then(|w| players.get(w).cloned());
                let winner_name = ended.winner.and_then(|w| seat_names.get(w).cloned());
                info!("Rust host: game {game_id} ended after {} turns: {}", ended.turns, ended.reason);
                hosts.ended(&ended.reason);
                let time_left = time_left(&players, &ended.time_left);
                let mut summary = ended.summary;
                if let Some(tallies_obj) = summary.get("tallies").and_then(Value::as_object).cloned() {
                    let mut by_name = serde_json::Map::new();
                    for (pid, name) in players.iter().zip(seat_names.iter()) {
                        if let Some(rep) = tallies_obj.get(pid) {
                            by_name.insert(name.to_lowercase(), rep.clone());
                        }
                    }
                    if !by_name.is_empty() {
                        if let Some(obj) = summary.as_object_mut() {
                            obj.insert("talliesByName".into(), Value::Object(by_name));
                        }
                    }
                }
                let end = Report { winner, turns: ended.turns, reason: ended.reason, time_left, summary };
                handle.spawn(report(
                    java_url,
                    hosts.lobby.clone(),
                    hosts.platform.clone(),
                    game_id,
                    token,
                    end,
                    winner_name,
                    Some(replay_ctx),
                    hosted.watcher_names(),
                    Some(standalone_meta),
                ));
            })
            .expect("a thread");
    }
}

/// Each player's priority time left, by player id, for the match's next game; null without a timer
fn time_left(players: &[String], left: &[Option<u32>]) -> Value {
    let map: serde_json::Map<String, Value> =
        players.iter().zip(left).filter_map(|(id, l)| l.map(|secs| (id.clone(), json!(secs)))).collect();
    if map.is_empty() {
        Value::Null
    } else {
        Value::Object(map)
    }
}

/// How a hosted game ended, for Java (`hostGameEnded`'s params after the game and the token)
struct Report {
    winner: Option<String>,
    turns: u32,
    reason: String,
    time_left: Value,
    summary: Value,
}

struct ReplayContext {
    replays_dir: Option<PathBuf>,
    table_id: Option<String>,
    game_type: Option<String>,
    players: Vec<playmat_platform::game_api::HostedReplayPlayer>,
    started_at: i64,
    private: bool,
    spectators_allowed: bool,
}

#[derive(Default)]
struct StandaloneMeta {
    match_id: Option<String>,
    tournament_id: Option<String>,
    career: Option<Value>,
}

/// `hostGameEnded` to Java, on a connection of its own (the player's may be gone); a few tries.
/// In standalone mode (`java_url` is `None`), records the finished game/match on `LobbyManager`,
/// finalizes any `.ndjson.gz.part` replay into `.ndjson.gz`, and dispatches ladder, tournament,
/// and career payout hooks once the match is complete.
#[allow(clippy::too_many_arguments)]
async fn report(
    java_url: Option<url::Url>,
    lobby: Option<Arc<playmat_platform::lobby::LobbyManager>>,
    platform: Option<Arc<playmat_platform::Platform>>,
    game_id: String,
    token: String,
    end: Report,
    winner_name: Option<String>,
    replay_ctx: Option<ReplayContext>,
    extra_watchers: Vec<String>,
    standalone_meta: Option<StandaloneMeta>,
) {
    let Some(java_url) = java_url else {
        let lobby_ref = platform.as_ref().and_then(|p| p.lobby.as_ref()).or(lobby.as_ref());
        let outcome = match lobby_ref {
            Some(lobby) => {
                lobby
                    .record_game_result_with_summary(
                        &game_id,
                        winner_name.as_deref(),
                        &end.reason,
                        end.turns,
                        Some(&end.time_left),
                        &extra_watchers,
                        Some(&end.summary),
                    )
                    .await
            }
            None => None,
        };
        let finished = outcome.as_ref().and_then(|o| o.finished.as_ref());
        if let Some(ctx) = replay_ctx.as_ref() {
            if let Some(replays_dir) = ctx.replays_dir.clone() {
                let result = match winner_name.as_deref().filter(|s| !s.is_empty()) {
                    Some(name) => format!("Player {name} is the winner"),
                    None => "Game is a draw".to_string(),
                };
                let ended_at = finished.map(|f| f.end_time).unwrap_or_else(playmat_platform::session::now_ms);
                let meta = playmat_platform::game_api::HostedReplayMetadata {
                    table_id: outcome.as_ref().map(|o| o.table_id.clone()).or_else(|| ctx.table_id.clone()),
                    table_name: outcome.as_ref().map(|o| o.table_name.clone()),
                    game_type: outcome.as_ref().map(|o| o.game_type.clone()).or_else(|| ctx.game_type.clone()),
                    deck_type: outcome.as_ref().map(|o| o.deck_type.clone()),
                    players: ctx.players.clone(),
                    started_at: ctx.started_at,
                    ended_at,
                    result,
                    turns: end.turns,
                    private: ctx.private,
                    spectators_allowed: ctx.spectators_allowed,
                };
                let gid = game_id.clone();
                match tokio::task::spawn_blocking(move || {
                    playmat_platform::game_api::finalize_hosted_replay(&replays_dir, &gid, &meta)
                })
                .await
                {
                    Ok(Ok(true)) => info!("Rust host: finalized replay for game {game_id}"),
                    Ok(Ok(false)) => {}
                    Ok(Err(e)) => warn!("Rust host: can't finalize replay for game {game_id}: {e}"),
                    Err(e) => warn!("Rust host: replay finalization task failed for {game_id}: {e}"),
                }
            }
        }
        let match_over = outcome.as_ref().is_none_or(|o| o.match_over);
        if !match_over {
            // Between Bo3 games: record revealed human cards and sideboard AI seats from their clean Game 1 base deck.
            if let (Some(eff), Some(platform), Some(lobby_mgr)) = (outcome.as_ref(), platform.as_ref(), lobby.as_ref())
            {
                if let Some(ladder) = &platform.ladder {
                    let revealed: Vec<String> = end
                        .summary
                        .get("revealedHumanCards")
                        .and_then(Value::as_array)
                        .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect())
                        .unwrap_or_default();
                    ladder.record_bo3_revealed(&eff.table_id, &revealed);
                    ladder.sideboard_table_bots(&eff.table_id, lobby_mgr);
                }
            }
        }
        if match_over {
            if let Some(platform) = platform {
                let meta = standalone_meta.unwrap_or_default();
                let fallback_outcome = if outcome.is_none() {
                    let table_id =
                        replay_ctx.as_ref().and_then(|c| c.table_id.clone()).unwrap_or_else(|| game_id.clone());
                    let seats: Vec<playmat_platform::lobby::SeatScore> = replay_ctx
                        .as_ref()
                        .map(|c| {
                            c.players
                                .iter()
                                .map(|p| playmat_platform::lobby::SeatScore {
                                    player_name: p.name.clone(),
                                    human: p.human,
                                    wins: usize::from(
                                        winner_name.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(&p.name)),
                                    ),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    let mut options = serde_json::Map::new();
                    if let Some(career) = meta.career.clone() {
                        options.insert("career".into(), career);
                    }
                    Some(playmat_platform::lobby::MatchEndOutcome {
                        table_id,
                        match_id: meta.match_id.clone(),
                        table_name: String::new(),
                        game_type: replay_ctx.as_ref().and_then(|c| c.game_type.clone()).unwrap_or_default(),
                        deck_type: String::new(),
                        options: Value::Object(options),
                        seats,
                        wins_needed: 1,
                        match_over: true,
                        match_winner: winner_name.clone(),
                        finished: None,
                    })
                } else {
                    None
                };
                let effective = outcome.as_ref().or(fallback_outcome.as_ref());
                if let Some(eff) = effective {
                    let seats_basic: Vec<(String, bool)> =
                        eff.seats.iter().map(|s| (s.player_name.clone(), s.human)).collect();
                    let seat_wins_usize: Vec<(String, usize)> =
                        eff.seats.iter().map(|s| (s.player_name.clone(), s.wins)).collect();
                    let ranked_summaries = if let Some(ladder) = &platform.ladder {
                        ladder
                            .finish_match_detailed(
                                &eff.table_id,
                                &game_id,
                                eff.match_winner.as_deref(),
                                &eff.options,
                                &seats_basic,
                                &seat_wins_usize,
                                end.turns,
                                Some(&end.summary),
                            )
                            .await
                    } else {
                        Vec::new()
                    };
                    let tid = eff
                        .options
                        .get("tournamentId")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .or(meta.tournament_id);
                    let mid = eff
                        .options
                        .get("tournamentMatchId")
                        .or_else(|| eff.options.get("matchId"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .or_else(|| eff.match_id.clone())
                        .or(meta.match_id)
                        .unwrap_or_else(|| eff.table_id.clone());
                    let seat_wins: Vec<(String, i32)> =
                        eff.seats.iter().map(|s| (s.player_name.clone(), s.wins as i32)).collect();
                    platform.events.record_match_result_by_names(
                        tid.as_deref(),
                        &mid,
                        eff.match_winner.as_deref(),
                        &seat_wins,
                    );
                    platform.flush_event_callbacks();
                    platform
                        .record_standalone_career_payout_with_ranked(
                            &game_id,
                            eff,
                            &end.reason,
                            end.turns,
                            &end.summary,
                            &ranked_summaries,
                        )
                        .await;
                }
            }
        }
        return;
    };
    let Report { winner, turns, reason, time_left, summary } = end;
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "hostGameEnded",
        "params": [game_id, token, winner.unwrap_or_default(), turns, reason, time_left, summary]});
    tell_java(java_url, request, 5).await;
}

/// `hostGameTurn` to Java, or to `GameManager::hostGameTurn` in standalone mode.
async fn turn(
    java_url: Option<url::Url>,
    platform: Option<Arc<playmat_platform::Platform>>,
    game_id: String,
    token: String,
    data: Value,
) {
    let Some(java_url) = java_url else {
        if let Some(games) = platform.as_ref().and_then(|p| p.games.as_ref()) {
            let req = playmat_protocol::jsonrpc::Request {
                id: None,
                method: "hostGameTurn".into(),
                params: vec![
                    json!(game_id),
                    json!(token),
                    data["turn"].clone(),
                    data["activePlayerId"].clone(),
                    data["line"].clone(),
                ],
            };
            let _ = games.call(&playmat_protocol::handlers::Caller::default(), &req).await;
        }
        if let Some(solo) = platform.as_ref().and_then(|p| p.solo.as_ref()) {
            let turn_num = data["turn"].as_i64().unwrap_or(0);
            let active = data["activePlayerId"].as_str().unwrap_or("");
            solo.record_turn(&game_id, None, turn_num, active, &data["line"]).await;
        }
        return;
    };
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "hostGameTurn",
        "params": [game_id, token, data["turn"], data["activePlayerId"], data["line"]]});
    tell_java(java_url, request, 2).await;
}

/// `hostGameAssisted` to Java: the host gave a Career game's player a hint, counted at once (`AdviceService`)
pub async fn assisted(java_url: Option<url::Url>, game_id: String, token: String, what: &str) {
    let Some(java_url) = java_url else { return };
    let request = json!({"jsonrpc": "2.0", "id": 1, "method": "hostGameAssisted", "params": [game_id, token, what]});
    tell_java(java_url, request, 3).await;
}

/// A call of the gateway's own to Java, on a connection of its own; a few tries
async fn tell_java(java_url: url::Url, request: Value, tries: u64) {
    use futures_util::{SinkExt, StreamExt};
    let method = request["method"].as_str().unwrap_or("").to_string();
    for attempt in 0..tries {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_secs(2 * attempt)).await;
        }
        let Ok(mut ws) = yawc::WebSocket::connect(java_url.clone()).await else { continue };
        if ws.send(yawc::Frame::text(bytes::Bytes::from(request.to_string()))).await.is_err() {
            continue;
        }
        while let Some(frame) = ws.next().await {
            if frame.opcode() != yawc::OpCode::Text {
                continue;
            }
            let Ok(reply) = serde_json::from_str::<Value>(frame.as_str()) else { continue };
            if reply.get("id") == Some(&json!(1)) {
                if reply.get("result") != Some(&Value::Bool(true)) {
                    warn!("Rust host: Java didn't take game {}'s {method}: {reply}", request["params"][0]);
                }
                let _ = ws.close().await;
                return;
            }
        }
    }
    warn!("Rust host: couldn't tell Java game {}'s {method}", request["params"][0]);
}

/// A player's chat line as Java's `CHATMESSAGE` (`TALK`, blue, HTML escaped, as `HtmlEscape.escapeHtml4`)
pub fn talk(chat_id: &str, user: &str, message: &str) -> Value {
    let mut escaped = String::with_capacity(message.len());
    for c in message.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            c => escaped.push(c),
        }
    }
    let time =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    json!({"objectId": chat_id, "method": "CHATMESSAGE", "data": {"username": user, "message": escaped, "time": time,
        "color": "BLUE", "messageType": "TALK"}})
}

/// The game a call is about, and where in its params the game id is, for the calls the host takes
pub fn game_param(method: &str) -> Option<usize> {
    Some(match method {
        "gameJoin" | "gameResync" | "gameStateResync" | "matchQuit" | "sendPlayerUUID" | "sendPlayerString"
        | "sendPlayerBoolean" | "sendPlayerInteger" | "sendPlayerManaType" | "chatFindByGame" | "gameWatchStart"
        | "gameWatchStop" | "gameWatchers" | "gameAdvise" | "gamePractice" | "aiEvalReply" => 0,
        "sendPlayerAction" => 1,
        _ => return None,
    })
}

/// A game call as the host's: None for one it only acknowledges
pub fn call_of(method: &str, params: &[Value]) -> Option<Call> {
    let p = |i: usize| params.get(i).cloned().unwrap_or(Value::Null);
    Some(match method {
        "gameJoin" => Call::Join,
        "gameResync" | "gameStateResync" => Call::Resync,
        "matchQuit" => Call::Quit,
        "sendPlayerUUID" => Call::Uuid(p(2).as_str().map(str::to_string)),
        "sendPlayerString" => Call::Str(p(2).as_str().unwrap_or("").to_string()),
        "sendPlayerBoolean" => Call::Bool(p(2).as_bool().unwrap_or(false)),
        "sendPlayerInteger" => Call::Int(p(2).as_i64().unwrap_or(0) as i32),
        "sendPlayerManaType" => Call::ManaType(p(3).as_str().unwrap_or("").to_string()),
        "sendPlayerAction" => {
            let data = p(3);
            Call::Action(p(0).as_str().unwrap_or("").to_string(), (!data.is_null()).then_some(data))
        }
        _ => return None,
    })
}

#[cfg(test)]
pub(crate) fn insert_test_hosted(
    hosts: &Hosts,
    game_id: &str,
    chat_id: &str,
    seats: Vec<SeatInfo>,
    competitive: bool,
    spectators_allowed: bool,
) -> (Arc<Hosted>, std::sync::mpsc::Receiver<(usize, Call)>) {
    insert_test_hosted_full(hosts, game_id, chat_id, seats, competitive, spectators_allowed, false, None)
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_test_hosted_full(
    hosts: &Hosts,
    game_id: &str,
    chat_id: &str,
    seats: Vec<SeatInfo>,
    competitive: bool,
    spectators_allowed: bool,
    password_protected: bool,
    local_ai_owner: Option<String>,
) -> (Arc<Hosted>, std::sync::mpsc::Receiver<(usize, Call)>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let watch = seats.iter().position(|s| s.human).unwrap_or(0);
    let human = seats.get(watch).map(|s| s.player_id.clone()).unwrap_or_default();
    let hosted = Arc::new(Hosted {
        calls: Mutex::new(tx),
        seats,
        subscribers: Mutex::new(Vec::new()),
        watchers: Mutex::new(Vec::new()),
        watched: Mutex::new(None),
        latest_views: Mutex::new(HashMap::new()),
        watch,
        human,
        chat_id: chat_id.to_string(),
        token: "test-token".into(),
        competitive,
        spectators_allowed,
        password_protected,
        local_ai_owner,
        assist_in_flight: Arc::new(AtomicBool::new(false)),
        ai_eval_inbox: Mutex::new(None),
    });
    hosts.games.lock().unwrap().insert(game_id.to_string(), hosted.clone());
    hosts.chats.lock().unwrap().insert(chat_id.to_string(), game_id.to_string());
    (hosted, rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prune_keeps_the_newest() {
        let dir = std::env::temp_dir().join(format!("playmat-prune-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..5 {
            std::fs::write(dir.join(format!("g{i}.jsonl")), "{}").unwrap();
            // distinct times, oldest first
            let t = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000 + i);
            std::fs::File::options()
                .write(true)
                .open(dir.join(format!("g{i}.jsonl")))
                .unwrap()
                .set_modified(t)
                .unwrap();
        }
        std::fs::write(dir.join("other.txt"), "").unwrap();
        prune(&dir, 2);
        let mut left: Vec<String> =
            std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["g3.jsonl", "g4.jsonl", "other.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn host_metrics() {
        assert_eq!(end_kind("over"), "over");
        assert_eq!(end_kind("quit"), "conceded");
        assert_eq!(end_kind("timed out"), "timed out");
        let players = vec!["a".to_string(), "b".to_string()];
        assert_eq!(time_left(&players, &[Some(40), Some(0)]), json!({"a": 40, "b": 0}));
        assert_eq!(time_left(&players, &[None, None]), Value::Null);
        assert_eq!(end_kind("error: no such card"), "error");
        assert_eq!(end_kind("panic: the host's thread"), "panic");
        let hosts = Hosts::default();
        hosts.ended("over");
        hosts.ended("over");
        hosts.ended("error: x");
        let mut out = String::new();
        hosts.render(&mut out);
        assert!(out.contains("playmat_gateway_host_games_ended_total{how=\"over\"} 2"));
        assert!(out.contains("playmat_gateway_host_games_ended_total{how=\"error\"} 1"));
        assert!(out.contains("playmat_gateway_host_games_ended_total{how=\"panic\"} 0"));
        assert!(out.contains("playmat_gateway_host_games_open 0"));
    }

    #[test]
    fn changed_settings_go_to_the_players_own_games() {
        let hosts = Hosts::new(false);
        let seat = |name: &str, human: bool| SeatInfo { player_id: name.into(), name: name.into(), human };
        let (_a, mine) =
            insert_test_hosted(&hosts, "g1", "c1", vec![seat("Bea", true), seat("Ann", true)], false, true);
        let (_b, other) =
            insert_test_hosted(&hosts, "g2", "c2", vec![seat("Cat", true), seat("Ann", false)], false, true);
        hosts.change_settings("ann", &json!({"passPriorityCast": true}));
        let call = mine.try_recv().expect("their game");
        assert!(matches!(call, (1, Call::Settings(s, None)) if s["passPriorityCast"] == true));
        assert!(mine.try_recv().is_err() && other.try_recv().is_err());
    }

    #[test]
    fn a_chat_line_is_escaped_as_javas() {
        let e = talk("c", "ann", "<b>hi</b> & 'bye'");
        assert_eq!(e["method"], "CHATMESSAGE");
        assert_eq!(e["data"]["message"], "&lt;b&gt;hi&lt;/b&gt; &amp; &#39;bye&#39;");
        assert_eq!(e["data"]["messageType"], "TALK");
        assert_eq!(game_param("gameEmote"), None);
    }

    fn hosted(seats: Vec<SeatInfo>) -> Hosted {
        Hosted {
            calls: Mutex::new(std::sync::mpsc::channel().0),
            seats,
            subscribers: Mutex::new(Vec::new()),
            watchers: Mutex::new(Vec::new()),
            watched: Mutex::new(None),
            latest_views: Mutex::new(HashMap::new()),
            watch: 0,
            human: String::new(),
            chat_id: String::new(),
            token: String::new(),
            competitive: false,
            spectators_allowed: true,
            password_protected: false,
            local_ai_owner: None,
            assist_in_flight: Arc::new(AtomicBool::new(false)),
            ai_eval_inbox: Mutex::new(None),
        }
    }

    #[test]
    fn calls_go_to_their_users_seat() {
        let seat = |name: &str, human: bool| SeatInfo { player_id: format!("p-{name}"), name: name.into(), human };
        let people = hosted(vec![seat("Ann", true), seat("bob", true)]);
        assert_eq!(people.seat_of(Some("ann")), Some(0), "names match as XMage's do, case aside");
        assert_eq!(people.seat_of(Some("Bob")), Some(1));
        assert_eq!(people.seat_of(Some("eve")), None, "a spectator is nobody's seat");
        assert_eq!(people.seat_of(None), None, "an unknown user isn't guessed between two");
        let solo = hosted(vec![seat("Computer", false), seat("ann", true)]);
        assert_eq!(solo.seat_of(Some("Computer")), None, "nobody plays the AI's seat");
        assert_eq!(solo.seat_of(None), None, "an unauthenticated caller never claims the solo human seat");
        // a seat's callbacks go to its tabs only; the log to both
        let (a, mut a_rx) = tokio::sync::mpsc::unbounded_channel();
        let (b, mut b_rx) = tokio::sync::mpsc::unbounded_channel();
        people.subscribe(0, Subscriber { connection: 1, events: a });
        people.subscribe(1, Subscriber { connection: 2, events: b });
        let e = |to| Event { method: "GAME_UPDATE".into(), object_id: "g".into(), data: json!({}), to };
        people.forward("g", &e(Some(1)));
        assert!(a_rx.try_recv().is_err() && b_rx.try_recv().is_ok());
        people.forward("g", &Event { method: "CHATMESSAGE".into(), ..e(None) });
        assert!(a_rx.try_recv().is_ok() && b_rx.try_recv().is_ok());
    }

    #[test]
    fn a_spectator_sees_no_hand() {
        let view = json!({"myHand": {"c1": {}}, "myPlayerId": "h", "canPlayObjects": {"objects": {}}, "lookedAt": [{}],
            "players": [{"playerId": "h", "controlled": true}],
            "events": [{"kind": "DRAW", "playerId": "h", "targetId": "c2"}, {"kind": "DRAW", "playerId": "a"}]});
        let ask = json!({"objectId": "g", "method": "GAME_TARGET", "data": {"message": "?", "gameView": view}});
        let w = watcher_event("g", "h", &ask).unwrap();
        assert_eq!(w["method"], "GAME_UPDATE", "a question is an update to a spectator");
        let v = &w["data"];
        assert_eq!(v["myHand"], json!({}));
        assert!(v.get("canPlayObjects").is_none());
        assert_eq!(v["myPlayerId"], Value::Null);
        assert_eq!(v["players"][0]["controlled"], false);
        assert!(v["events"][0].get("targetId").is_none(), "the human's draw is hidden");
        let only_human = json!({"objectId": "g", "method": "GAME_INFORM_PERSONAL", "data": {"message": "x"}});
        assert!(watcher_event("g", "h", &only_human).is_none());
    }

    #[test]
    fn a_spectator_before_the_first_board_gets_it() {
        let seat = |name: &str| SeatInfo { player_id: format!("p-{name}"), name: name.into(), human: true };
        let game = hosted(vec![seat("ann"), seat("bob")]);
        let (w, mut w_rx) = tokio::sync::mpsc::unbounded_channel();
        // the table started, the host hasn't sent a board yet
        assert!(game.watch("g", Subscriber { connection: 3, events: w }, "eve".into()));
        assert!(w_rx.try_recv().is_err(), "no board to send yet");
        let init =
            Event { method: "GAME_INIT".into(), object_id: "g".into(), data: json!({"players": []}), to: Some(0) };
        game.forward("g", &init);
        let first = w_rx.try_recv().expect("the first board");
        assert_eq!(first["method"], "GAME_INIT");
        assert!(w_rx.try_recv().is_err(), "once");
        // a later spectator gets the board at once
        let (late, mut late_rx) = tokio::sync::mpsc::unbounded_channel();
        assert!(game.watch("g", Subscriber { connection: 4, events: late }, "zed".into()));
        assert_eq!(late_rx.try_recv().unwrap()["method"], "GAME_INIT");
    }

    #[test]
    fn a_spectator_cannot_see_face_down_card_identities() {
        let view = json!({
            "myHand": {},
            "myPlayerId": "h",
            "players": [{
                "playerId": "h",
                "controlled": true,
                "battlefield": {
                    "b1": {
                        "name": "Morph: Secret Dragon",
                        "displayName": "Morph: Secret Dragon",
                        "faceDown": true,
                        "secondCardFace": {"name": "Secret Dragon"},
                        "original": {"name": "Secret Dragon"}
                    }
                }
            }],
            "stack": {
                "s1": {
                    "name": "Disguise: Hidden Card",
                    "faceDown": true,
                    "secondCardFace": {"name": "Hidden Card"}
                }
            }
        });
        let scrubbed = watcher_view("h", view);
        let perm = &scrubbed["players"][0]["battlefield"]["b1"];
        assert!(perm.get("secondCardFace").is_none());
        assert!(perm.get("original").is_none());
        assert_eq!(perm["name"], "Morph");
        let spell = &scrubbed["stack"]["s1"];
        assert!(spell.get("secondCardFace").is_none());
        assert_eq!(spell["name"], "Disguise");
    }

    #[tokio::test]
    async fn standalone_report_records_finished_match_on_lobby() {
        use playmat_platform::event::EventManager;
        use playmat_platform::lobby::{LobbyManager, MAIN_ROOM_ID};
        use playmat_platform::session::{ServerConfig, SessionManager};
        use playmat_protocol::handlers::Caller;
        use playmat_protocol::jsonrpc::{Outcome, Request};

        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions
            .call(
                &alice,
                &Request {
                    id: Some(json!(1)),
                    method: "connectUser".into(),
                    params: vec![json!("Alice"), json!(""), json!("s1")],
                },
            )
            .await;
        let Outcome::Result(tv) = lobby
            .call(
                &alice,
                &Request {
                    id: Some(json!(2)),
                    method: "roomCreateTable".into(),
                    params: vec![json!("s1"), json!(MAIN_ROOM_ID), json!({"name": "Solo Test"})],
                },
            )
            .await
        else {
            panic!("expected table");
        };
        let tid = tv["tableId"].as_str().unwrap().to_string();
        for (name, pt) in [("Alice", "HUMAN"), ("Bot", "COMPUTER_MAD")] {
            lobby
                .call(
                    &alice,
                    &Request {
                        id: Some(json!(3)),
                        method: "roomJoinTable".into(),
                        params: vec![
                            json!("s1"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!(name),
                            json!(pt),
                            json!(6),
                            json!({}),
                        ],
                    },
                )
                .await;
        }
        lobby
            .call(
                &alice,
                &Request {
                    id: Some(json!(4)),
                    method: "matchStart".into(),
                    params: vec![json!("s1"), json!(MAIN_ROOM_ID), json!(tid)],
                },
            )
            .await;
        let playmat_platform::session::PushEvent::Event(host_evt) = rx.try_recv().unwrap() else {
            panic!("expected HOST_GAME");
        };
        let gid = host_evt["objectId"].as_str().unwrap().to_string();

        let end = Report {
            winner: Some("pid-alice".into()),
            turns: 5,
            reason: "over".into(),
            time_left: Value::Null,
            summary: Value::Null,
        };
        report(
            None,
            Some(lobby.clone()),
            None,
            gid.clone(),
            "tok".into(),
            end,
            Some("Alice".into()),
            None,
            Vec::new(),
            None,
        )
        .await;

        assert_eq!(lobby.table_count(), 0);
        let Outcome::Result(finished) = lobby
            .call(
                &alice,
                &Request {
                    id: Some(json!(5)),
                    method: "roomGetFinishedMatches".into(),
                    params: vec![json!(MAIN_ROOM_ID)],
                },
            )
            .await
        else {
            panic!("expected finished matches");
        };
        assert_eq!(finished[0]["matchName"], "Solo Test");
        assert_eq!(finished[0]["result"], "Alice won (over)");
        assert_eq!(sessions.online_sessions()[0].playing, "");
    }

    #[tokio::test]
    async fn standalone_report_finalizes_replay_for_game_manager() {
        use playmat_host::replay::ReplayWriter;
        use playmat_platform::event::EventManager;
        use playmat_platform::game_api::{GameManager, HostedReplayPlayer};
        use playmat_platform::lobby::{LobbyManager, MAIN_ROOM_ID};
        use playmat_platform::session::{ServerConfig, SessionManager};
        use playmat_protocol::handlers::Caller;
        use playmat_protocol::jsonrpc::{Outcome, Request};

        let dir = std::env::temp_dir().join(format!("playmat-host-replay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let sessions =
            SessionManager::in_memory(ServerConfig { accounts: true, ..ServerConfig::default() }).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();
        let games = GameManager::new(dir.clone(), sessions.clone(), lobby.clone());

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller {
            user: Some("Alice".into()),
            ip: "127.0.0.1".into(),
            connection: 1,
            account: true,
            ..Caller::default()
        };
        assert_eq!(
            sessions
                .call(
                    &alice,
                    &Request {
                        id: Some(json!(0)),
                        method: "authRegister".into(),
                        params: vec![json!("s1"), json!("Alice"), json!("password123"), json!("alice@example.com")],
                    },
                )
                .await,
            Outcome::Result(Value::Bool(true))
        );
        assert_eq!(
            sessions
                .call(
                    &alice,
                    &Request {
                        id: Some(json!(1)),
                        method: "connectUser".into(),
                        params: vec![json!("Alice"), json!("password123"), json!("s1")],
                    },
                )
                .await,
            Outcome::Result(Value::Bool(true))
        );
        let Outcome::Result(tv) = lobby
            .call(
                &alice,
                &Request {
                    id: Some(json!(2)),
                    method: "roomCreateTable".into(),
                    params: vec![json!("s1"), json!(MAIN_ROOM_ID), json!({"name": "Replay Table"})],
                },
            )
            .await
        else {
            panic!("expected table");
        };
        let tid = tv["tableId"].as_str().unwrap().to_string();
        for (name, pt) in [("Alice", "HUMAN"), ("Bot", "COMPUTER_MAD")] {
            lobby
                .call(
                    &alice,
                    &Request {
                        id: Some(json!(3)),
                        method: "roomJoinTable".into(),
                        params: vec![
                            json!("s1"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!(name),
                            json!(pt),
                            json!(6),
                            json!({}),
                        ],
                    },
                )
                .await;
        }
        lobby
            .call(
                &alice,
                &Request {
                    id: Some(json!(4)),
                    method: "matchStart".into(),
                    params: vec![json!("s1"), json!(MAIN_ROOM_ID), json!(tid)],
                },
            )
            .await;
        let playmat_platform::session::PushEvent::Event(host_evt) = rx.try_recv().unwrap() else {
            panic!("expected HOST_GAME");
        };
        let gid = host_evt["objectId"].as_str().unwrap().to_string();

        // Simulate playmat-host writing `<gid>.ndjson.gz.part`
        let part_path = dir.join(format!("{gid}.ndjson.gz.part"));
        let mut writer = ReplayWriter::create(&part_path).unwrap();
        writer.frame(&json!({"turn": 1}), &[("Alice".into(), json!({"c1": {"name": "Mountain"}}))]);
        writer.log(&json!({"message": "Alice plays Mountain"}));
        assert_eq!(writer.finish(), 2);

        let end = Report {
            winner: Some("pid-alice".into()),
            turns: 3,
            reason: "over".into(),
            time_left: Value::Null,
            summary: json!({"replayEvents": 2}),
        };
        let ctx = ReplayContext {
            replays_dir: Some(dir.clone()),
            table_id: Some(tid.clone()),
            game_type: Some("Two Player Duel".into()),
            players: vec![
                HostedReplayPlayer { name: "Alice".into(), human: true },
                HostedReplayPlayer { name: "Bot".into(), human: false },
            ],
            started_at: 1_700_000_000_000,
            private: true,
            spectators_allowed: false,
        };
        report(
            None,
            Some(lobby.clone()),
            None,
            gid.clone(),
            "tok".into(),
            end,
            Some("Alice".into()),
            Some(ctx),
            Vec::new(),
            None,
        )
        .await;

        assert!(!part_path.exists());
        assert!(dir.join(format!("{gid}.ndjson.gz")).is_file());

        let Outcome::Result(list) =
            games.call(&alice, &Request { id: Some(json!(5)), method: "replayList".into(), params: vec![] }).await
        else {
            panic!("expected replayList");
        };
        assert_eq!(list.as_array().unwrap().len(), 1);
        assert_eq!(list[0]["gameId"], gid);
        assert_eq!(list[0]["tableName"], "Replay Table");
        assert_eq!(list[0]["result"], "Player Alice is the winner");
        assert_eq!(list[0]["turns"], 3);
        assert_eq!(list[0]["events"], 2);

        let Outcome::Result(page) = games
            .call(
                &alice,
                &Request {
                    id: Some(json!(6)),
                    method: "replayPage".into(),
                    params: vec![json!(gid), json!(0), json!(10)],
                },
            )
            .await
        else {
            panic!("expected replayPage");
        };
        assert_eq!(page["total"], 2);
        assert_eq!(page["events"][0]["myHand"]["c1"]["name"], "Mountain");
        assert!(page["events"][0].get("hands").is_none());
        assert_eq!(page["events"][1]["log"]["message"], "Alice plays Mountain");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn standalone_turn_and_report_wire_ladder_event_and_career_without_java() {
        use playmat_platform::career_modes::CareerModesManager;
        use playmat_platform::event::EventManager;
        use playmat_platform::game_api::GameManager;
        use playmat_platform::ladder::LadderManager;
        use playmat_platform::lobby::{LobbyManager, MAIN_ROOM_ID};
        use playmat_platform::session::{ServerConfig, SessionManager};
        use playmat_platform::solo::SoloManager;
        use playmat_platform::Platform;
        use playmat_protocol::handlers::Caller;
        use playmat_protocol::jsonrpc::{Outcome, Request};

        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events.clone()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games.clone()).await.unwrap();
        let ladder = LadderManager::in_memory(sessions.clone(), lobby.clone(), solo.clone()).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap();
        let platform = Platform::with_all_services(
            None,
            None,
            None,
            events.clone(),
            Some(sessions.clone()),
            Some(lobby.clone()),
            Some(games.clone()),
            Some(solo.clone()),
            Some(ladder.clone()),
            Some(cm.clone()),
            None,
        );

        let (tx_a, mut rx_a) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx_a);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let bob = Caller { user: Some("Bob".into()), ip: "127.0.0.2".into(), connection: 2, ..Caller::default() };
        sessions
            .call(
                &alice,
                &Request {
                    id: Some(json!(1)),
                    method: "connectUser".into(),
                    params: vec![json!("Alice"), json!(""), json!("s1")],
                },
            )
            .await;

        // 1. Standalone HOST_TURN forwards into GameManager::hostGameTurn & SoloManager::soloTurns
        turn(
            None,
            Some(platform.clone()),
            "g-turn-1".into(),
            "tok".into(),
            json!({
                "turn": 4,
                "activePlayerId": "p-alice",
                "line": {"turn": 4, "calls": [], "start": {"seats": [{"name": "Alice", "human": true}]}}
            }),
        )
        .await;
        let recorded = games.recorded_turns("g-turn-1");
        assert_eq!(recorded.len(), 1);
        assert_eq!(recorded[0]["turn"], 4);
        assert_eq!(recorded[0]["activePlayerId"], "p-alice");
        let Outcome::Result(solo_turns) = solo
            .call(&alice, &Request { id: Some(json!(2)), method: "soloTurns".into(), params: vec![json!("g-turn-1")] })
            .await
        else {
            panic!("expected soloTurns");
        };
        assert_eq!(solo_turns[0]["turn"], 4);

        // 2. Create a tournament pairing in EventManager + a ladderPlay game in LadderManager
        let tourney_view = events.create_tournament(
            "Alice",
            MAIN_ROOM_ID,
            &json!({"name": "Standalone Cup", "tournamentType": "Constructed Swiss", "winsNeeded": 1}),
        );
        let tourney_id = tourney_view["tournamentId"].as_str().unwrap().to_string();
        let tourney_table_id = tourney_view["tableId"].as_str().unwrap().to_string();
        assert_eq!(events.join_tournament(&tourney_table_id, "Alice", "HUMAN", 5, ""), Ok(true));
        assert_eq!(events.join_tournament(&tourney_table_id, "Bot", "COMPUTER_MAD", 5, ""), Ok(true));
        assert_eq!(events.start_tournament(&tourney_table_id, "Alice", None).await, Ok(true));
        let Outcome::Result(t_state) = events
            .call(
                &alice,
                &Request { id: Some(json!(3)), method: "tournamentFindById".into(), params: vec![json!(tourney_id)] },
                None,
            )
            .await
        else {
            panic!("expected tournamentFindById");
        };
        let pairing_match_id = t_state["rounds"][0]["games"][0]["matchId"].as_str().unwrap().to_string();

        // Also start a ladderPlay record to test ladder_games resolution
        let Outcome::Result(l_play) = ladder
            .call(
                &alice,
                &Request { id: Some(json!(4)), method: "ladderPlay".into(), params: vec![json!("standard")] },
                None,
            )
            .await
        else {
            panic!("expected ladderPlay");
        };
        let ladder_tid = l_play["tableId"].as_str().unwrap().to_string();
        // ladderPlay now spawns a real lobby table and pushes HOST_GAME + START_GAME + LADDER_MATCH_FOUND to Alice
        let playmat_platform::session::PushEvent::Event(ladder_host_evt) = rx_a.try_recv().unwrap() else {
            panic!("expected ladderPlay HOST_GAME");
        };
        assert_eq!(ladder_host_evt["method"], "HOST_GAME");
        assert_eq!(ladder_host_evt["data"]["tableId"], ladder_tid);
        let playmat_platform::session::PushEvent::Event(ladder_start_evt) = rx_a.try_recv().unwrap() else {
            panic!("expected ladderPlay START_GAME");
        };
        assert_eq!(ladder_start_evt["method"], "START_GAME");
        let playmat_platform::session::PushEvent::Event(ladder_found_evt) = rx_a.try_recv().unwrap() else {
            panic!("expected ladderPlay LADDER_MATCH_FOUND");
        };
        assert_eq!(ladder_found_evt["method"], "LADDER_MATCH_FOUND");

        // Launch a server-side lobby table carrying tournament + ladder + careerPayout metadata
        let (tid, gid) = lobby
            .create_and_start_match(
                "Alice",
                "Integrated Match",
                "Two Player Duel",
                "Constructed - Standard",
                json!({
                    "name": "Integrated Match",
                    "rated": true,
                    "queue": "open",
                    "format": "standard",
                    "careerPayout": true,
                    "tournamentId": tourney_id,
                    "tournamentMatchId": pairing_match_id,
                }),
                vec![
                    playmat_platform::lobby::SeatLaunch {
                        name: "Alice".into(),
                        player_type: "HUMAN".into(),
                        skill: 6,
                        deck: json!({}),
                    },
                    playmat_platform::lobby::SeatLaunch {
                        name: "Bot".into(),
                        player_type: "COMPUTER_MAD".into(),
                        skill: 6,
                        deck: json!({}),
                    },
                ],
            )
            .expect("create_and_start_match");
        events.register_launched_pairing(&tourney_id, &pairing_match_id, &tid);
        while rx_a.try_recv().is_ok() {}

        let end = Report {
            winner: Some("pid-alice".into()),
            turns: 6,
            reason: "over".into(),
            time_left: Value::Null,
            summary: Value::Null,
        };
        report(
            None,
            Some(lobby.clone()),
            Some(platform.clone()),
            gid.clone(),
            "tok".into(),
            end,
            Some("Alice".into()),
            None,
            Vec::new(),
            None,
        )
        .await;

        // Tournament pairing recorded and points awarded
        let Outcome::Result(t_after) = events
            .call(
                &bob,
                &Request { id: Some(json!(8)), method: "tournamentFindById".into(), params: vec![json!(tourney_id)] },
                None,
            )
            .await
        else {
            panic!("expected tournamentFindById");
        };
        assert_eq!(t_after["rounds"][0]["games"][0]["state"], "Finished");
        let alice_standing = t_after["players"].as_array().unwrap().iter().find(|p| p["name"] == "Alice").unwrap();
        assert_eq!(alice_standing["points"], 3);

        // Ladder outcome recorded via rated options
        let Outcome::Result(lad_after) = ladder
            .call(
                &alice,
                &Request {
                    id: Some(json!(9)),
                    method: "ladderState".into(),
                    params: vec![json!("standard"), json!("open")],
                },
                None,
            )
            .await
        else {
            panic!("expected ladderState");
        };
        assert_eq!(lad_after["won"], 1);
        assert_eq!(lad_after["step"], 1);

        // Also verify standalone report on a ladderPlay tableId directly updates ladder_games + standings
        let end_ladder = Report {
            winner: Some("pid-alice".into()),
            turns: 5,
            reason: "over".into(),
            time_left: Value::Null,
            summary: Value::Null,
        };
        report(
            None,
            None,
            Some(platform.clone()),
            "g-ladder-direct".into(),
            "tok".into(),
            end_ladder,
            Some("Alice".into()),
            Some(ReplayContext {
                replays_dir: None,
                table_id: Some(ladder_tid.clone()),
                game_type: Some("Two Player Duel".into()),
                players: vec![],
                started_at: 1000,
                private: false,
                spectators_allowed: true,
            }),
            Vec::new(),
            None,
        )
        .await;
        let Outcome::Result(lad_res) = ladder
            .call(
                &alice,
                &Request { id: Some(json!(10)), method: "ladderResult".into(), params: vec![json!(ladder_tid)] },
                None,
            )
            .await
        else {
            panic!("expected ladderResult");
        };
        assert_eq!(lad_res["status"], "won");
        assert_eq!(lad_res["delta"], 1);

        // Career payout recorded in unified profile table
        let Outcome::Result(c_state) =
            cm.call(&alice, &Request { id: Some(json!(11)), method: "careerState".into(), params: vec![] }, None).await
        else {
            panic!("expected careerState");
        };
        assert_eq!(c_state["profile"]["coins"], 25);
        assert_eq!(c_state["profile"]["xp"], 50);
        assert_eq!(c_state["profile"]["wins"], 1);
    }

    #[tokio::test]
    async fn ranked_bo3_sideboard_and_career_result_fields() {
        use playmat_platform::career_modes::CareerModesManager;
        use playmat_platform::event::EventManager;
        use playmat_platform::game_api::GameManager;
        use playmat_platform::ladder::LadderManager;
        use playmat_platform::lobby::LobbyManager;
        use playmat_platform::session::{ServerConfig, SessionManager};
        use playmat_platform::solo::SoloManager;
        use playmat_platform::Platform;
        use playmat_protocol::handlers::Caller;
        use playmat_protocol::jsonrpc::{Outcome, Request};

        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events.clone()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games.clone()).await.unwrap();
        let ladder = LadderManager::in_memory(sessions.clone(), lobby.clone(), solo.clone()).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap();
        let platform = Platform::with_all_services(
            None,
            None,
            None,
            events,
            Some(sessions.clone()),
            Some(lobby.clone()),
            Some(games),
            Some(solo),
            Some(ladder.clone()),
            Some(cm.clone()),
            None,
        );

        let (tx_a, mut rx_a) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx_a);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions
            .call(
                &alice,
                &Request {
                    id: Some(json!(1)),
                    method: "connectUser".into(),
                    params: vec![json!("Alice"), json!(""), json!("s1")],
                },
            )
            .await;

        // Start a Bo3 ranked match
        let deck = json!({
            "name": "Alice Red",
            "cards": [{"name": "Mountain", "count": 20}, {"name": "Monastery Swiftspear", "count": 4}, {"name": "Lightning Bolt", "count": 4}, {"name": "Shock", "count": 32}],
            "sideboard": [{"name": "Abrade", "count": 4}],
        });
        let Outcome::Result(played) = ladder
            .call(
                &alice,
                &Request {
                    id: Some(json!(1)),
                    method: "ladderPlay".into(),
                    params: vec![json!("standard"), deck.clone(), json!("bo3")],
                },
                None,
            )
            .await
        else {
            panic!("expected ladderPlay bo3");
        };
        let tid = played["tableId"].as_str().unwrap().to_string();
        let gid1 = played["gameId"].as_str().unwrap().to_string();
        let opp_name = played["opponent"]["name"].as_str().unwrap().to_string();
        assert!(!opp_name.is_empty());

        let mut host1 = None;
        while let Ok(playmat_platform::session::PushEvent::Event(ev)) = rx_a.try_recv() {
            if ev["method"] == "HOST_GAME" {
                host1 = Some(ev);
            }
        }
        let host1 = host1.expect("HOST_GAME for Game 1");
        assert_eq!(host1["data"]["botPacing"], "natural");
        assert_eq!(host1["data"]["smartConcede"], true);
        assert_eq!(host1["data"]["botEmotes"], true);
        assert!(host1["data"]["seats"][1]["userData"]["avatar"].is_string());

        // Game 1 ends (Alice wins 1-0, not match over) with revealedHumanCards
        let end1 = Report {
            winner: Some("pid-alice".into()),
            turns: 5,
            reason: "over".into(),
            time_left: Value::Null,
            summary: json!({"revealedHumanCards": ["Monastery Swiftspear", "Lightning Bolt", "Shock"]}),
        };
        report(
            None,
            Some(lobby.clone()),
            Some(platform.clone()),
            gid1,
            "tok".into(),
            end1,
            Some("Alice".into()),
            None,
            Vec::new(),
            None,
        )
        .await;
        while rx_a.try_recv().is_ok() {}

        // Human submits sideboard to start Game 2
        lobby
            .call(
                &alice,
                &Request {
                    id: Some(json!(2)),
                    method: "deckSubmit".into(),
                    params: vec![json!("s1"), json!(tid), deck],
                },
            )
            .await;
        let mut gid2 = None;
        while let Ok(playmat_platform::session::PushEvent::Event(ev)) = rx_a.try_recv() {
            if ev["method"] == "HOST_GAME" {
                gid2 = ev["objectId"].as_str().map(str::to_string);
            }
        }
        let gid2 = gid2.expect("HOST_GAME for Game 2");

        // Game 2 ends (Alice wins 2-0 -> match over!)
        let end2 = Report {
            winner: Some("pid-alice".into()),
            turns: 6,
            reason: "over".into(),
            time_left: Value::Null,
            summary: json!({}),
        };
        report(
            None,
            Some(lobby.clone()),
            Some(platform.clone()),
            gid2,
            "tok".into(),
            end2,
            Some("Alice".into()),
            None,
            Vec::new(),
            None,
        )
        .await;

        // Verify CareerGameResult in progress_games via ranked_games has opponent persona, origin badge, and Bo3 bonus
        let details = playmat_platform::payouts::lookup_ranked_game_result(cm.pool(), &tid, "Alice")
            .await
            .expect("ranked CareerGameResult stored via ranked_games");
        assert_eq!(details["career"], true);
        assert_eq!(details["kind"], "ladder");
        assert_eq!(details["opponent"], opp_name);
        assert_eq!(details["opponentKind"], "pilot");
        assert_eq!(details["coins"], 30); // 15 win + 15 Bo3 bonus
        assert_eq!(details["xp"], 110); // 70 win + 40 Bo3 bonus
        assert!(details["ranked"]["delta"].is_i64());
    }

    #[test]
    fn simulate_ai_game_runs_2p_4p_commander_and_cancellation() {
        use playmat_platform::solo::SimSeat;

        let card_db = db();
        let make_deck = |land: &str, c1: &str, c2: &str, copies_land: usize, copies_each: usize| -> Vec<String> {
            let mut d = Vec::new();
            for _ in 0..copies_land {
                d.push(land.to_string());
            }
            for _ in 0..copies_each {
                d.push(c1.to_string());
                d.push(c2.to_string());
            }
            d
        };

        // 2-player duel finishes within turn cap
        let duel = simulate_ai_game(
            &card_db,
            SimGameRequest {
                game_type: "Two Player Duel".into(),
                seats: vec![
                    SimSeat {
                        name: "Red".into(),
                        deck: make_deck("Mountain", "Raging Goblin", "Lightning Bolt", 24, 18),
                        commanders: Vec::new(),
                        sideboard: Vec::new(),
                        skill: 1,
                        ai_type: "COMPUTER_MAD".into(),
                    },
                    SimSeat {
                        name: "Green".into(),
                        deck: make_deck("Forest", "Grizzly Bears", "Giant Growth", 24, 18),
                        commanders: Vec::new(),
                        sideboard: Vec::new(),
                        skill: 1,
                        ai_type: "COMPUTER_MAD".into(),
                    },
                ],
                seed: 42,
                max_turns: 6,
            },
            Arc::new(AtomicBool::new(false)),
        );
        assert!(duel.error.is_none(), "unexpected error: {:?}", duel.error);
        assert_eq!(duel.life_by_seat.len(), 2);
        assert!(duel.turns >= 1);

        // 4-player Commander Free For All pod initializes 40 life and runs
        let pod = simulate_ai_game(
            &card_db,
            SimGameRequest {
                game_type: "Commander Free For All".into(),
                seats: vec![
                    SimSeat {
                        name: "A".into(),
                        deck: make_deck("Mountain", "Raging Goblin", "Shock", 39, 30),
                        commanders: vec!["Krenko, Mob Boss".into()],
                        sideboard: Vec::new(),
                        skill: 1,
                        ai_type: "COMPUTER_MAD".into(),
                    },
                    SimSeat {
                        name: "B".into(),
                        deck: make_deck("Island", "Wind Drake", "Opt", 39, 30),
                        commanders: vec!["Talrand, Sky Summoner".into()],
                        sideboard: Vec::new(),
                        skill: 1,
                        ai_type: "COMPUTER_MAD".into(),
                    },
                    SimSeat {
                        name: "C".into(),
                        deck: make_deck("Swamp", "Walking Corpse", "Doom Blade", 39, 30),
                        commanders: vec!["Meren of Clan Nel Toth".into()],
                        sideboard: Vec::new(),
                        skill: 1,
                        ai_type: "COMPUTER_MAD".into(),
                    },
                    SimSeat {
                        name: "D".into(),
                        deck: make_deck("Forest", "Grizzly Bears", "Giant Growth", 39, 30),
                        commanders: vec!["Ghalta, Primal Hunger".into()],
                        sideboard: Vec::new(),
                        skill: 1,
                        ai_type: "COMPUTER_MAD".into(),
                    },
                ],
                seed: 99,
                max_turns: 4,
            },
            Arc::new(AtomicBool::new(false)),
        );
        assert!(pod.error.is_none(), "unexpected pod error: {:?}", pod.error);
        assert_eq!(pod.life_by_seat.len(), 4);
        assert!(pod.turns >= 1);

        // Pre-cancelled simulation returns cancelled immediately
        let cancelled = simulate_ai_game(
            &card_db,
            SimGameRequest {
                game_type: "Two Player Duel".into(),
                seats: vec![
                    SimSeat {
                        name: "A".into(),
                        deck: make_deck("Mountain", "Raging Goblin", "Shock", 24, 18),
                        commanders: Vec::new(),
                        sideboard: Vec::new(),
                        skill: 1,
                        ai_type: "COMPUTER_MAD".into(),
                    },
                    SimSeat {
                        name: "B".into(),
                        deck: make_deck("Forest", "Grizzly Bears", "Giant Growth", 24, 18),
                        commanders: Vec::new(),
                        sideboard: Vec::new(),
                        skill: 1,
                        ai_type: "COMPUTER_MAD".into(),
                    },
                ],
                seed: 7,
                max_turns: 10,
            },
            Arc::new(AtomicBool::new(true)),
        );
        assert_eq!(cancelled.error.as_deref(), Some("cancelled"));
    }

    #[test]
    fn hosted_puzzle_export_snapshots_live_view_and_tracks_left_items() {
        let (calls, calls_in) = std::sync::mpsc::channel();
        drop(calls_in);
        let hosted = Hosted {
            calls: Mutex::new(calls),
            seats: vec![
                SeatInfo { player_id: "p1".into(), name: "Alice".into(), human: true },
                SeatInfo { player_id: "p2".into(), name: "Computer".into(), human: false },
            ],
            subscribers: Mutex::new(Vec::new()),
            watchers: Mutex::new(Vec::new()),
            watched: Mutex::new(None),
            latest_views: Mutex::new(HashMap::from([(
                0usize,
                json!({
                    "myPlayerId": "p1",
                    "myHand": {
                        "h1": {"name": "Lightning Bolt"}
                    },
                    "players": [
                        {
                            "playerId": "p1",
                            "life": 14,
                            "graveyard": {"g1": {"name": "Shock"}},
                            "battlefield": {
                                "b1": {"name": "Mountain", "tapped": false, "isToken": false, "subTypes": ["Mountain"], "counters": []},
                                "b2": {"name": "Goblin", "tapped": false, "isToken": true, "subTypes": ["Goblin"], "counters": []},
                                "b3": {"name": "Grizzly Bears", "tapped": true, "isToken": false, "subTypes": ["Bear"], "counters": [{"name": "+1/+1", "count": 1}]}
                            }
                        },
                        {
                            "playerId": "p2",
                            "life": 3,
                            "graveyard": {},
                            "battlefield": {
                                "b4": {"name": "Pacifism", "tapped": false, "isToken": false, "subTypes": ["Aura"], "counters": []}
                            }
                        }
                    ]
                }),
            )])),
            watch: 0,
            human: "p1".into(),
            chat_id: "chat-1".into(),
            token: "tok".into(),
            competitive: false,
            spectators_allowed: true,
            password_protected: false,
            local_ai_owner: None,
            assist_in_flight: Arc::new(AtomicBool::new(false)),
            ai_eval_inbox: Mutex::new(None),
        };
        let exported = hosted.export_puzzle_for_seat(0, Some("Bolt Win"), None, Some("win")).unwrap();
        assert_eq!(exported["puzzle"]["name"], json!("Bolt Win"));
        assert_eq!(exported["puzzle"]["you"]["life"], json!(14));
        assert_eq!(exported["puzzle"]["you"]["hand"], json!(["Lightning Bolt"]));
        assert_eq!(exported["puzzle"]["you"]["graveyard"], json!(["Shock"]));
        assert_eq!(exported["puzzle"]["opponent"]["life"], json!(3));
        let bf = exported["puzzle"]["you"]["battlefield"].as_array().unwrap();
        assert!(bf.contains(&json!("Mountain")));
        assert!(bf.contains(&json!("Grizzly Bears|tapped")));
        let left = exported["left"].as_array().unwrap();
        assert!(left.iter().any(|x| x.as_str().is_some_and(|s| s.contains("Goblin token"))));
        assert!(left.iter().any(|x| x.as_str().is_some_and(|s| s.contains("counters on Grizzly Bears"))));
        assert!(left.iter().any(|x| x.as_str().is_some_and(|s| s.contains("Pacifism, an aura"))));
    }

    #[test]
    fn hosted_puzzle_export_uses_live_host_call_and_stamps_position_id() {
        let (calls, calls_in) = std::sync::mpsc::channel();
        let responder = std::thread::spawn(move || {
            let (seat, call) = calls_in.recv().expect("export call");
            assert_eq!(seat, 0);
            let Call::ExportPuzzle { name, text, objective, reply } = call else {
                panic!("expected Call::ExportPuzzle, got {call:?}");
            };
            assert_eq!(name.as_deref(), Some("Live Host"));
            assert_eq!(text, None);
            assert_eq!(objective.as_deref(), Some("win"));
            reply
                .send(Ok(json!({
                    "puzzle": {
                        "id": "p-placeholder0",
                        "name": "Live Host",
                        "text": "Your opponent is at 6 life. Win this turn.",
                        "objective": "win",
                        "you": {
                            "life": 15,
                            "hand": ["Lightning Bolt"],
                            "battlefield": ["Mountain"],
                            "graveyard": [],
                            "library": ["Shock", "Mountain", "Forest"]
                        },
                        "opponent": {
                            "life": 6,
                            "hand": ["Opt", "Wind Drake"],
                            "battlefield": [],
                            "graveyard": [],
                            "library": ["Island", "Plains", "Swamp"]
                        }
                    },
                    "left": []
                })))
                .unwrap();
        });
        let hosted = Hosted {
            calls: Mutex::new(calls),
            seats: vec![
                SeatInfo { player_id: "p1".into(), name: "Alice".into(), human: true },
                SeatInfo { player_id: "p2".into(), name: "Computer".into(), human: false },
            ],
            subscribers: Mutex::new(Vec::new()),
            watchers: Mutex::new(Vec::new()),
            watched: Mutex::new(None),
            latest_views: Mutex::new(HashMap::new()),
            watch: 0,
            human: "p1".into(),
            chat_id: "chat-2".into(),
            token: "tok".into(),
            competitive: false,
            spectators_allowed: true,
            password_protected: false,
            local_ai_owner: None,
            assist_in_flight: Arc::new(AtomicBool::new(false)),
            ai_eval_inbox: Mutex::new(None),
        };
        let exported = hosted.export_puzzle_for_seat(0, Some("Live Host"), None, Some("win")).unwrap();
        responder.join().unwrap();
        assert_eq!(exported["puzzle"]["opponent"]["hand"], json!(["Opt", "Wind Drake"]));
        assert_eq!(exported["puzzle"]["opponent"]["library"], json!(["Island", "Plains", "Swamp"]));
        assert_eq!(exported["puzzle"]["you"]["library"], json!(["Shock", "Mountain", "Forest"]));
        let id = exported["puzzle"]["id"].as_str().unwrap();
        assert!(id.starts_with("p-"));
        assert_eq!(id.len(), 14);
        assert_ne!(id, "p-placeholder0");
    }

    #[test]
    fn puzzle_export_refuses_multiplayer_and_competitive_games() {
        let seat = |id: &str, name: &str, human: bool| SeatInfo { player_id: id.into(), name: name.into(), human };
        let make = |seats: Vec<SeatInfo>, competitive: bool| {
            let (calls, calls_in) = std::sync::mpsc::channel();
            drop(calls_in);
            let mut views = HashMap::new();
            views.insert(
                0usize,
                json!({
                    "myPlayerId": "p1",
                    "myHand": {"h1": {"name": "Bolt"}},
                    "players": [{"playerId": "p1", "life": 20}, {"playerId": "p2", "life": 20}]
                }),
            );
            views.insert(
                1usize,
                json!({
                    "myPlayerId": "p2",
                    "myHand": {"h2": {"name": "Secret Foil"}},
                    "players": [{"playerId": "p1", "life": 20}, {"playerId": "p2", "life": 20}]
                }),
            );
            Hosted {
                calls: Mutex::new(calls),
                seats,
                subscribers: Mutex::new(Vec::new()),
                watchers: Mutex::new(Vec::new()),
                watched: Mutex::new(None),
                latest_views: Mutex::new(views),
                watch: 0,
                human: "p1".into(),
                chat_id: "chat-sec".into(),
                token: "tok".into(),
                competitive,
                spectators_allowed: true,
                password_protected: false,
                local_ai_owner: None,
                assist_in_flight: Arc::new(AtomicBool::new(false)),
                ai_eval_inbox: Mutex::new(None),
            }
        };

        // Two human seats: refused (must not leak opponent hand via fallback view)
        let pvp = make(vec![seat("p1", "Alice", true), seat("p2", "Bob", true)], false);
        assert!(pvp.export_puzzle_for_seat(0, None, None, None).is_err());

        // Competitive solo game: refused
        let comp = make(vec![seat("p1", "Alice", true), seat("p2", "Bot", false)], true);
        assert!(comp.export_puzzle_for_seat(0, None, None, None).is_err());

        // Flag detection covers all competitive and noPractice flags
        assert!(!is_competitive_options(&json!({})));
        assert!(is_competitive_options(&json!({"rated": true})));
        assert!(is_competitive_options(&json!({"ladder": true})));
        assert!(is_competitive_options(&json!({"careerPayout": true})));
        assert!(is_competitive_options(&json!({"career": {"mode": "ladder"}})));
        assert!(is_competitive_options(&json!({"payout": {"coins": 10}})));
        assert!(is_competitive_options(&json!({"tournamentId": "t-1"})));
        assert!(is_competitive_options(&json!({"noPractice": "Practice tools are off."})));
        assert!(is_competitive_options(&json!({"noPractice": true})));
    }

    #[test]
    fn watcher_view_scrubs_alternate_name_watched_hands_and_exile_zones() {
        let view = json!({
            "myHand": {"h": {"name": "Bolt"}},
            "watchedHands": {"Alice": {"w1": {"name": "Hidden Hand Card"}}},
            "players": [{
                "playerId": "h",
                "controlled": true,
                "battlefield": {
                    "b1": {
                        "name": "Morph: Secret Bear",
                        "alternateName": "Secret Bear",
                        "faceDown": true,
                        "secondCardFace": {"name": "Secret Bear"}
                    }
                },
                "exile": {
                    "e1": {
                        "name": "Foretell: Doomskar",
                        "displayName": "Foretell: Doomskar",
                        "displayFullName": "Foretell: Doomskar",
                        "alternateName": "Doomskar",
                        "faceDown": true,
                        "secondCardFace": {"name": "Doomskar"}
                    }
                }
            }],
            "exiles": [{
                "e2": {
                    "name": "Foretell: Alrund's Epiphany",
                    "alternateName": "Alrund's Epiphany",
                    "faceDown": true,
                    "original": {"name": "Alrund's Epiphany"}
                }
            }]
        });
        let scrubbed = watcher_view("h", view);
        assert_eq!(scrubbed["watchedHands"], json!({}));
        let bf = &scrubbed["players"][0]["battlefield"]["b1"];
        assert!(bf.get("alternateName").is_none());
        assert!(bf.get("secondCardFace").is_none());
        assert_eq!(bf["name"], "Morph");
        let pe = &scrubbed["players"][0]["exile"]["e1"];
        assert!(pe.get("alternateName").is_none());
        assert!(pe.get("secondCardFace").is_none());
        assert_eq!(pe["name"], "Foretell");
        assert_eq!(pe["displayName"], "Foretell");
        let ex = &scrubbed["exiles"][0]["e2"];
        assert!(ex.get("alternateName").is_none());
        assert!(ex.get("original").is_none());
        assert_eq!(ex["name"], "Foretell");
    }

    #[test]
    fn participant_checks_include_seated_players_and_watchers_only() {
        let seat = |id: &str, name: &str, human: bool| SeatInfo { player_id: id.into(), name: name.into(), human };
        let g = hosted(vec![seat("p1", "Alice", true), seat("p2", "Bot", false)]);
        let (w_tx, _w_rx) = tokio::sync::mpsc::unbounded_channel();
        assert!(g.watch("g1", Subscriber { connection: 9, events: w_tx }, "SpecUser".into()));
        assert!(g.is_participant("alice"));
        assert!(g.is_participant("specuser"));
        assert!(!g.is_participant("bot"));
        assert!(!g.is_participant("eve"));
    }

    #[test]
    fn watcher_view_strips_library_cards_and_top_card() {
        let view = json!({
            "myHand": {},
            "players": [
                {
                    "playerId": "p1",
                    "controlled": true,
                    "libraryCards": [{"name": "Top Secret"}],
                    "topCard": {"name": "Top Secret"},
                    "battlefield": {}
                },
                {
                    "playerId": "p2",
                    "controlled": false,
                    "libraryCards": [{"name": "Other Secret"}],
                    "topCard": {"name": "Other Secret"}
                }
            ]
        });
        let scrubbed = watcher_view("p1", view);
        for p in scrubbed["players"].as_array().unwrap() {
            assert!(p.get("libraryCards").is_none());
            assert!(p.get("topCard").is_none());
        }
    }

    #[test]
    fn password_protected_and_assist_guard_work() {
        assert!(!is_password_protected(&json!({}), None));
        assert!(is_password_protected(&json!({"passworded": true}), None));
        assert!(is_password_protected(&json!({"passwordProtected": true}), None));
        assert!(is_password_protected(&json!({"password": "pw"}), None));

        let seat = |id: &str, name: &str, human: bool| SeatInfo { player_id: id.into(), name: name.into(), human };
        let g = hosted(vec![seat("p1", "Alice", true), seat("p2", "Bot", false)]);
        let guard1 = g.try_begin_assist().expect("first assist slot");
        assert!(g.try_begin_assist().is_none(), "second concurrent assist must be rejected");
        drop(guard1);
        assert!(g.try_begin_assist().is_some(), "slot releases on drop");
    }
}
