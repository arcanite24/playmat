//! Pure-local synchronous solo game host for offline browser play (`wasm32-unknown-unknown`) and embedded tests.
//!
//! Uses deterministic cached-answer stepping over `playmat-engine` and `playmat-ai` so a single-threaded Web Worker
//! can drive full MTG duels without threads, `Instant`, or `SharedArrayBuffer`, emitting the exact same JSON
//! callbacks (`GAME_INIT`, `GAME_UPDATE`, `GAME_SELECT`, `CHATMESSAGE`, `GAME_OVER`) that `MatchStage` consumes.

use crate::ids::Ids;
use crate::prompts;
use crate::skips::{Passing, Settings};
use playmat_ai::search::{Config, Table};
use playmat_engine::card::CardDb;
use playmat_engine::decide::{Answer, Decider, Query};
use playmat_engine::rng::JavaRandom;
use playmat_engine::rules;
use playmat_engine::state::{EventKind, Game, ObjId, Seat, Step, Target, Zone};
use playmat_engine::view::{game_view_with_passes, only_payment_objects, PassFlags};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSoloStart {
    pub game_id: String,
    pub seed: i64,
    #[serde(default = "default_starting_life")]
    pub starting_life: i32,
    #[serde(default)]
    pub free_mulligans: u32,
    pub human_id: String,
    pub human_name: String,
    pub human_deck: Vec<String>,
    #[serde(default)]
    pub human_printings: Vec<String>,
    pub ai_id: String,
    pub ai_name: String,
    pub ai_deck: Vec<String>,
    #[serde(default)]
    pub ai_printings: Vec<String>,
    /// Model key registered via `playmat_ai::net::register_bytes`, or `"builtin"`.
    #[serde(default = "default_model_key")]
    pub model_key: String,
    /// MCTS iterations per AI decision (`64`..`512`, or `0` for direct policy).
    #[serde(default = "default_iters")]
    pub iters: u32,
    #[serde(default)]
    pub user_data: Option<Value>,
}

fn default_starting_life() -> i32 {
    20
}
fn default_model_key() -> String {
    "builtin".to_string()
}
fn default_iters() -> u32 {
    128
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum LocalCall {
    Join,
    Uuid { value: Option<String> },
    Bool { value: bool },
    Int { value: i32 },
    Str { value: String },
    ManaType { value: String },
    Action { action: String, data: Option<Value> },
    Resync,
    Quit,
}

#[derive(Clone, Debug)]
enum OpenKind {
    StartingPlayer,
    Mulligan,
    MulliganBottom(Vec<ObjId>),
    Engine(Query),
}

pub struct LocalSoloSession {
    start: LocalSoloStart,
    chat_id: String,
    names: Vec<String>,
    human_seat: Seat,
    ai_seat: Seat,
    ai_config: Config,
    human_answers: Vec<Answer>,
    ai_answers: Vec<Answer>,
    ai_mulligan_wants: Vec<bool>,
    ai_mulligan_bottoms: Vec<ObjId>,
    joined: bool,
    conceded: Option<Seat>,
    over: bool,
    settings: Settings,
    passing: Passing,
    open_ids: Ids,
    open_kind: Option<OpenKind>,
    open_prompt: Option<Value>,
    last_view: Option<Value>,
    log_seen: usize,
    event_seq: u64,
    events_seen: usize,
    log_ids: Ids,
    pending_events: Vec<Value>,
    user_data: Value,
}

impl LocalSoloSession {
    pub fn new(start: LocalSoloStart, db: &CardDb) -> Result<Self, String> {
        for name in start.human_deck.iter().chain(start.ai_deck.iter()) {
            if db.get(name).is_none() {
                return Err(format!("card not in the engine: {name}"));
            }
        }
        let chat_id = Ids::chat_of(&start.game_id);
        let players = vec![start.human_id.clone(), start.ai_id.clone()];
        let names = vec![start.human_name.clone(), start.ai_name.clone()];
        let settings = Settings::parse(start.user_data.as_ref());
        let user_data = start.user_data.clone().filter(Value::is_object).unwrap_or_else(|| json!({"avatarId": 0}));

        // Build neural MCTS config referencing the registered .pmweb (or builtin) model.
        let mut ai_config = playmat_ai::entrants::seat(Some(10), None).unwrap_or_default();
        ai_config.net = Some(start.model_key.clone());
        ai_config.iters = start.iters.max(1);
        ai_config.par = 8;
        ai_config.threads = 1;
        ai_config.time_ms = 0;

        Ok(Self {
            open_ids: Ids::new(&start.game_id, players.clone()),
            log_ids: Ids::new(&start.game_id, players),
            chat_id,
            names,
            human_seat: 0,
            ai_seat: 1,
            ai_config,
            human_answers: Vec::new(),
            ai_answers: Vec::new(),
            ai_mulligan_wants: Vec::new(),
            ai_mulligan_bottoms: Vec::new(),
            joined: false,
            conceded: None,
            over: false,
            settings,
            passing: Passing::default(),
            open_kind: None,
            open_prompt: None,
            last_view: None,
            log_seen: 0,
            event_seq: 0,
            events_seen: 0,
            pending_events: Vec::new(),
            user_data,
            start,
        })
    }

    pub fn game_id(&self) -> &str {
        &self.start.game_id
    }

    pub fn chat_id(&self) -> &str {
        &self.chat_id
    }

    pub fn is_over(&self) -> bool {
        self.over
    }

    pub fn drain_events(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.pending_events)
    }

    fn emit(&mut self, method: &str, object_id: &str, data: Value) {
        self.pending_events.push(json!({
            "objectId": object_id,
            "data": data,
            "method": method,
        }));
    }

    fn build_initial_game(&self, db: &CardDb) -> Game {
        let mut game = Game::new(2, JavaRandom::new(self.start.seed).state());
        game.starting_life = self.start.starting_life;
        for seat in 0..2 {
            game.player_mut(seat).life = self.start.starting_life;
        }
        let decks =
            [(&self.start.human_deck, &self.start.human_printings), (&self.start.ai_deck, &self.start.ai_printings)];
        for (seat, (deck, printings)) in decks.iter().enumerate() {
            let mut library = Vec::with_capacity(deck.len());
            for (i, name) in deck.iter().enumerate() {
                let Some(def) = db.get(name) else {
                    continue;
                };
                let id = game.create_obj(def, seat, Zone::Library);
                if let Some(p) = printings.get(i).filter(|p| !p.is_empty()) {
                    game.set_printing(id, p);
                }
                library.push(id);
            }
            game.rng.shuffle(&mut library);
            game.player_mut(seat).library = library;
        }
        game.log = Some(Vec::new());
        game.events = Some(Vec::new());
        game.player_mut(self.human_seat).every_priority = true;
        game.player_mut(self.human_seat).no_pool_check = !self.settings.confirm_empty_mana_pool;
        game.player_mut(self.human_seat).auto_target_off = self.settings.auto_target_level == 0;
        game.player_mut(self.human_seat).auto_target_all = self.settings.auto_target_level >= 2;
        game
    }

    fn render_view(&mut self, game: &Game, include_events: bool) -> Value {
        let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
        let mut passes = vec![PassFlags::default(); game.seats()];
        if let Some(slot) = passes.get_mut(self.human_seat) {
            *slot = self.passing.pass_flags(game, self.human_seat);
        }
        self.open_ids.clear();
        let mut v = game_view_with_passes(game, self.human_seat, &names, &passes);
        only_payment_objects(game, &mut v);
        let mut v = self.open_ids.map(game, v);
        v["engine"] = json!("rust-browser-offline");
        if let Some(Value::Object(stack)) = v.get_mut("stack") {
            for (id, card) in stack.iter_mut() {
                if card.get("cardId").and_then(Value::as_str) == Some("?") {
                    card["cardId"] = json!(id);
                }
            }
        }
        if let Some(Value::Array(players)) = v.get_mut("players") {
            for (s, p) in players.iter_mut().enumerate() {
                p["isHuman"] = json!(s == self.human_seat);
                if s == self.human_seat {
                    p["userData"] = self.user_data.clone();
                } else {
                    p["userData"] = json!({"avatarId": 0});
                }
                p["priorityTimeLeftSecs"] = json!(0);
                p["priorityTimeSavedTimeMs"] = json!(0);
                p["bufferTimeLeft"] = json!(0);
                p["timerActive"] = json!(false);
            }
        }
        v["priorityTime"] = json!(0);
        v["bufferTime"] = json!(0);
        v["rollbackTurnsAllowed"] = json!(false);
        if include_events {
            if let Some(ev) = self.take_events(game) {
                v["events"] = ev;
            }
        }
        v
    }

    fn take_events(&mut self, game: &Game) -> Option<Value> {
        let all = game.events.as_deref().unwrap_or(&[]);
        if self.events_seen >= all.len() {
            return None;
        }
        let slice = &all[self.events_seen..];
        self.events_seen = all.len();
        let zone_name = |z: Option<Zone>| {
            z.map(|z| match z {
                Zone::Battlefield => "BATTLEFIELD",
                Zone::Graveyard => "GRAVEYARD",
                Zone::Stack => "STACK",
                Zone::Exile => "EXILED",
                Zone::Hand => "HAND",
                Zone::Library => "LIBRARY",
                Zone::Command => "COMMAND",
                Zone::Outside => "OUTSIDE",
            })
        };
        let public = |z: Option<Zone>| !matches!(z, Some(Zone::Hand | Zone::Library | Zone::Outside) | None);
        let mut out = Vec::new();
        for e in slice {
            if !e.kind.shown() {
                continue;
            }
            let kind = match e.kind {
                EventKind::Damage => "DAMAGE",
                EventKind::LifeGain => "LIFE_GAIN",
                EventKind::LifeLoss => "LIFE_LOSS",
                EventKind::Draw => "DRAW",
                EventKind::Zone => "ZONE",
                _ => continue,
            };
            self.event_seq += 1;
            let seen = match e.kind {
                EventKind::Draw => e.player == Some(self.human_seat),
                EventKind::Zone => public(e.from) || public(e.to) || e.player == Some(self.human_seat),
                _ => true,
            };
            let mut v = json!({"seq": self.event_seq, "kind": kind, "amount": e.amount, "combat": e.combat});
            if let Some(id) = e.player.and_then(|s| self.open_ids.players.get(s)) {
                v["playerId"] = json!(id);
            }
            if let (Some(from), Some(to)) = (zone_name(e.from), zone_name(e.to)) {
                v["fromZone"] = json!(from);
                v["toZone"] = json!(to);
            }
            if seen {
                match e.target {
                    Some(Target::Player(s)) => {
                        v["targetId"] = json!(self.open_ids.players.get(s));
                        v["targetName"] = json!(self.names.get(s));
                    }
                    Some(Target::Obj(o)) => {
                        v["targetId"] = json!(self.open_ids.object(o));
                        v["targetName"] = json!(game.obj(o).name());
                    }
                    _ => {}
                }
                if let Some(s) = e.source {
                    v["sourceId"] = json!(self.open_ids.object(s));
                    v["sourceName"] = json!(game.obj(s).name());
                }
            }
            out.push(v);
        }
        if out.is_empty() {
            None
        } else {
            Some(Value::Array(out))
        }
    }

    fn flush_logs(&mut self, game: &Game) {
        let lines: Vec<String> = match &game.log {
            Some(l) if self.log_seen < l.len() => l[self.log_seen..].to_vec(),
            _ => return,
        };
        self.log_seen += lines.len();
        let turn = format!("T{}.{}", game.turn, game.step.map(|s| s.name().to_string()).unwrap_or_default());
        for raw in lines {
            let mut line = raw;
            for (seat, name) in self.names.iter().enumerate() {
                let letter = (b'A' + seat as u8) as char;
                line = line.replace(
                    &format!("<font color='#20B2AA'>{letter}</font>"),
                    &format!("<font color='#20B2AA'>{name}</font>"),
                );
            }
            let message = self.log_ids.text(game, &line);
            let data = json!({
                "username": "",
                "message": message,
                "time": 0,
                "turnInfo": turn,
                "color": "BLACK",
                "messageType": "GAME",
            });
            let chat_id = self.chat_id.clone();
            self.emit("CHATMESSAGE", &chat_id, data);
        }
    }

    pub fn call(&mut self, call: LocalCall, db: &CardDb) {
        if self.over {
            return;
        }
        match call {
            LocalCall::Join => {
                if !self.joined {
                    self.joined = true;
                    let init_game = self.build_initial_game(db);
                    let view = self.render_view(&init_game, false);
                    self.last_view = Some(view.clone());
                    let gid = self.start.game_id.clone();
                    self.emit("GAME_INIT", &gid, view);
                    self.step(db);
                } else if let Some(view) = self.last_view.clone() {
                    let gid = self.start.game_id.clone();
                    self.emit("GAME_INIT", &gid, view);
                    if let Some(p) = self.open_prompt.clone() {
                        self.pending_events.push(p);
                    }
                }
            }
            LocalCall::Resync => {
                if let Some(p) = self.open_prompt.clone() {
                    self.pending_events.push(p);
                } else if let Some(v) = self.last_view.clone() {
                    let gid = self.start.game_id.clone();
                    self.emit("GAME_UPDATE", &gid, v);
                }
            }
            LocalCall::Quit => {
                self.conceded = Some(self.human_seat);
                self.step(db);
            }
            LocalCall::Action { action, .. } => match action.as_str() {
                "CONCEDE" | "QUIT" => {
                    self.conceded = Some(self.human_seat);
                    self.step(db);
                }
                "PASS_PRIORITY_CANCEL_ALL_ACTIONS" => {
                    self.passing = Passing::default();
                }
                "PASS_PRIORITY_UNTIL_NEXT_TURN"
                | "PASS_PRIORITY_UNTIL_TURN_END_STEP"
                | "PASS_PRIORITY_UNTIL_MY_NEXT_TURN"
                | "PASS_PRIORITY_UNTIL_END_OF_TURN"
                | "PASS_PRIORITY_UNTIL_STACK_RESOLVED"
                | "PASS_PRIORITY_UNTIL_NEXT_MAIN_PHASE"
                | "PASS_PRIORITY_UNTIL_NEXT_TURN_SKIP_STACK"
                | "PASS_PRIORITY_UNTIL_END_STEP_BEFORE_MY_NEXT_TURN" => {
                    let game = self.replay_to_current(db);
                    if self.passing.press(action.as_str(), &game, self.human_seat)
                        && matches!(self.open_kind, Some(OpenKind::Engine(Query::Priority { .. })))
                    {
                        self.human_answers.push(Answer::Bool(false));
                        self.open_kind = None;
                        self.open_prompt = None;
                        self.step(db);
                    }
                }
                _ => {}
            },
            other => {
                let game = self.replay_to_current(db);
                if let Some(ans) = self.decode_call(&game, &other) {
                    if matches!(self.open_kind, Some(OpenKind::Engine(Query::Priority { .. })))
                        && matches!(ans, Answer::Bool(false))
                    {
                        self.passing.arm_same_effect_run(&game, &self.settings);
                    }
                    self.human_answers.push(ans);
                    self.open_kind = None;
                    self.open_prompt = None;
                    self.step(db);
                } else if let Some(p) = self.open_prompt.clone() {
                    self.pending_events.push(p);
                }
            }
        }
    }

    fn decode_call(&self, game: &Game, call: &LocalCall) -> Option<Answer> {
        let kind = self.open_kind.as_ref()?;
        let a = match call {
            LocalCall::Uuid { value: Some(u) } => self.open_ids.answer(game, u).unwrap_or(Answer::Unknown),
            LocalCall::Uuid { value: None } => Answer::Bool(false),
            LocalCall::Bool { value } => Answer::Bool(*value),
            LocalCall::Int { value } => Answer::Int(*value),
            LocalCall::Str { value } => Answer::Text(value.clone()),
            LocalCall::ManaType { value } => Answer::ManaType(value.clone()),
            _ => return None,
        };
        match kind {
            OpenKind::StartingPlayer => matches!(a, Answer::Player(0) | Answer::Player(1)).then_some(a),
            OpenKind::Mulligan => matches!(a, Answer::Bool(_)).then_some(a),
            OpenKind::MulliganBottom(hand) => match a {
                Answer::Obj(o) if hand.contains(&o) => Some(Answer::Obj(o)),
                _ => None,
            },
            OpenKind::Engine(q) => q.accepts(&a).then_some(a),
        }
    }

    /// Replays only already-decided answers (zero AI search) to reconstruct the current `Game` state.
    fn replay_to_current(&self, db: &CardDb) -> Game {
        let mut game = self.build_initial_game(db);
        let mut h_idx = 0usize;
        let mut a_idx = 0usize;
        let mut m_idx = 0usize;
        let mut mb_idx = 0usize;
        let choosing = game.rng.next_int_bound(2) as Seat;
        let first = if choosing == self.human_seat {
            match self.human_answers.get(h_idx) {
                Some(Answer::Player(p)) => {
                    h_idx += 1;
                    *p
                }
                _ => return game,
            }
        } else {
            choosing
        };
        for seat in [first, 1 - first] {
            rules::draw(&mut game, seat, 7);
        }
        if !self.replay_mulligans(&mut game, first, &mut h_idx, &mut m_idx, &mut mb_idx) {
            return game;
        }
        for seat in 0..2 {
            game.player_mut(seat).drawn = 0;
        }
        game.turn = 1;
        game.active = Some(first);
        game.priority = Some(first);
        game.step = Some(Step::Upkeep);

        struct ReplayOnly<'a> {
            human_seat: Seat,
            human_answers: &'a [Answer],
            ai_answers: &'a [Answer],
            h_idx: &'a mut usize,
            a_idx: &'a mut usize,
        }
        impl Decider for ReplayOnly<'_> {
            fn answer(&mut self, game: &Game, seat: Seat, _q: &Query) -> Answer {
                let me = game.turn_controller(seat);
                if me == self.human_seat {
                    if *self.h_idx < self.human_answers.len() {
                        let a = self.human_answers[*self.h_idx].clone();
                        *self.h_idx += 1;
                        return a;
                    }
                    Answer::Stop
                } else if *self.a_idx < self.ai_answers.len() {
                    let a = self.ai_answers[*self.a_idx].clone();
                    *self.a_idx += 1;
                    a
                } else {
                    Answer::Stop
                }
            }
        }
        let mut dec = ReplayOnly {
            human_seat: self.human_seat,
            human_answers: &self.human_answers,
            ai_answers: &self.ai_answers,
            h_idx: &mut h_idx,
            a_idx: &mut a_idx,
        };
        if rules::opening_hand_actions(&mut game, &mut dec, first) {
            game.priority = Some(first);
            rules::play_from_priority(&mut game, &mut dec, 0);
        }
        game
    }

    fn replay_mulligans(
        &self,
        game: &mut Game,
        first: Seat,
        h_idx: &mut usize,
        m_idx: &mut usize,
        mb_idx: &mut usize,
    ) -> bool {
        let mut kept = [false, false];
        let mut taken = [0usize, 0usize];
        let free = self.start.free_mulligans as usize;
        let size_after = |t: usize| 7usize.saturating_sub(t.saturating_sub(free));
        while !(kept[0] && kept[1]) {
            let mut going = Vec::new();
            for seat in [first, 1 - first] {
                if kept[seat] {
                    continue;
                }
                let wants = if size_after(taken[seat]) == 0 {
                    false
                } else if seat == self.human_seat {
                    match self.human_answers.get(*h_idx) {
                        Some(Answer::Bool(b)) => {
                            *h_idx += 1;
                            *b
                        }
                        _ => return false,
                    }
                } else {
                    match self.ai_mulligan_wants.get(*m_idx) {
                        Some(&b) => {
                            *m_idx += 1;
                            b
                        }
                        None => return false,
                    }
                };
                if wants {
                    going.push(seat);
                } else {
                    kept[seat] = true;
                }
            }
            for seat in going {
                taken[seat] += 1;
                let size = size_after(taken[seat]);
                let hand = std::mem::take(&mut game.player_mut(seat).hand);
                for id in &hand {
                    game.obj_mut(*id).zone = Zone::Library;
                }
                let mut library = std::mem::take(&mut game.player_mut(seat).library);
                library.extend(hand);
                game.rng.shuffle(&mut library);
                game.player_mut(seat).library = library;
                rules::draw(game, seat, 7);
                while game.player(seat).hand.len() > size {
                    let card = if seat == self.human_seat {
                        match self.human_answers.get(*h_idx) {
                            Some(Answer::Obj(o)) => {
                                *h_idx += 1;
                                *o
                            }
                            _ => return false,
                        }
                    } else {
                        match self.ai_mulligan_bottoms.get(*mb_idx) {
                            Some(&o) => {
                                *mb_idx += 1;
                                o
                            }
                            None => return false,
                        }
                    };
                    let p = game.player_mut(seat);
                    p.hand.retain(|x| *x != card);
                    p.library.push(card);
                    game.obj_mut(card).zone = Zone::Library;
                }
            }
        }
        true
    }

    fn emit_prompt(&mut self, game: &Game, kind: OpenKind, raw_prompt: Value) {
        self.flush_logs(game);
        let view = self.render_view(game, true);
        self.last_view = Some(view.clone());
        let mapped = self.open_ids.map(game, raw_prompt);
        let method = mapped["method"].as_str().unwrap_or("GAME_SELECT").to_string();
        let mut data = mapped["data"].clone();
        data["gameView"] = view;
        let event = json!({
            "objectId": self.start.game_id,
            "data": data,
            "method": method,
        });
        self.open_kind = Some(kind);
        self.open_prompt = Some(event.clone());
        self.pending_events.push(event);
    }

    fn finish_game(&mut self, game: &Game) {
        self.over = true;
        self.flush_logs(game);
        let winner = if let Some(loser) = self.conceded {
            Some(1 - loser)
        } else if game.over {
            let alive: Vec<Seat> = (0..2).filter(|s| !game.player(*s).lost).collect();
            if alive.len() == 1 {
                Some(alive[0])
            } else {
                None
            }
        } else {
            None
        };
        let message = match winner {
            Some(w) => format!("Player {} is the winner", self.names[w]),
            None => "Game is a draw".to_string(),
        };
        let view = self.render_view(game, true);
        self.last_view = Some(view.clone());
        let gid = self.start.game_id.clone();
        self.emit("GAME_OVER", &gid, json!({"gameView": view, "message": message}));
    }

    fn step(&mut self, db: &CardDb) {
        let mut game = self.build_initial_game(db);
        if self.conceded.is_some() {
            let cur = self.replay_to_current(db);
            self.finish_game(&cur);
            return;
        }
        let mut h_idx = 0usize;
        let mut a_idx = 0usize;
        let mut m_idx = 0usize;
        let mut mb_idx = 0usize;

        // 1. Starting player
        let choosing = game.rng.next_int_bound(2) as Seat;
        let first = if choosing == self.human_seat {
            match self.human_answers.get(h_idx) {
                Some(Answer::Player(p)) => {
                    h_idx += 1;
                    *p
                }
                _ => {
                    self.emit_prompt(&game, OpenKind::StartingPlayer, prompts::starting_player(2));
                    return;
                }
            }
        } else {
            choosing
        };

        for seat in [first, 1 - first] {
            rules::draw(&mut game, seat, 7);
        }

        // 2. London mulligans
        let mut kept = [false, false];
        let mut taken = [0usize, 0usize];
        let free = self.start.free_mulligans as usize;
        let size_after = |t: usize| 7usize.saturating_sub(t.saturating_sub(free));
        while !(kept[0] && kept[1]) {
            let mut going = Vec::new();
            for seat in [first, 1 - first] {
                if kept[seat] {
                    continue;
                }
                let next_size = size_after(taken[seat] + 1);
                let wants = if size_after(taken[seat]) == 0 {
                    false
                } else if seat == self.human_seat {
                    match self.human_answers.get(h_idx) {
                        Some(Answer::Bool(b)) => {
                            h_idx += 1;
                            *b
                        }
                        _ => {
                            self.emit_prompt(&game, OpenKind::Mulligan, prompts::mulligan(next_size));
                            return;
                        }
                    }
                } else if let Some(&cached) = self.ai_mulligan_wants.get(m_idx) {
                    m_idx += 1;
                    cached
                } else {
                    let b = playmat_ai::mulligan::wants(
                        &game,
                        seat,
                        taken[seat].saturating_sub(free),
                        Some(&self.ai_config),
                    );
                    self.ai_mulligan_wants.push(b);
                    m_idx += 1;
                    b
                };
                if wants {
                    going.push(seat);
                } else {
                    kept[seat] = true;
                }
            }
            for seat in going {
                taken[seat] += 1;
                let size = size_after(taken[seat]);
                let hand = std::mem::take(&mut game.player_mut(seat).hand);
                for id in &hand {
                    game.obj_mut(*id).zone = Zone::Library;
                }
                let mut library = std::mem::take(&mut game.player_mut(seat).library);
                library.extend(hand);
                game.rng.shuffle(&mut library);
                game.player_mut(seat).library = library;
                rules::draw(&mut game, seat, 7);
                while game.player(seat).hand.len() > size {
                    let more = game.player(seat).hand.len() - size;
                    let card = if seat == self.human_seat {
                        match self.human_answers.get(h_idx) {
                            Some(Answer::Obj(o)) => {
                                h_idx += 1;
                                *o
                            }
                            _ => {
                                let h = game.player(seat).hand.clone();
                                self.emit_prompt(
                                    &game,
                                    OpenKind::MulliganBottom(h),
                                    prompts::mulligan_bottom(&game, seat, more),
                                );
                                return;
                            }
                        }
                    } else if let Some(&cached) = self.ai_mulligan_bottoms.get(mb_idx) {
                        mb_idx += 1;
                        cached
                    } else {
                        let o = playmat_ai::mulligan::bottom(&game, seat, Some(&self.ai_config));
                        self.ai_mulligan_bottoms.push(o);
                        mb_idx += 1;
                        o
                    };
                    let p = game.player_mut(seat);
                    p.hand.retain(|x| *x != card);
                    p.library.push(card);
                    game.obj_mut(card).zone = Zone::Library;
                }
            }
        }

        for seat in 0..2 {
            game.player_mut(seat).drawn = 0;
        }
        game.turn = 1;
        game.active = Some(first);
        game.priority = Some(first);
        game.step = Some(Step::Upkeep);

        // 3. Main game loop via step-decider
        let mut ai_seats = vec![None, None];
        ai_seats[self.ai_seat] = Some(self.ai_config.clone());
        let mut table = Table::new(ai_seats);
        let mut paused: Option<(Game, Query)> = None;

        struct StepDecider<'a> {
            human_seat: Seat,
            human_answers: &'a mut Vec<Answer>,
            ai_answers: &'a mut Vec<Answer>,
            h_idx: &'a mut usize,
            a_idx: &'a mut usize,
            table: &'a mut Table,
            passing: &'a mut Passing,
            settings: &'a Settings,
            paused: &'a mut Option<(Game, Query)>,
        }

        impl Decider for StepDecider<'_> {
            fn answer(&mut self, game: &Game, seat: Seat, q: &Query) -> Answer {
                let me = game.turn_controller(seat);
                if me != self.human_seat {
                    if *self.a_idx < self.ai_answers.len() {
                        let a = self.ai_answers[*self.a_idx].clone();
                        *self.a_idx += 1;
                        self.table.record(game, q, &a);
                        return a;
                    }
                    let a = self.table.answer(game, seat, q);
                    self.ai_answers.push(a.clone());
                    *self.a_idx += 1;
                    return a;
                }
                if *self.h_idx < self.human_answers.len() {
                    let a = self.human_answers[*self.h_idx].clone();
                    *self.h_idx += 1;
                    self.table.record(game, q, &a);
                    return a;
                }
                // Auto-pass when player toggled a pass-until mode
                if matches!(q, Query::Priority { .. }) && self.passing.passes(game, seat, self.settings) {
                    let a = Answer::Bool(false);
                    self.human_answers.push(a.clone());
                    *self.h_idx += 1;
                    self.table.record(game, q, &a);
                    return a;
                }
                *self.paused = Some((game.clone(), q.clone()));
                Answer::Stop
            }
        }

        {
            let mut dec = StepDecider {
                human_seat: self.human_seat,
                human_answers: &mut self.human_answers,
                ai_answers: &mut self.ai_answers,
                h_idx: &mut h_idx,
                a_idx: &mut a_idx,
                table: &mut table,
                passing: &mut self.passing,
                settings: &self.settings,
                paused: &mut paused,
            };
            if rules::opening_hand_actions(&mut game, &mut dec, first) {
                game.priority = Some(first);
                rules::play_from_priority(&mut game, &mut dec, 0);
            }
        }

        if let Some((paused_game, q)) = paused {
            let mut prompt = prompts::prompt(&paused_game, self.human_seat, &q);
            let mut cards: Vec<_> = db.iter().cloned().collect();
            cards.sort_by(|a, b| a.name.cmp(&b.name));
            prompts::offer_names(&mut prompt, &q, &cards);
            self.emit_prompt(&paused_game, OpenKind::Engine(q), prompt);
        } else {
            self.finish_game(&game);
        }
    }
}
