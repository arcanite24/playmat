//! One game on the host: a thread runs the engine; the AI's seat is answered by the Rust AI, the human's by the
//! client's calls. What the client gets comes out as `Event`s, Java's callbacks (`GAME_INIT`, `GAME_UPDATE`, the
//! prompts, the game log's `CHATMESSAGE`s, `GAME_OVER`) with ids the client can send back.

use crate::ids::Ids;
use crate::prompts;
use crate::skips::{Passing, Settings};
use crate::timer::{Clock, Timer};
use playmat_ai::search::{Config, Table};
use playmat_engine::card::{AbilityDef, CardDb, CardType};
use playmat_engine::decide::{Answer, Decider, Query};
use playmat_engine::rng::JavaRandom;
use playmat_engine::rules;
use playmat_engine::state::{EventKind, Game, ObjId, Seat, Step, Target, Zone};
use playmat_engine::view::{game_view_with_passes, only_payment_objects};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Configuration for an in-browser neural AI seat (Solo Play and Custom Tables only; blocked on Ranked/Career).
#[derive(Clone, Debug, PartialEq)]
pub struct LocalAiConfig {
    pub model_id: String,
    pub quant: String,
    pub iters: u32,
    pub buckets: usize,
    pub owner_user: String,
}

impl LocalAiConfig {
    pub fn of(v: &Value) -> Option<Self> {
        if !v.is_object() {
            return None;
        }
        let model_id = v["modelId"].as_str()?.trim();
        if model_id.is_empty() || model_id.len() > 64 {
            return None;
        }
        let quant = v["quant"].as_str().unwrap_or("q8_0").to_string();
        let iters = (v["iters"].as_u64().unwrap_or(128) as u32).clamp(1, 512);
        let buckets = match v["buckets"].as_u64() {
            Some(32768) => 32768,
            _ => 4096,
        };
        let owner_user = v["ownerUser"].as_str().unwrap_or("").to_string();
        Some(Self { model_id: model_id.to_string(), quant, iters, buckets, owner_user })
    }

    pub fn json(&self) -> Value {
        json!({
            "modelId": self.model_id,
            "quant": self.quant,
            "iters": self.iters,
            "buckets": self.buckets,
            "ownerUser": self.owner_user,
        })
    }
}

/// Thread-safe inbox allowing the gateway to deliver `aiEvalReply` directly to a waiting `BrowserRemoteNet`.
pub type AiEvalPending = Arc<Mutex<HashMap<u64, Sender<Result<Vec<playmat_ai::net::Output>, String>>>>>;

#[derive(Clone, Debug, Default)]
pub struct AiEvalInbox {
    pending: AiEvalPending,
}

impl AiEvalInbox {
    pub fn new() -> Self {
        Self { pending: Arc::new(Mutex::new(HashMap::new())) }
    }

    pub fn deliver(&self, request_id: u64, reply: Result<Vec<playmat_ai::net::Output>, String>) -> bool {
        let tx = self.pending.lock().unwrap().remove(&request_id);
        match tx {
            Some(tx) => tx.send(reply).is_ok(),
            None => false,
        }
    }

    pub fn deliver_json(&self, request_id: u64, outputs: &Value, error: Option<&str>) -> bool {
        if let Some(err) = error.filter(|e| !e.is_empty()) {
            return self.deliver(request_id, Err(err.to_string()));
        }
        match serde_json::from_value::<Vec<playmat_ai::net::Output>>(outputs.clone()) {
            Ok(parsed) => self.deliver(request_id, Ok(parsed)),
            Err(e) => self.deliver(request_id, Err(format!("bad aiEvalReply outputs: {e}"))),
        }
    }
}

struct RegisteredNetGuard(Option<String>);

impl Drop for RegisteredNetGuard {
    fn drop(&mut self) {
        if let Some(key) = self.0.take() {
            playmat_ai::net::unregister(&key);
        }
    }
}

#[derive(Debug)]
struct BrowserRemoteNet {
    name: String,
    game_id: String,
    model_id: String,
    quant: String,
    buckets: usize,
    owner_seat: Option<Seat>,
    events: Sender<Event>,
    pending: AiEvalPending,
    next_id: AtomicU64,
    fallback: Arc<playmat_ai::net::Net>,
    fallen_back: AtomicBool,
}

impl BrowserRemoteNet {
    const TIMEOUT: Duration = Duration::from_secs(10);

    fn trigger_fallback(&self, reason: &str) {
        if !self.fallen_back.swap(true, Ordering::SeqCst) {
            let _ = self.events.send(Event {
                method: "AI_EVAL_FALLBACK".into(),
                object_id: self.game_id.clone(),
                data: json!({
                    "modelId": self.model_id,
                    "reason": reason,
                }),
                to: self.owner_seat,
            });
        }
    }
}

impl playmat_ai::net::CustomNet for BrowserRemoteNet {
    fn name(&self) -> &str {
        &self.name
    }

    fn buckets(&self) -> usize {
        if self.fallen_back.load(Ordering::Relaxed) {
            self.fallback.buckets()
        } else {
            self.buckets
        }
    }

    fn forward_batch(&self, obs: &[playmat_ai::obs::Obs], need_h: bool) -> Vec<playmat_ai::net::Output> {
        if obs.is_empty() {
            return Vec::new();
        }
        if self.fallen_back.load(Ordering::Relaxed) {
            return self.fallback.forward_batch(obs);
        }
        let req_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = channel();
        self.pending.lock().unwrap().insert(req_id, tx);
        let send_res = self.events.send(Event {
            method: "AI_EVAL_REQ".into(),
            object_id: self.game_id.clone(),
            data: json!({
                "requestId": req_id,
                "modelId": self.model_id,
                "quant": self.quant,
                "needH": need_h,
                "obs": obs,
            }),
            to: self.owner_seat,
        });
        if send_res.is_err() {
            self.pending.lock().unwrap().remove(&req_id);
            self.trigger_fallback("disconnected");
            return self.fallback.forward_batch(obs);
        }
        match rx.recv_timeout(Self::TIMEOUT) {
            Ok(Ok(outputs))
                if outputs.len() == obs.len()
                    && outputs.iter().zip(obs).all(|(out, o)| out.logits.len() == o.n_acts()) =>
            {
                outputs
            }
            Ok(Ok(_)) => {
                self.trigger_fallback("invalid_output");
                self.fallback.forward_batch(obs)
            }
            Ok(Err(err)) => {
                self.trigger_fallback(&err);
                self.fallback.forward_batch(obs)
            }
            Err(_) => {
                self.pending.lock().unwrap().remove(&req_id);
                self.trigger_fallback("timeout");
                self.fallback.forward_batch(obs)
            }
        }
    }
}

/// Where a game's log lines go as they're written, with their turn
pub type LogSink = Arc<std::sync::Mutex<Vec<(u32, String)>>>;

/// A seat as Java's table gives it
#[derive(Clone, Debug, Default)]
pub struct SeatStart {
    pub player_id: String,
    pub name: String,
    pub human: bool,
    /// the main deck's card names, one per card
    pub deck: Vec<String>,
    /// each deck card's printing (`SET:number:imageNumber`), in the deck's order; empty: the engine's own
    pub printings: Vec<String>,
    /// the player's commanders (1, or 2 for Partner/Background/Oathbreaker + Signature Spell), placed in Zone::Command
    pub commanders: Vec<String>,
    /// each commander's printing, matching `commanders`
    pub commander_printings: Vec<String>,
    /// the player's sideboard cards, placed in Zone::Outside (for Companions and Learn/Wish)
    pub sideboard: Vec<String>,
    /// each sideboard card's printing, matching `sideboard`
    pub sideboard_printings: Vec<String>,
    /// the player's `UserData` as JSON (skip settings, pass after casting…)
    pub user_data: Option<Value>,
}

/// Human-like think-time pacing for live AI seats (`"off"` | `"fast"` | `"natural"`).
/// Defaults to `Off` so headless tests, replays, and calibration stay instantaneous.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BotPacing {
    #[default]
    Off,
    Fast,
    Natural,
}

impl BotPacing {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "fast" => Self::Fast,
            "natural" => Self::Natural,
            _ => Self::Off,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Fast => "fast",
            Self::Natural => "natural",
        }
    }
}

/// The table's options the game plays by (`MatchOptions`); Java keeps the games whose other options the host
/// doesn't play (`RustHost.host`)
#[derive(Clone, Debug, PartialEq)]
pub struct TableRules {
    /// each player's starting life (`Game.getStartingLife`)
    pub starting_life: i32,
    /// mulligans that don't cost a card (`Mulligan.getFreeMulligans`)
    pub free_mulligans: u32,
    /// the AI seat's skill, 1 to 10 (`TableController.skillOf`); none: the AI's full search
    pub ai_skill: Option<u32>,
    /// players may roll back to the start of a turn (`GameOptions.rollbackTurnsAllowed`)
    pub rollback: bool,
    /// the AI seat's search settings pinned by label (`entrants::pinned`, a ladder bot's generation, #435): played
    /// instead of what this build makes of `ai_skill`
    pub ai_pin: Option<String>,
    /// optional Forge-inspired AI playbook id (`profile:<arch>` or `<format>/<deck>`) for the AI seat
    pub ai_playbook: Option<String>,
    /// why the table gives no advice, when it doesn't (`noAdvice`: Java's `GameController.advise`, a ranked game)
    pub no_advice: Option<String>,
    /// why the table has no practice tools, when it hasn't (`noPractice`: Java's `GameController.practice`)
    pub no_practice: Option<String>,
    /// hints a Career game has left (`hintsLeft`, `CareerService.HINTS_PER_GAME`); none: no limit
    pub hints_left: Option<u32>,
    /// a Career table's setup (`setup`: `CareerSetup.hostSetup`), as Java's `CareerSetup.apply` plays it
    pub setup: Option<CareerSetup>,
    /// optional in-browser neural AI config (Solo Play & Custom Tables only; blocked on Ranked/Career)
    pub local_ai: Option<LocalAiConfig>,
    /// XMage game type name (e.g. "Two Player Duel", "Commander Two Player Duel", "Commander Free For All", "Brawl Two Player Duel", "Oathbreaker")
    pub game_type: Option<String>,
    /// multiplayer attack direction ("LEFT", "RIGHT", "MULTIPLE")
    pub attack_option: Option<String>,
    /// end the game once all human seats have lost (multiplayer vs AI)
    pub ends_when_humans_out: bool,
    /// optional team assignment per seat (empty = FFA / 2P; equal team ids = allies, e.g. Two-Headed Giant)
    pub ally_teams: Vec<u8>,
    /// custom starting hand size (default 7)
    pub start_hand_size: usize,
    /// mulligan rule ("London", "SmoothedLondon", "Vancouver", "Paris", "CanadianHighlander")
    pub mulligan_kind: String,
    /// per-player table emblem card names (`MatchOptions.perPlayerEmblemCards`)
    pub per_player_emblems: Vec<String>,
    /// global table emblem card names (`MatchOptions.globalEmblemCards`)
    pub global_emblems: Vec<String>,
    /// triggers about permanents that look the same are copies of one (`Game::alike_runs`): a new game's; records
    /// from before it don't say so, and are played again with a question for each
    pub alike_runs: bool,
    /// adaptive human-like think-time pacing for live AI seats (`"off"` | `"fast"` | `"natural"`)
    pub bot_pacing: BotPacing,
    /// allow conservative deterministic bot concession in 1v1 games when hopelessly dead on board
    pub smart_concede: bool,
    /// emit rare, non-spammy seeded table emotes from AI seats ("Hello", "Good game")
    pub bot_emotes: bool,
}

/// A token spawned by a Career raid boss phase twist (`twists.phases[].tokens[]`)
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TokenSetup {
    pub name: String,
    pub power: i32,
    pub toughness: i32,
    pub colors: String,
    pub count: usize,
    pub abilities: Vec<String>,
}

impl TokenSetup {
    fn of(v: &Value) -> Option<TokenSetup> {
        let name = v["name"].as_str()?.trim().to_string();
        if name.is_empty() {
            return None;
        }
        Some(TokenSetup {
            name,
            power: v["power"].as_i64().unwrap_or(1) as i32,
            toughness: v["toughness"].as_i64().unwrap_or(1) as i32,
            colors: v["colors"].as_str().unwrap_or("").to_string(),
            count: v["count"].as_u64().unwrap_or(1).max(1) as usize,
            abilities: v["abilities"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default(),
        })
    }

    fn json(&self) -> Value {
        json!({
            "name": self.name,
            "power": self.power,
            "toughness": self.toughness,
            "colors": self.colors,
            "count": self.count,
            "abilities": self.abilities,
        })
    }

    fn engine(&self) -> (playmat_engine::card::TokenDef, usize) {
        use playmat_engine::card::{AbilityDef, Color, TokenDef};
        let mut colors = Vec::new();
        for ch in self.colors.chars() {
            let c = match ch.to_ascii_uppercase() {
                'W' => Some(Color::W),
                'U' => Some(Color::U),
                'B' => Some(Color::B),
                'R' => Some(Color::R),
                'G' => Some(Color::G),
                _ => None,
            };
            if let Some(c) = c {
                if !colors.contains(&c) {
                    colors.push(c);
                }
            }
        }
        let mut abilities = Vec::new();
        for kw in &self.abilities {
            match kw.trim().to_ascii_lowercase().as_str() {
                "flying" => abilities.push(AbilityDef::FlyingAbility),
                "haste" => abilities.push(AbilityDef::HasteAbility),
                "deathtouch" => abilities.push(AbilityDef::DeathtouchAbility),
                "trample" => abilities.push(AbilityDef::TrampleAbility),
                "lifelink" => abilities.push(AbilityDef::LifelinkAbility),
                "vigilance" => abilities.push(AbilityDef::VigilanceAbility),
                "menace" => abilities.push(AbilityDef::MenaceAbility),
                "reach" => abilities.push(AbilityDef::ReachAbility),
                "first strike" | "firststrike" => abilities.push(AbilityDef::FirstStrikeAbility),
                "double strike" | "doublestrike" => abilities.push(AbilityDef::DoubleStrikeAbility),
                "unblockable" | "cant be blocked" => abilities.push(AbilityDef::CantBeBlockedSourceAbility),
                _ => {}
            }
        }
        let tok = TokenDef {
            name: self.name.clone(),
            types: vec![CardType::Creature],
            colors,
            subtypes: vec![self.name.clone()],
            power: self.power,
            toughness: self.toughness,
            abilities,
            ..Default::default()
        };
        (tok, self.count)
    }
}

/// A side's edge: its life set, then a life bonus, extra cards, permanents, tokens and an emblem (`CareerSetup.edge`),
/// and the timed twists it holds (`CareerTimedTwists`)
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Edge {
    pub life: Option<i32>,
    pub life_bonus: i32,
    pub cards: u32,
    /// each permanent's card name, and whether it enters tapped
    pub permanents: Vec<(String, bool)>,
    /// tokens created when this edge applies (e.g. Raid Boss phase reinforcements)
    pub tokens: Vec<TokenSetup>,
    /// the card whose abilities the side gets as an emblem (`EmblemOfCard`)
    pub emblem: Option<String>,
    /// the log line after the player's name (" starts with an edge: 25 life.")
    pub log: Option<String>,
    /// the edges that come in during the game, each once, on an "Emblem Twist" the side holds
    pub timed: Vec<Timed>,
}

/// A timed twist (`CareerSetup.TimedTwist`, as `hostSetup` sends it): what it waits for, its rule and what it does
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Timed {
    /// "turn", "life" or "cast"
    pub when: String,
    /// "turn": the game's turn number whose upkeep (or a later one) brings it
    pub turn: Option<u32>,
    /// "life": the life at or below which it triggers
    pub life: Option<i32>,
    /// "cast": the card's name
    pub card: Option<String>,
    /// whose life or spells it watches (`CareerTimedTwists.who`): "you", the human, or "opponent", the twist's holder
    /// (the human too, for the human's own twists)
    pub who: String,
    /// its rule text, as Java writes it (`getRule()`)
    pub rule: String,
    /// the line it writes in the game log
    pub message: Option<String>,
    /// life its holder gains (negative: loses)
    pub gain_life: i32,
    /// the edge its holder gets (its `log`: " gets an edge: …")
    pub then: Option<Box<Edge>>,
}

impl Timed {
    fn of(v: &Value) -> Option<Timed> {
        Some(Timed {
            when: v["when"].as_str()?.to_string(),
            turn: v["turn"].as_u64().map(|n| n as u32),
            life: v["life"].as_i64().map(|n| n as i32),
            card: v["card"].as_str().map(String::from),
            who: v["who"].as_str().unwrap_or("opponent").to_string(),
            rule: v["rule"].as_str().unwrap_or("").to_string(),
            message: v["message"].as_str().map(String::from),
            gain_life: v["gainLife"].as_i64().unwrap_or(0) as i32,
            then: Edge::of(&v["then"]).map(Box::new),
        })
    }

    fn json(&self) -> Value {
        let mut v = json!({"when": self.when, "who": self.who, "rule": self.rule, "gainLife": self.gain_life});
        if let Some(n) = self.turn {
            v["turn"] = json!(n);
        }
        if let Some(n) = self.life {
            v["life"] = json!(n);
        }
        if let Some(c) = &self.card {
            v["card"] = json!(c);
        }
        if let Some(m) = &self.message {
            v["message"] = json!(m);
        }
        if let Some(e) = &self.then {
            v["then"] = e.json();
        }
        v
    }

    /// The engine's twist: what it triggers on (`you`: the human's seat, `holder`: the twist's), its rule and what
    /// it does; none for one it can't watch
    fn engine(&self, db: &CardDb, you: Option<Seat>, holder: Seat) -> Option<playmat_engine::career::Timed> {
        use playmat_engine::card::Trigger;
        let seat = if self.who == "you" { you? } else { holder };
        let on = match self.when.as_str() {
            "turn" => Trigger::CareerTurn { turn: self.turn? },
            "life" => Trigger::CareerLife { seat, life: self.life? },
            "cast" => Trigger::CareerCast { seat, card: self.card.clone()? },
            _ => return None,
        };
        let twist = playmat_engine::career::Twist {
            message: self.message.clone(),
            then: self.then.as_ref().map(|e| e.engine(db)),
            gain_life: self.gain_life,
        };
        Some(playmat_engine::career::Timed { on, rule: self.rule.clone(), twist: Arc::new(twist) })
    }
}

/// A Career opponent's leanings, each -100 to 100 (`CareerSetup.Personality`, `ComputerPlayer6.applyPersonality`)
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Personality {
    pub aggression: i32,
    pub risk: i32,
    pub patience: i32,
}

/// One side of a fixed Career Puzzle/Trial setup
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PuzzleSideSetup {
    pub life: Option<i32>,
    pub hand: Vec<String>,
    pub library: Vec<String>,
    pub battlefield: Vec<(String, bool)>,
    pub graveyard: Vec<String>,
}

impl PuzzleSideSetup {
    fn of(v: &Value) -> Self {
        let strs = |x: &Value| -> Vec<String> {
            x.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default()
        };
        let battlefield = v["battlefield"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| {
                        if let Some(s) = p.as_str() {
                            let (name, tapped) = s.split_once('|').map_or((s, false), |(n, f)| (n, f == "tapped"));
                            Some((name.trim().to_string(), tapped))
                        } else {
                            Some((p["name"].as_str()?.to_string(), p["tapped"].as_bool().unwrap_or(false)))
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            life: v["life"].as_i64().map(|n| n as i32),
            hand: strs(&v["hand"]),
            library: strs(&v["library"]),
            battlefield,
            graveyard: strs(&v["graveyard"]),
        }
    }

    fn json(&self) -> Value {
        let mut v = json!({
            "hand": self.hand,
            "library": self.library,
            "battlefield": self.battlefield.iter().map(|(n, t)| json!({"name": n, "tapped": t})).collect::<Vec<_>>(),
            "graveyard": self.graveyard,
        });
        if let Some(l) = self.life {
            v["life"] = json!(l);
        }
        v
    }

    fn engine(&self, db: &CardDb) -> playmat_engine::career::PuzzleSide {
        playmat_engine::career::PuzzleSide {
            life: self.life,
            hand: self.hand.iter().filter_map(|n| db.get(n)).collect(),
            library: self.library.iter().filter_map(|n| db.get(n)).collect(),
            battlefield: self.battlefield.iter().filter_map(|(n, t)| Some((db.get(n)?, *t))).collect(),
            graveyard: self.graveyard.iter().filter_map(|n| db.get(n)).collect(),
        }
    }
}

/// Career Puzzle or Trial setup (`CareerSetup.Puzzle`)
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PuzzleSetup {
    pub name: Option<String>,
    pub text: Option<String>,
    pub opponent_first: bool,
    pub goal: String,
    pub protect: Option<String>,
    pub you: PuzzleSideSetup,
    pub opponent: PuzzleSideSetup,
}

impl PuzzleSetup {
    fn of(v: &Value) -> Option<Self> {
        if !v.is_object() {
            return None;
        }
        Some(Self {
            name: v["name"].as_str().map(String::from),
            text: v["text"].as_str().map(String::from),
            opponent_first: v["opponentFirst"].as_bool().unwrap_or(false),
            goal: v["goal"].as_str().unwrap_or("win").to_string(),
            protect: v["protect"].as_str().map(String::from),
            you: PuzzleSideSetup::of(&v["you"]),
            opponent: PuzzleSideSetup::of(&v["opponent"]),
        })
    }

    fn json(&self) -> Value {
        let mut v = json!({
            "opponentFirst": self.opponent_first,
            "goal": self.goal,
            "you": self.you.json(),
            "opponent": self.opponent.json(),
        });
        if let Some(n) = &self.name {
            v["name"] = json!(n);
        }
        if let Some(t) = &self.text {
            v["text"] = json!(t);
        }
        if let Some(p) = &self.protect {
            v["protect"] = json!(p);
        }
        v
    }

    fn engine(&self, db: &CardDb) -> playmat_engine::career::PuzzleSpec {
        let goal = if let Some(card) = self.protect.as_ref().filter(|s| !s.is_empty()) {
            playmat_engine::career::PuzzleGoal::Protect(card.clone())
        } else if self.goal.eq_ignore_ascii_case("survive") {
            playmat_engine::career::PuzzleGoal::Survive
        } else {
            playmat_engine::career::PuzzleGoal::WinThisTurn
        };
        playmat_engine::career::PuzzleSpec {
            name: self.name.clone(),
            text: self.text.clone(),
            opponent_first: self.opponent_first,
            goal,
            you: self.you.engine(db),
            opponent: self.opponent.engine(db),
        }
    }
}

/// Career Horde setup (`CareerSetup.HordeRules`)
#[derive(Clone, Debug, PartialEq, Default)]
pub struct HordeSetup {
    pub name: Option<String>,
    pub survive: i32,
    pub challenge_survive: Option<i32>,
    pub flip: i32,
    pub ramp_every: i32,
    pub life: Option<i32>,
    pub player_life: Option<i32>,
}

impl HordeSetup {
    fn of(v: &Value) -> Option<Self> {
        if !v.is_object() {
            return None;
        }
        Some(Self {
            name: v["name"].as_str().map(String::from),
            survive: v["survive"].as_i64().unwrap_or(8) as i32,
            challenge_survive: v["challengeSurvive"].as_i64().map(|n| n as i32),
            flip: v["flip"].as_i64().unwrap_or(1) as i32,
            ramp_every: v["rampEvery"].as_i64().unwrap_or(2) as i32,
            life: v["life"].as_i64().map(|n| n as i32),
            player_life: v["playerLife"].as_i64().map(|n| n as i32),
        })
    }

    pub fn goal_survive(&self) -> u32 {
        self.challenge_survive.unwrap_or(self.survive).max(0) as u32
    }

    fn json(&self) -> Value {
        let mut v = json!({"survive": self.survive, "flip": self.flip, "rampEvery": self.ramp_every});
        if let Some(n) = &self.name {
            v["name"] = json!(n);
        }
        if let Some(c) = self.challenge_survive {
            v["challengeSurvive"] = json!(c);
        }
        if let Some(l) = self.life {
            v["life"] = json!(l);
        }
        if let Some(l) = self.player_life {
            v["playerLife"] = json!(l);
        }
        v
    }

    fn engine(&self) -> playmat_engine::career::HordeSpec {
        playmat_engine::career::HordeSpec {
            name: self.name.clone(),
            survive: self.survive,
            flip: self.flip,
            ramp_every: self.ramp_every,
            life: self.life,
            player_life: self.player_life,
        }
    }
}

/// One Career Archenemy Scheme (`CareerSetup.SchemeSpec`)
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SchemeSetup {
    pub name: String,
    pub text: String,
    pub damage_opponents: i32,
    pub life_loss_opponents: i32,
    pub gain_life: i32,
    pub draw_cards: i32,
    pub opponents_discard: i32,
    pub permanents: Vec<(String, bool)>,
    pub emblem: Option<String>,
}

impl SchemeSetup {
    fn of(v: &Value) -> Option<Self> {
        if !v.is_object() {
            return None;
        }
        let permanents = v["permanents"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| {
                        if let Some(s) = p.as_str() {
                            let (name, tapped) = s.split_once('|').map_or((s, false), |(n, f)| (n, f == "tapped"));
                            Some((name.trim().to_string(), tapped))
                        } else {
                            Some((p["name"].as_str()?.to_string(), p["tapped"].as_bool().unwrap_or(false)))
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Self {
            name: v["name"].as_str().unwrap_or("Scheme").to_string(),
            text: v["text"].as_str().unwrap_or("").to_string(),
            damage_opponents: v["damageOpponents"].as_i64().unwrap_or(0) as i32,
            life_loss_opponents: v["lifeLossOpponents"].as_i64().unwrap_or(0) as i32,
            gain_life: v["gainLife"].as_i64().unwrap_or(0) as i32,
            draw_cards: v["drawCards"].as_i64().unwrap_or(0) as i32,
            opponents_discard: v["opponentsDiscard"].as_i64().unwrap_or(0) as i32,
            permanents,
            emblem: v["emblem"].as_str().filter(|s| !s.is_empty()).map(String::from),
        })
    }

    fn json(&self) -> Value {
        let mut v = json!({
            "name": self.name,
            "text": self.text,
            "damageOpponents": self.damage_opponents,
            "lifeLossOpponents": self.life_loss_opponents,
            "gainLife": self.gain_life,
            "drawCards": self.draw_cards,
            "opponentsDiscard": self.opponents_discard,
            "permanents": self.permanents.iter().map(|(n, t)| json!({"name": n, "tapped": t})).collect::<Vec<_>>(),
        });
        if let Some(e) = &self.emblem {
            v["emblem"] = json!(e);
        }
        v
    }

    fn engine(&self, db: &CardDb) -> playmat_engine::career::SchemeSpec {
        playmat_engine::career::SchemeSpec {
            name: self.name.clone(),
            text: self.text.clone(),
            damage_opponents: self.damage_opponents,
            life_loss_opponents: self.life_loss_opponents,
            gain_life: self.gain_life,
            draw_cards: self.draw_cards,
            opponents_discard: self.opponents_discard,
            permanents: self.permanents.iter().filter_map(|(n, t)| Some((db.get(n)?, *t))).collect(),
            emblem: self.emblem.as_ref().and_then(|n| db.get(n)),
        }
    }
}

/// Career Archenemy setup (`CareerSetup.ArchenemyRules`)
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ArchenemySetup {
    pub name: Option<String>,
    pub player_is_archenemy: bool,
    pub archenemy_life: i32,
    pub challenger_life: i32,
    pub schemes: Vec<SchemeSetup>,
}

impl ArchenemySetup {
    fn of(v: &Value) -> Option<Self> {
        if !v.is_object() {
            return None;
        }
        Some(Self {
            name: v["name"].as_str().map(String::from),
            player_is_archenemy: v["playerIsArchenemy"].as_bool().unwrap_or(false),
            archenemy_life: v["archenemyLife"].as_i64().unwrap_or(60) as i32,
            challenger_life: v["challengerLife"].as_i64().unwrap_or(20) as i32,
            schemes: v["schemes"]
                .as_array()
                .map(|a| a.iter().filter_map(SchemeSetup::of).collect())
                .unwrap_or_default(),
        })
    }

    fn json(&self) -> Value {
        let mut v = json!({
            "playerIsArchenemy": self.player_is_archenemy,
            "archenemyLife": self.archenemy_life,
            "challengerLife": self.challenger_life,
            "schemes": self.schemes.iter().map(SchemeSetup::json).collect::<Vec<_>>(),
        });
        if let Some(n) = &self.name {
            v["name"] = json!(n);
        }
        v
    }

    fn engine(&self, db: &CardDb) -> playmat_engine::career::ArchenemySpec {
        playmat_engine::career::ArchenemySpec {
            name: self.name.clone(),
            player_is_archenemy: self.player_is_archenemy,
            archenemy_life: self.archenemy_life,
            challenger_life: self.challenger_life,
            schemes: self.schemes.iter().map(|s| s.engine(db)).collect(),
        }
    }
}

/// Career Two-Headed Giant setup (`CareerSetup.TwoHeadedGiantSpec`)
#[derive(Clone, Debug, PartialEq, Default)]
pub struct ThgSetup {
    pub name: Option<String>,
    pub partner_name: Option<String>,
    pub team_life: i32,
    pub commander: bool,
}

impl ThgSetup {
    fn of(v: &Value) -> Option<Self> {
        if !v.is_object() {
            return None;
        }
        Some(Self {
            name: v["name"].as_str().map(String::from),
            partner_name: v["partnerName"].as_str().map(String::from),
            team_life: v["teamLife"].as_i64().unwrap_or(30) as i32,
            commander: v["commander"].as_bool().unwrap_or(false),
        })
    }

    fn json(&self) -> Value {
        let mut v = json!({"teamLife": self.team_life, "commander": self.commander});
        if let Some(n) = &self.name {
            v["name"] = json!(n);
        }
        if let Some(p) = &self.partner_name {
            v["partnerName"] = json!(p);
        }
        v
    }

    fn engine(&self) -> playmat_engine::career::ThgSpec {
        playmat_engine::career::ThgSpec {
            name: self.name.clone(),
            partner_name: self.partner_name.clone(),
            team_life: self.team_life,
            commander: self.commander,
        }
    }
}

/// What a Career table starts with: the human's edge (`you`), the opponent's, personality, and special modes
#[derive(Clone, Debug, PartialEq, Default)]
pub struct CareerSetup {
    pub you: Option<Edge>,
    pub opponent: Option<Edge>,
    pub personality: Option<Personality>,
    pub puzzle: Option<PuzzleSetup>,
    pub horde: Option<HordeSetup>,
    pub archenemy: Option<ArchenemySetup>,
    pub thg: Option<ThgSetup>,
    pub pod: bool,
}

impl Edge {
    fn of(v: &Value) -> Option<Edge> {
        if !v.is_object() {
            return None;
        }
        let permanents = v["permanents"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| Some((p["name"].as_str()?.to_string(), p["tapped"].as_bool().unwrap_or(false))))
                    .collect()
            })
            .unwrap_or_default();
        let tokens = v["tokens"].as_array().map(|a| a.iter().filter_map(TokenSetup::of).collect()).unwrap_or_default();
        let mut timed: Vec<Timed> =
            v["timed"].as_array().map(|a| a.iter().filter_map(Timed::of).collect()).unwrap_or_default();
        if let Some(phases) = v["phases"].as_array() {
            for ph in phases {
                let Some(at_life) = ph["atLife"].as_i64().map(|n| n as i32) else { continue };
                let ph_tokens: Vec<TokenSetup> =
                    ph["tokens"].as_array().map(|a| a.iter().filter_map(TokenSetup::of).collect()).unwrap_or_default();
                let draw = ph["draw"].as_u64().unwrap_or(0) as u32;
                let gain_life = ph["gainLife"].as_i64().unwrap_or(0) as i32;
                let message = ph["say"].as_str().map(String::from);
                let rule = message.clone().unwrap_or_else(|| format!("At {at_life} life or less, phase triggers."));
                let then = (!ph_tokens.is_empty() || draw > 0)
                    .then(|| Box::new(Edge { cards: draw, tokens: ph_tokens, ..Default::default() }));
                timed.push(Timed {
                    when: "life".to_string(),
                    turn: None,
                    life: Some(at_life),
                    card: None,
                    who: "opponent".to_string(),
                    rule,
                    message,
                    gain_life,
                    then,
                });
            }
        }
        Some(Edge {
            life: v["life"].as_i64().map(|n| n as i32),
            life_bonus: v["lifeBonus"].as_i64().unwrap_or(0) as i32,
            cards: v["cards"].as_u64().unwrap_or(0) as u32,
            permanents,
            tokens,
            emblem: v["emblem"].as_str().map(String::from),
            log: v["log"].as_str().map(String::from),
            timed,
        })
    }

    fn json(&self) -> Value {
        let permanents: Vec<Value> = self.permanents.iter().map(|(n, t)| json!({"name": n, "tapped": t})).collect();
        let mut v = json!({"lifeBonus": self.life_bonus, "cards": self.cards, "permanents": permanents});
        if let Some(life) = self.life {
            v["life"] = json!(life);
        }
        if !self.tokens.is_empty() {
            v["tokens"] = Value::Array(self.tokens.iter().map(TokenSetup::json).collect());
        }
        if let Some(emblem) = &self.emblem {
            v["emblem"] = json!(emblem);
        }
        if let Some(log) = &self.log {
            v["log"] = json!(log);
        }
        if !self.timed.is_empty() {
            v["timed"] = Value::Array(self.timed.iter().map(Timed::json).collect());
        }
        v
    }

    /// The edge as the engine plays it, with its cards: one the engine lacks is left out, as Java's
    /// `CareerSetup.create` leaves out a card it can't find
    fn engine(&self, db: &CardDb) -> playmat_engine::career::Edge {
        playmat_engine::career::Edge {
            life: self.life,
            life_bonus: self.life_bonus,
            cards: self.cards,
            permanents: self.permanents.iter().filter_map(|(n, t)| Some((db.get(n)?, *t))).collect(),
            tokens: self.tokens.iter().map(TokenSetup::engine).collect(),
            emblem: self.emblem.as_ref().and_then(|n| db.get(n)),
            log: self.log.clone(),
        }
    }
}

impl CareerSetup {
    pub fn of(v: &Value) -> Option<CareerSetup> {
        if !v.is_object() {
            return None;
        }
        let p = &v["personality"];
        let lean = |k: &str| p[k].as_i64().unwrap_or(0).clamp(-100, 100) as i32;
        Some(CareerSetup {
            you: Edge::of(&v["you"]),
            opponent: Edge::of(&v["opponent"]),
            personality: p.is_object().then(|| Personality {
                aggression: lean("aggression"),
                risk: lean("risk"),
                patience: lean("patience"),
            }),
            puzzle: PuzzleSetup::of(&v["puzzle"]),
            horde: HordeSetup::of(&v["horde"]),
            archenemy: ArchenemySetup::of(&v["archenemy"]),
            thg: ThgSetup::of(&v["thg"]),
            pod: v["pod"].as_bool().unwrap_or(false),
        })
    }

    pub fn json(&self) -> Value {
        let mut v = json!({});
        if let Some(e) = &self.you {
            v["you"] = e.json();
        }
        if let Some(e) = &self.opponent {
            v["opponent"] = e.json();
        }
        if let Some(p) = &self.personality {
            v["personality"] = json!({"aggression": p.aggression, "risk": p.risk, "patience": p.patience});
        }
        if let Some(pz) = &self.puzzle {
            v["puzzle"] = pz.json();
        }
        if let Some(h) = &self.horde {
            v["horde"] = h.json();
        }
        if let Some(a) = &self.archenemy {
            v["archenemy"] = a.json();
        }
        if let Some(t) = &self.thg {
            v["thg"] = t.json();
        }
        if self.pod {
            v["pod"] = json!(true);
        }
        v
    }
}

impl Default for TableRules {
    fn default() -> Self {
        TableRules {
            starting_life: 20,
            free_mulligans: 0,
            ai_skill: None,
            rollback: false,
            ai_pin: None,
            ai_playbook: None,
            no_advice: None,
            no_practice: None,
            hints_left: None,
            setup: None,
            local_ai: None,
            game_type: None,
            attack_option: None,
            ends_when_humans_out: false,
            ally_teams: Vec::new(),
            start_hand_size: 7,
            mulligan_kind: "London".into(),
            per_player_emblems: Vec::new(),
            global_emblems: Vec::new(),
            alike_runs: false,
            bot_pacing: BotPacing::Off,
            smart_concede: false,
            bot_emotes: false,
        }
    }
}

impl TableRules {
    /// The JSON `HOST_GAME` carries them as (`startingLife`, `freeMulligans`, `aiSkill`, `botPacing`, `smartConcede`, `botEmotes`); a missing one is the default
    pub fn of(v: &Value) -> TableRules {
        let d = TableRules::default();
        let strs = |x: &Value| -> Vec<String> {
            x.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default()
        };
        TableRules {
            starting_life: v["startingLife"].as_i64().map(|n| n as i32).unwrap_or(d.starting_life),
            free_mulligans: v["freeMulligans"].as_u64().map(|n| n as u32).unwrap_or(d.free_mulligans),
            ai_skill: v["aiSkill"].as_u64().map(|n| n as u32),
            rollback: v["rollbackTurns"].as_bool().unwrap_or(d.rollback),
            ai_pin: v["aiPin"].as_str().map(String::from),
            ai_playbook: v["aiPlaybook"].as_str().map(String::from),
            no_advice: v["noAdvice"].as_str().map(String::from),
            no_practice: v["noPractice"].as_str().map(String::from),
            hints_left: v["hintsLeft"].as_u64().map(|n| n as u32),
            setup: CareerSetup::of(&v["setup"]),
            local_ai: LocalAiConfig::of(&v["localAi"]),
            game_type: v["gameType"].as_str().filter(|s| !s.is_empty()).map(String::from),
            attack_option: v["attackOption"].as_str().filter(|s| !s.is_empty()).map(String::from),
            ends_when_humans_out: v["endsWhenHumansOut"].as_bool().unwrap_or(false),
            ally_teams: v["allyTeams"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as u8)).collect())
                .unwrap_or_default(),
            start_hand_size: v["startHandSize"]
                .as_u64()
                .map(|n| (n as usize).clamp(1, 20))
                .unwrap_or(d.start_hand_size),
            mulligan_kind: v["mulliganKind"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(String::from)
                .unwrap_or(d.mulligan_kind),
            per_player_emblems: strs(&v["perPlayerEmblems"]),
            global_emblems: strs(&v["globalEmblems"]),
            alike_runs: v["alikeRuns"].as_bool().unwrap_or(d.alike_runs),
            bot_pacing: v["botPacing"].as_str().map(BotPacing::parse).unwrap_or(d.bot_pacing),
            smart_concede: v["smartConcede"].as_bool().unwrap_or(d.smart_concede),
            bot_emotes: v["botEmotes"].as_bool().unwrap_or(d.bot_emotes),
        }
    }

    pub fn json(&self) -> Value {
        let mut v = json!({"startingLife": self.starting_life, "freeMulligans": self.free_mulligans, "aiSkill": self.ai_skill,
               "rollbackTurns": self.rollback});
        // only a pinned seat says so: records from before pins read the same
        if let Some(pin) = &self.ai_pin {
            v["aiPin"] = json!(pin);
        }
        if let Some(pb) = &self.ai_playbook {
            v["aiPlaybook"] = json!(pb);
        }
        if let Some(why) = &self.no_advice {
            v["noAdvice"] = json!(why);
        }
        if let Some(why) = &self.no_practice {
            v["noPractice"] = json!(why);
        }
        if let Some(n) = self.hints_left {
            v["hintsLeft"] = json!(n);
        }
        if let Some(setup) = &self.setup {
            v["setup"] = setup.json();
        }
        if let Some(local_ai) = &self.local_ai {
            v["localAi"] = local_ai.json();
        }
        if let Some(gt) = &self.game_type {
            v["gameType"] = json!(gt);
        }
        if let Some(ao) = &self.attack_option {
            v["attackOption"] = json!(ao);
        }
        if self.ends_when_humans_out {
            v["endsWhenHumansOut"] = json!(true);
        }
        if !self.ally_teams.is_empty() {
            v["allyTeams"] = json!(self.ally_teams);
        }
        if self.start_hand_size != 7 {
            v["startHandSize"] = json!(self.start_hand_size);
        }
        if self.mulligan_kind != "London" {
            v["mulliganKind"] = json!(self.mulligan_kind);
        }
        if !self.per_player_emblems.is_empty() {
            v["perPlayerEmblems"] = json!(self.per_player_emblems);
        }
        if !self.global_emblems.is_empty() {
            v["globalEmblems"] = json!(self.global_emblems);
        }
        if self.alike_runs {
            v["alikeRuns"] = json!(true);
        }
        if self.bot_pacing != BotPacing::Off {
            v["botPacing"] = json!(self.bot_pacing.as_str());
        }
        if self.smart_concede {
            v["smartConcede"] = json!(true);
        }
        if self.bot_emotes {
            v["botEmotes"] = json!(true);
        }
        v
    }

    /// The AI's search for its skill: Java's AI looks less far at a lower skill (`ComputerPlayer6.maxDepth`); the
    /// lowest skills play the quick answers only. A pinned seat plays its pin.
    pub fn ai_config(&self) -> Option<Config> {
        let mut cfg = playmat_ai::entrants::seat(self.ai_skill, self.ai_pin.as_deref())?;
        if cfg.playbook.is_none() {
            cfg.playbook = self.ai_playbook.clone();
        }
        Some(cfg)
    }
}

#[derive(Clone, Debug)]
pub struct Start {
    pub game_id: String,
    pub seed: i64,
    pub seats: Vec<SeatStart>,
    /// starting life, free mulligans, the AI's skill
    pub rules: TableRules,
    /// the table's priority timer
    pub timer: Timer,
    /// the player id of who chooses who plays first: in a match, the previous game's loser; none for a random seat
    pub chooser: Option<String>,
    /// where the game's record goes (`record.rs`): its start, the players' calls, the log and the end
    pub record: Option<std::path::PathBuf>,
    /// where the game's replay goes (`replay.rs`), for the web client's History
    pub replay: Option<std::path::PathBuf>,
    /// the game log's lines as they're written, with their turn (a replay compares them with the record's)
    pub log_to: Option<LogSink>,
    /// a live game: answers the client sent before a question was asked are for an earlier one (a double click, an
    /// answer that crossed the AI's move) and are dropped. Off for a record's replay, whose calls are all queued at once.
    pub drop_stale: bool,
    /// a game that carries on from the start of a turn of an earlier one (a save, "Try this turn again", a what-if):
    /// the earlier game's start and calls, played without the client to that turn
    pub prelude: Option<Prelude>,
    /// the game's lines (`HOST_TURN`): at each turn's start, what a save of it needs (Java asks for them at solo
    /// tables)
    pub lines: bool,
    /// allow cards present in `cards.json` that are not yet listed in `verified.txt` (used in standalone zero-Java mode)
    pub allow_unverified: bool,
}

impl Start {
    /// What object ids are made from: the game id of the line's first game, so a line's calls name the same objects
    /// in every game that carries it on
    pub fn ids_key(&self) -> &str {
        match &self.prelude {
            Some(p) => p.start.ids_key(),
            None => &self.game_id,
        }
    }
}

/// The start of a turn of a hosted game, as a later game carries it on: the line's first start, and every call since,
/// by seat, with the first start's player ids (`HOST_TURN`'s `line`)
#[derive(Clone, Debug)]
pub struct Prelude {
    pub start: Box<Start>,
    pub calls: Vec<(Seat, Call)>,
    /// recorded AI decisions so replaying a prelude skips re-running AI searches
    pub ai_answers: Vec<Answer>,
    /// the turn it carries on from: once the calls are played, the game goes live at that turn's first priority
    pub turn: u32,
}

/// What a client sends during the game (`GameApi`)
#[derive(Clone, Debug)]
pub enum Call {
    /// `gameJoin`: the client is ready (again, after a reconnect): the whole view and the open question
    Join,
    Uuid(Option<String>),
    Bool(bool),
    Int(i32),
    Str(String),
    ManaType(String),
    /// `sendPlayerAction`: the action and its data
    Action(String, Option<Value>),
    /// `connectSetUserData` during the game: the player's settings now. In a game's line, one that applied at a
    /// priority before the player was asked says which (`Host::priorities`), so it applies there again.
    Settings(Value, Option<u32>),
    /// `gameResync`: the open question again
    Resync,
    /// `matchQuit`
    Quit,
    /// `gameAdvise`: what the AI would do in the player's place at the open question, at a skill (1 to 10), sent
    /// back as Java's `Advice`; nothing in the game changes
    Advise(u32, Sender<Value>),
    /// `gamePractice`: a practice tool (`HAND`, `BATTLEFIELD`, `DRAW`, `UNTAP_ALL`, `LIFE`) with its card and
    /// amount, run at the player's next priority; the reply says why not (empty: queued)
    Practice(String, Option<String>, i32, Option<Sender<String>>),
    /// `gamePuzzleExport`: snapshot the live board (`PuzzleKit.capture`) for a seat, including the opponent's hidden
    /// hand and top three library cards; nothing in the game changes
    ExportPuzzle {
        name: Option<String>,
        text: Option<String>,
        objective: Option<String>,
        reply: Sender<Result<Value, String>>,
    },
}

/// A callback for the client: `{objectId, data, method}`; the gateway numbers it (`messageId`)
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub method: String,
    pub object_id: String,
    pub data: Value,
    /// the seat it's for (its view, its question); none: every player's (the game log). `HOST_TURN` is the
    /// gateway's own.
    pub to: Option<Seat>,
}

impl Event {
    pub fn json(&self) -> Value {
        json!({"objectId": self.object_id, "data": self.data, "method": self.method})
    }
}

/// How the game ended
#[derive(Clone, Debug, Default)]
pub struct Ended {
    /// the winner's seat; none for a draw
    pub winner: Option<Seat>,
    pub turns: u32,
    /// why, for the server's log: "over", "conceded" (the game), "quit" (the match: `matchQuit`, or no answer for
    /// 30 minutes), "timed out" (the loser's priority timer ran out, which loses the match), "error: …". The one
    /// who conceded, quit or timed out is the loser.
    pub reason: String,
    /// each seat's priority time left in seconds, for the match's next game; none without a timer
    pub time_left: Vec<Option<u32>>,
    /// what Java needs of the game's end besides the result: each seat's life and poison (`players`, by seat), the
    /// first human's Career tally (`tally`, `tally.rs`) and every human's (`tallies`, by player id); null when the
    /// game never started
    pub summary: Value,
}

/// Where a game's calls come in: each with the seat it's from
pub type Calls = (Sender<(Seat, Call)>, Receiver<(Seat, Call)>);

pub struct HostedGame {
    pub game_id: String,
    pub chat_id: String,
    calls: Sender<(Seat, Call)>,
    pub events: Receiver<Event>,
    pub ai_eval_inbox: AiEvalInbox,
    thread: Option<JoinHandle<Ended>>,
    /// the first human's seat, whose calls `call` sends
    seat: Seat,
}

impl HostedGame {
    /// Deals the game and starts its thread; it waits for the humans' `Join`.
    pub fn start(start: Start, db: Arc<CardDb>) -> Result<HostedGame, String> {
        Self::start_with(start, db, channel())
    }

    /// The same, with the channel its calls come in on (made before the game, so no call is lost while it starts)
    pub fn start_with(start: Start, db: Arc<CardDb>, calls: Calls) -> Result<HostedGame, String> {
        if start.seats.len() < 2 {
            return Err("a game needs at least two seats".into());
        }
        if !start.seats.iter().any(|s| s.human) {
            return Err("nobody to play the game for".into());
        }
        let mut missing = Vec::new();
        let mut seen_missing = std::collections::HashSet::new();
        for s in start.seats.iter().chain(start.prelude.iter().flat_map(|p| p.start.seats.iter())) {
            for c in s.deck.iter().chain(s.commanders.iter()).chain(s.sideboard.iter()) {
                if db.get(c).is_none() {
                    if seen_missing.insert(c.as_str()) {
                        missing.push(c.clone());
                    }
                    continue;
                }
                // a card the engine has but that isn't checked against Java yet keeps the game on Java
                // unless standalone mode explicitly allows unverified translated cards
                if !playmat_engine::is_verified(c) && !start.allow_unverified {
                    return Err(format!("card not verified: {c}"));
                }
            }
        }
        if !missing.is_empty() {
            if missing.len() == 1 {
                return Err(format!("card not yet implemented in Playmat: {}", missing[0]));
            }
            const MAX_LISTED: usize = 12;
            let summary = if missing.len() > MAX_LISTED {
                format!("{}, and {} more", missing[..MAX_LISTED].join(", "), missing.len() - MAX_LISTED)
            } else {
                missing.join(", ")
            };
            return Err(format!("cards not yet implemented in Playmat: {summary}"));
        }
        if let Some(p) = &start.prelude {
            let same = p.start.seats.len() == start.seats.len()
                && p.start.seats.iter().zip(&start.seats).all(|(a, b)| a.human == b.human && a.deck == b.deck);
            if !same {
                return Err("the saved game's seats or decks aren't this table's".into());
            }
        }
        let seat = start.seats.iter().position(|s| s.human).unwrap_or(0);
        let chat_id = Ids::chat_of(&start.game_id);
        let (calls, calls_in) = calls;
        let (events_out, events) = channel();
        let ai_eval_inbox = AiEvalInbox::new();
        let ai_eval_pending = Arc::clone(&ai_eval_inbox.pending);
        let game_id = start.game_id.clone();
        let chat = chat_id.clone();
        let thread = std::thread::Builder::new()
            .name(format!("host {}", start.game_id))
            .spawn(move || {
                let mut host = Host::new(start, &db, chat, calls_in, events_out, ai_eval_pending);
                let run = catch_unwind(AssertUnwindSafe(|| host.play(&db)));
                let ended = match run {
                    Ok(ended) => ended,
                    Err(e) => {
                        let why = e
                            .downcast_ref::<String>()
                            .cloned()
                            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                            .unwrap_or_default();
                        // as Java's `GameController.handleGameException`: the error, then the end
                        let error = format!(
                            "The game stopped on an error.\n\n{why}\nEngine: Rust host {}",
                            env!("CARGO_PKG_VERSION")
                        );
                        host.replaying = None;
                        for seat in host.humans() {
                            host.send(Some(seat), "GAME_ERROR", &host.game_id.clone(), Value::String(error.clone()));
                        }
                        host.over(None, &format!("The game stopped on an error and ends as a draw. ({why})"));
                        Ended {
                            winner: None,
                            turns: host.game.turn,
                            reason: format!("error: {why}"),
                            ..Ended::default()
                        }
                    }
                };
                if let Some(r) = host.record.as_mut() {
                    r.end(&ended);
                }
                ended
            })
            .map_err(|e| e.to_string())?;
        Ok(HostedGame { game_id, chat_id, calls, events, ai_eval_inbox, thread: Some(thread), seat })
    }

    /// Its parts, for a host that keeps the calls and the events apart: where calls go, the events, the thread
    pub fn split(mut self) -> (Sender<(Seat, Call)>, Receiver<Event>, JoinHandle<Ended>) {
        let thread = self.thread.take().expect("a started game");
        (self.calls, self.events, thread)
    }

    /// Delivers a browser neural evaluation reply directly to the waiting `BrowserRemoteNet`.
    pub fn ai_eval_inbox(&self) -> AiEvalInbox {
        self.ai_eval_inbox.clone()
    }

    /// A call from the first human
    pub fn call(&self, c: Call) {
        let _ = self.calls.send((self.seat, c));
    }

    /// A call from a seat's player
    pub fn call_as(&self, seat: Seat, c: Call) {
        let _ = self.calls.send((seat, c));
    }

    /// Waits for the game's end (after its `GAME_OVER`)
    pub fn join(mut self) -> Ended {
        let thread = self.thread.take().expect("a started game");
        thread.join().unwrap_or(Ended { reason: "panic".into(), ..Ended::default() })
    }

    pub fn finished(&self) -> bool {
        self.thread.as_ref().is_none_or(|t| t.is_finished())
    }
}

/// How long a game waits for a player before it's given up (an abandoned game)
const IDLE: Duration = Duration::from_secs(30 * 60);

/// A seat's own side of the game: a human's settings, what they were sent, what they set during it
struct Player {
    human: bool,
    settings: Settings,
    passing: Passing,
    /// the ids of the player's last render
    ids: Ids,
    joined: bool,
    /// the open question's callback, for a resync
    open: Option<Event>,
    /// the last view sent, so a state the client already has isn't sent again
    last_view: Option<Value>,
    /// the last game event's number sent (`GameEventView.seq`)
    event_seq: u64,
    /// the events the client was sent (or that it had no use for) so far, as the engine recorded them
    events_sent: Vec<playmat_engine::state::GameEvent>,
    /// auto-answers the player asked for (`REQUEST_AUTO_ANSWER_TEXT_*`): the question's text and the answer
    auto_answers: Vec<(String, bool)>,
    /// trigger orders the player set (`TRIGGER_AUTO_ORDER_*`): triggers by rule text (with their source's name)
    order_first: Vec<String>,
    order_last: Vec<String>,
    /// last-seen trigger rule text by ephemeral trigger UUID, so replayed `TRIGGER_AUTO_ORDER_ABILITY_*` works outside a prompt
    trigger_rule_by_uuid: HashMap<String, String>,
    /// the game before the mana the player made at priority since they last did anything else, for "Undo tap"
    /// (`PlayerImpl.storedBookmark`)
    undo_point: Option<Game>,
    /// what the player last did at priority (`PlayerImpl.justActivatedType`): the object they played and the stack's
    /// size then, for "pass priority after casting / activating"
    just_played: Option<(ObjId, usize)>,
    /// whether this player allows others to request permission to see their hand
    permission_requests_allowed: bool,
    /// pending hand-view permission requester seat
    hand_permission_requester: Option<Seat>,
    /// the seat's `UserData` as Java's `PlayerView.userData` shows it (avatar and bot cosmetics: avatar, sleeve, playmat, frame, title, level)
    user_data: Value,
}

/// Per-decision wall-clock budget (ms) for live interactive games (`drop_stale == true`).
/// Override with `PLAYMAT_LIVE_AI_TIME_MS` (`0` disables).
fn live_ai_time_ms(n_seats: usize, skill: Option<u32>) -> u32 {
    if let Ok(raw) = std::env::var("PLAYMAT_LIVE_AI_TIME_MS") {
        if let Ok(val) = raw.trim().parse::<u32>() {
            return val;
        }
    }
    let base = if n_seats > 2 { 900 } else { 1500 };
    match skill.unwrap_or(6) {
        0..=1 => 0,
        2..=3 => base * 50 / 100,
        4..=5 => base * 75 / 100,
        _ => base,
    }
}

/// Hard wall-clock cap (ms) for AI thinking across a consecutive stretch without a human prompt (matches Java's 60s
/// cap). Override with `PLAYMAT_AI_MAX_THINK_MS` (always clamped to 60_000 ms).
fn live_ai_max_stretch_ms() -> u64 {
    std::env::var("PLAYMAT_AI_MAX_THINK_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&v| v > 0)
        .unwrap_or(55_000)
        .min(60_000)
}

/// Per-turn wall-clock cap (ms) for an AI turn in live interactive games.
fn live_ai_max_turn_ms(n_seats: usize) -> u64 {
    let default_ms = if n_seats > 2 { 15_000 } else { 45_000 };
    default_ms.min(live_ai_max_stretch_ms())
}

/// While a run of identical triggers resolves by itself the board is sent at most this often, not several times a copy:
/// each is the whole board, which grows with every token the run makes.
const RUN_UPDATE_GAP: Duration = Duration::from_millis(150);

/// The gap after a board that took `cost` to make: with hundreds of permanents that alone takes longer than
/// `RUN_UPDATE_GAP`, and the run would mostly wait for boards. A quarter of the time, but never more than a second apart.
fn run_update_gap(cost: Duration) -> Duration {
    (cost * 3).clamp(RUN_UPDATE_GAP, Duration::from_secs(1))
}

/// A prelude being played: its calls left, and the turn the game goes live at
struct Replaying {
    calls: std::collections::VecDeque<(Seat, Call)>,
    ai_answers: std::collections::VecDeque<Answer>,
    turn: u32,
    /// the live game's start: its timer, settings and drop of late answers, taken on when it goes live
    live: Box<Start>,
}

struct Host {
    game: Game,
    record: Option<crate::record::Recorder>,
    replay: Option<crate::replay::ReplayWriter>,
    log_to: Option<LogSink>,
    drop_stale: bool,
    /// the calls other than answers that came in before a question, played at its start (`drop_stale`)
    held: std::collections::VecDeque<(Seat, Call)>,
    /// how many times a human had priority, asked or not: where in the game changed settings apply
    priorities: u32,
    game_id: String,
    chat_id: String,
    names: Vec<String>,
    seats: Vec<Player>,
    /// every card the engine has, sorted by name: what "choose a card name" offers (`prompts::offer_names`)
    cards: Vec<Arc<playmat_engine::card::CardDef>>,
    /// the AI's seat; none in a game between people
    ai: Option<Seat>,
    /// the ids the game log's lines are written with
    log_ids: Ids,
    table: Table,
    calls: Receiver<(Seat, Call)>,
    events: Sender<Event>,
    log_seen: usize,
    conceded: Option<Seat>,
    /// the loser left the match, not only the game
    quit: bool,
    /// who chooses who plays first, when the table says
    chooser: Option<Seat>,
    /// the rule texts of the triggers the open question asks to order, by place
    open_triggers: Vec<String>,
    /// the open question, for advice, with the seat it's for (a controlled turn's: not the asked player's)
    open_query: Option<(Seat, Query)>,
    /// the priority timer
    clock: Clock,
    /// the seat being asked, whose clock runs
    asking: Option<Seat>,
    /// the seat whose time ran out (it lost)
    timed_out: Option<Seat>,
    /// each turn's game at its first priority, for a rollback (`GameImpl.gameStatesRollBack`, the last few)
    turn_starts: std::collections::BTreeMap<u32, Game>,
    rollback: bool,
    /// a rollback one player asked for and the other has yet to allow (`GameController.requestPermissionToRollback`):
    /// who asked, and to which turn
    rollback_request: Option<(Seat, u32)>,
    /// the game the engine plays on from instead (an undo, a rollback, a practice tool): the question being asked is
    /// dropped
    restart: Option<Game>,
    /// practice tools to run at the human's next priority: for whom, the tool, its card and amount
    practice: Vec<(Seat, String, Option<String>, i32)>,
    /// the table's refusals: advice and practice tools (a ranked game's)
    no_advice: Option<String>,
    no_practice: Option<String>,
    /// a practice tool was used: the game pays no Career progress (`CareerTally.taint`)
    practiced: bool,
    /// hints left (a Career game's), and how many were given: Java counts them at the end (`CareerService.assisted`)
    hints_left: Option<u32>,
    hints_given: u32,
    /// the Career table's setup, played after the mulligans
    setup: Option<CareerSetup>,
    /// whether setup life overrides / bonuses have already been applied before starting-player choice
    setup_life_applied: bool,
    /// live AI thinking caps: when the current AI-only stretch started, when the current turn's AI thinking started,
    /// and when the last periodic progress view update was emitted
    ai_stretch_started: Option<Instant>,
    ai_turn_started: Option<(u32, Instant)>,
    ai_last_update: Option<Instant>,
    /// runs of identical triggers the live AI has thought about and passed on
    ai_runs: crate::ai_runs::AiRuns,
    /// when the board was last sent, and whether it has changed since (`RUN_UPDATE_GAP`)
    updated_at: Option<Instant>,
    update_gap: Duration,
    update_due: bool,
    /// the AI's personality: the seed of its dice (the first game's, so a carried-on game rolls them again the same),
    /// the turn it last leaned on, and the answers it gives in the AI's place
    lean_seed: i64,
    leaned_turn: u32,
    lean_queue: std::collections::VecDeque<Answer>,
    /// the asked player is being asked at priority
    at_priority: bool,
    free_mulligans: u32,
    start_hand_size: usize,
    mulligan_kind: String,
    per_player_emblems: Vec<String>,
    global_emblems: Vec<String>,
    /// the prelude being played (no client sees it); none once the game is live
    replaying: Option<Replaying>,
    /// the line so far, for `HOST_TURN`: its first start, and every call since by seat (the first start's ids)
    line_start: Option<Value>,
    line_calls: Vec<(Seat, Call)>,
    line_ai_answers: Vec<Answer>,
    /// this game's player ids, and the line's first game's, to write calls in the line's ids
    players: Vec<String>,
    line_players: Vec<String>,
    /// the last turn whose start was seen
    turn_seen: u32,
    /// human-like think-time pacing for live AI seats
    bot_pacing: BotPacing,
    /// conservative deterministic 1v1 bot concession enabled
    smart_concede: bool,
    /// rare seeded table emotes from AI seats enabled
    bot_emotes: bool,
    /// deterministic jitter counter incremented per live AI decision
    bot_decisions: u64,
    /// per-seat smart-concede tracker: `(last_checked_turn, consecutive_hopeless_turns)`
    hopeless_turns: Vec<(u32, u32)>,
    /// per-seat guard so each AI seat emits at most one "Good game" per game
    bot_gg_sent: Vec<bool>,
    /// unregisters per-game `BrowserRemoteNet` from `playmat_ai::net` cache when this host exits
    _net_guard: RegisteredNetGuard,
}

impl Host {
    fn new(
        start: Start,
        db: &CardDb,
        chat_id: String,
        calls: Receiver<(Seat, Call)>,
        events: Sender<Event>,
        ai_eval_pending: AiEvalPending,
    ) -> Host {
        // a prelude's game is the line's first one, played again: its seed, decks, rules and settings
        let first = start.prelude.as_ref().map(|p| (*p.start).clone()).unwrap_or_else(|| start.clone());
        let n_seats = first.seats.len();
        let mut game = Game::new(n_seats, JavaRandom::new(first.seed).state());
        game.starting_life = first.rules.starting_life;
        game.alike_runs = first.rules.alike_runs;
        if let Some(gt) = &first.rules.game_type {
            game.commander_rules = playmat_engine::state::CommanderRules::from_game_type(gt);
        }
        if first.seats.iter().any(|s| !s.commanders.is_empty()) && !game.commander_rules.enabled {
            game.commander_rules.enabled = true;
            game.commander_rules.check_commander_damage = true;
        }
        if let Some(ao) =
            first.rules.attack_option.as_deref().and_then(playmat_engine::state::MultiplayerAttackOption::parse)
        {
            game.attack_option = ao;
        } else if n_seats > 2 {
            game.attack_option = playmat_engine::state::MultiplayerAttackOption::Multiple;
        }
        game.ends_when_humans_out = first.rules.ends_when_humans_out;
        game.human_seats = (0..n_seats).filter(|s| first.seats[*s].human).collect();
        game.ally_teams = first.rules.ally_teams.clone();
        for seat in 0..n_seats {
            game.player_mut(seat).life = first.rules.starting_life;
        }
        for (seat, s) in first.seats.iter().enumerate() {
            let mut library = Vec::new();
            for (i, name) in s.deck.iter().enumerate() {
                let def = db.get(name).expect("checked");
                let id = game.create_obj(def, seat, Zone::Library);
                if let Some(p) = start.seats[seat].printings.get(i).filter(|p| !p.is_empty()) {
                    game.set_printing(id, p);
                }
                library.push(id);
            }
            game.rng.shuffle(&mut library);
            game.player_mut(seat).library = library;
            for (i, name) in s.commanders.iter().enumerate() {
                let def = db.get(name).expect("checked");
                let is_sig =
                    game.commander_rules.is_oathbreaker && (def.is(CardType::Instant) || def.is(CardType::Sorcery));
                let id = game.create_obj(def, seat, Zone::Command);
                if let Some(p) = start.seats[seat].commander_printings.get(i).filter(|p| !p.is_empty()) {
                    game.set_printing(id, p);
                }
                game.register_commander(seat, id, is_sig);
            }
            for (i, name) in s.sideboard.iter().enumerate() {
                let def = db.get(name).expect("checked");
                let id = game.create_obj(def, seat, Zone::Outside);
                if let Some(p) = start.seats[seat].sideboard_printings.get(i).filter(|p| !p.is_empty()) {
                    game.set_printing(id, p);
                }
                game.player_mut(seat).outside.push(id);
            }
            game.player_mut(seat).sideboard = s.sideboard.len();
        }
        game.log = Some(Vec::new());
        // the views carry the game's events, as `GameEventRecorder` feeds Java's (the client's effects play them)
        game.events = Some(Vec::new());
        let players: Vec<String> = start.seats.iter().map(|s| s.player_id.clone()).collect();
        let line_players: Vec<String> = first.seats.iter().map(|s| s.player_id.clone()).collect();
        let key = start.ids_key().to_string();
        let seats: Vec<Player> = first
            .seats
            .iter()
            .enumerate()
            .map(|(seat, s)| {
                let settings = Settings::parse(s.user_data.as_ref());
                Player {
                    human: s.human,
                    settings,
                    passing: Passing::default(),
                    ids: Ids::new(&key, players.clone()),
                    joined: false,
                    open: None,
                    last_view: None,
                    event_seq: 0,
                    events_sent: Vec::new(),
                    auto_answers: Vec::new(),
                    order_first: Vec::new(),
                    order_last: Vec::new(),
                    trigger_rule_by_uuid: HashMap::new(),
                    undo_point: None,
                    just_played: None,
                    permission_requests_allowed: true,
                    hand_permission_requester: None,
                    user_data: normalize_seat_user_data(start.seats[seat].user_data.as_ref().or(s.user_data.as_ref())),
                }
            })
            .collect();
        for (seat, p) in seats.iter().enumerate() {
            if p.human {
                // the host decides when a human is asked
                game.player_mut(seat).every_priority = true;
                game.player_mut(seat).no_pool_check = !p.settings.confirm_empty_mana_pool;
                game.player_mut(seat).auto_target_off = p.settings.auto_target_level == 0;
                game.player_mut(seat).auto_target_all = p.settings.auto_target_level >= 2;
                pool_payment(&game, seat, &p.settings);
            }
        }
        let ai = seats.iter().position(|p| !p.human);
        let mut ai_seats = vec![None; n_seats];
        let mut net_guard = RegisteredNetGuard(None);
        for (seat_idx, p) in seats.iter().enumerate() {
            if p.human {
                continue;
            }
            if Some(seat_idx) == ai {
                if let Some(ref local_ai) = start.rules.local_ai {
                    let owner_seat = start
                        .seats
                        .iter()
                        .enumerate()
                        .find(|(_, s)| s.human && s.name.eq_ignore_ascii_case(&local_ai.owner_user))
                        .map(|(i, _)| i)
                        .or_else(|| start.seats.iter().position(|s| s.human));
                    let fallback = playmat_ai::net::of(&None);
                    let key = format!("browser:{}:{}", start.game_id, seat_idx);
                    let remote = Arc::new(BrowserRemoteNet {
                        name: local_ai.model_id.clone(),
                        game_id: start.game_id.clone(),
                        model_id: local_ai.model_id.clone(),
                        quant: local_ai.quant.clone(),
                        buckets: local_ai.buckets,
                        owner_seat,
                        events: events.clone(),
                        pending: ai_eval_pending.clone(),
                        next_id: AtomicU64::new(1),
                        fallback,
                        fallen_back: AtomicBool::new(false),
                    });
                    playmat_ai::net::register_custom(&key, remote);
                    net_guard = RegisteredNetGuard(Some(key.clone()));
                    let mut cfg = playmat_ai::entrants::seat(Some(10), None).unwrap_or_default();
                    cfg.net = Some(key);
                    cfg.iters = local_ai.iters.clamp(1, 512);
                    cfg.par = 16;
                    cfg.threads = 1;
                    cfg.time_ms = 0;
                    ai_seats[seat_idx] = Some(cfg);
                    continue;
                }
            }
            let mut seat_cfg = first.rules.ai_config();
            if start.drop_stale {
                if let Some(cfg) = seat_cfg.as_mut() {
                    if cfg.time_ms == 0 {
                        cfg.time_ms = live_ai_time_ms(n_seats, first.rules.ai_skill);
                    }
                    if n_seats > 2 {
                        cfg.extra_turns = 0;
                        cfg.budget = cfg.budget.min(1200);
                    }
                }
            }
            ai_seats[seat_idx] = seat_cfg;
        }
        let record = start.record.as_ref().and_then(|path| match crate::record::Recorder::create(path, &start) {
            Ok(r) => Some(r),
            Err(e) => {
                eprintln!("host {}: no record at {}: {e}", start.game_id, path.display());
                None
            }
        });
        let replay = start.replay.as_ref().and_then(|path| match crate::replay::ReplayWriter::create(path) {
            Ok(r) => Some(r),
            Err(e) => {
                eprintln!("host {}: no replay at {}: {e}", start.game_id, path.display());
                None
            }
        });
        let line_start = start.lines.then(|| crate::record::start_json(&first));
        let (replaying, line_calls) = match &start.prelude {
            Some(p) => {
                // the calls as this game's players: the line's player ids are this game's seats'
                let calls: std::collections::VecDeque<(Seat, Call)> =
                    p.calls.iter().map(|(s, c)| (*s, rename(c, &line_players, &players))).collect();
                let ai_answers: std::collections::VecDeque<Answer> = p.ai_answers.iter().cloned().collect();
                let live = Box::new(Start { prelude: None, ..start.clone() });
                (Some(Replaying { calls, ai_answers, turn: p.turn, live }), p.calls.clone())
            }
            None => (None, Vec::new()),
        };
        Host {
            game,
            record,
            replay,
            log_to: start.log_to.clone(),
            drop_stale: start.drop_stale && replaying.is_none(),
            held: Default::default(),
            priorities: 0,
            game_id: start.game_id.clone(),
            chat_id,
            names: start.seats.iter().map(|s| s.name.clone()).collect(),
            seats,
            cards: {
                let mut cards: Vec<_> = db.iter().cloned().collect();
                cards.sort_by(|a, b| a.name.cmp(&b.name));
                cards
            },
            ai,
            log_ids: Ids::new(&key, players.clone()),
            table: Table::new(ai_seats),
            calls,
            events,
            log_seen: 0,
            conceded: None,
            quit: false,
            chooser: first.chooser.as_ref().and_then(|c| first.seats.iter().position(|s| &s.player_id == c)),
            open_triggers: Vec::new(),
            open_query: None,
            // a prelude plays without the clock; the game's own starts when it goes live
            clock: Clock::new_for(if replaying.is_some() { Timer::default() } else { start.timer }, n_seats),
            asking: None,
            timed_out: None,
            turn_starts: std::collections::BTreeMap::new(),
            rollback: first.rules.rollback,
            rollback_request: None,
            restart: None,
            practice: Vec::new(),
            no_advice: start.rules.no_advice.clone(),
            no_practice: start.rules.no_practice.clone(),
            practiced: false,
            hints_left: start.rules.hints_left,
            hints_given: 0,
            setup: first.rules.setup.clone(),
            setup_life_applied: false,
            ai_stretch_started: None,
            ai_turn_started: None,
            ai_last_update: None,
            ai_runs: Default::default(),
            updated_at: None,
            update_gap: RUN_UPDATE_GAP,
            update_due: false,
            lean_seed: first.seed,
            leaned_turn: 0,
            lean_queue: std::collections::VecDeque::new(),
            at_priority: false,
            free_mulligans: first.rules.free_mulligans,
            start_hand_size: first.rules.start_hand_size.max(1),
            mulligan_kind: first.rules.mulligan_kind.clone(),
            per_player_emblems: first.rules.per_player_emblems.clone(),
            global_emblems: first.rules.global_emblems.clone(),
            replaying,
            line_start,
            line_calls,
            line_ai_answers: Vec::new(),
            players,
            line_players,
            turn_seen: 0,
            bot_pacing: start.rules.bot_pacing,
            smart_concede: start.rules.smart_concede,
            bot_emotes: start.rules.bot_emotes,
            bot_decisions: 0,
            hopeless_turns: vec![(0, 0); n_seats],
            bot_gg_sent: vec![false; n_seats],
            _net_guard: net_guard,
        }
    }

    /// The human seats
    fn humans(&self) -> Vec<Seat> {
        (0..self.seats.len()).filter(|s| self.seats[*s].human).collect()
    }

    /// The seat spectators and the replay see the board as: the first human's
    fn watch_seat(&self) -> Seat {
        self.seats.iter().position(|p| p.human).unwrap_or(0)
    }

    fn send(&self, to: Option<Seat>, method: &str, object_id: &str, data: Value) {
        if self.replaying.is_some() {
            return;
        }
        let _ = self.events.send(Event { method: method.into(), object_id: object_id.into(), data, to });
    }

    fn view(&mut self, seat: Seat) -> Value {
        let names: Vec<&str> = self.names.iter().map(String::as_str).collect();
        let passes: Vec<_> = self.seats.iter().enumerate().map(|(s, p)| p.passing.pass_flags(&self.game, s)).collect();
        let mut v = game_view_with_passes(&self.game, seat, &names, &passes);
        only_payment_objects(&self.game, &mut v);
        let mut v = self.seats[seat].ids.map(&self.game, v);
        // which engine plays the game (Java's views have none): the client shows that the Rust engine does
        v["engine"] = json!("rust");
        // a spell's card is the card it was in hand (the engine leaves it unnamed for the comparison with Java's,
        // whose spell has an id of its own): the client follows the card from hand to stack by it
        if let Some(Value::Object(stack)) = v.get_mut("stack") {
            for (id, card) in stack.iter_mut() {
                if card.get("cardId").and_then(Value::as_str) == Some("?") {
                    card["cardId"] = json!(id);
                }
            }
        }
        if let Some(Value::Array(players)) = v.get_mut("players") {
            for (s, p) in players.iter_mut().enumerate() {
                p["isHuman"] = json!(self.seats.get(s).is_some_and(|x| x.human));
                if let Some(x) = self.seats.get(s) {
                    p["userData"] = x.user_data.clone();
                }
            }
            // "Undo tap" (`PlayerView.statesSavedSize`): mana made at priority can be taken back
            if let Some(p) = players.get_mut(seat) {
                p["statesSavedSize"] = json!(usize::from(self.seats[seat].undo_point.is_some()));
            }
        }
        v["rollbackTurnsAllowed"] = json!(self.rollback);
        v
    }

    /// The game's events since the seat's last view, as `GameEventView`s for that player (`GameEventFeed.since`): a
    /// card that moved between zones they can't see (another player's draw) carries no identity. None: no new events
    fn take_events(&mut self, seat: Seat) -> Option<Value> {
        // the engine's game keeps every event (the host's game is a copy of it as it asks): what's new is what
        // follows the events sent already; an action taken back took its events back too
        let all = self.game.events.clone().unwrap_or_default();
        let p = &mut self.seats[seat];
        let same = p.events_sent.iter().zip(&all).take_while(|(a, b)| a == b).count();
        let mut events = all[same..].to_vec();
        p.events_sent = all;
        events.retain(|e| e.kind.shown());
        if events.is_empty() {
            return None;
        }
        let zone = |z: Option<Zone>| {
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
        for e in events {
            let kind = match e.kind {
                EventKind::Damage => "DAMAGE",
                EventKind::LifeGain => "LIFE_GAIN",
                EventKind::LifeLoss => "LIFE_LOSS",
                EventKind::Draw => "DRAW",
                EventKind::Zone => "ZONE",
                _ => continue,
            };
            let p = &mut self.seats[seat];
            p.event_seq += 1;
            let seen = match e.kind {
                EventKind::Draw => e.player == Some(seat),
                EventKind::Zone => public(e.from) || public(e.to) || e.player == Some(seat),
                _ => true,
            };
            let mut v = json!({"seq": p.event_seq, "kind": kind, "amount": e.amount, "combat": e.combat});
            let ids = &p.ids;
            if let Some(id) = e.player.and_then(|s| ids.players.get(s)) {
                v["playerId"] = json!(id);
            }
            if let (Some(from), Some(to)) = (zone(e.from), zone(e.to)) {
                v["fromZone"] = json!(from);
                v["toZone"] = json!(to);
            }
            if seen {
                match e.target {
                    Some(Target::Player(s)) => {
                        v["targetId"] = json!(ids.players.get(s));
                        v["targetName"] = json!(self.names.get(s));
                    }
                    Some(Target::Obj(o)) => {
                        v["targetId"] = json!(ids.object(o));
                        v["targetName"] = json!(self.game.obj(o).name());
                    }
                    _ => {}
                }
                if let Some(s) = e.source {
                    v["sourceId"] = json!(ids.object(s));
                    v["sourceName"] = json!(self.game.obj(s).name());
                }
            }
            out.push(v);
        }
        Some(Value::Array(out))
    }

    /// The view with the timer's fields (`GameView.priorityTime`, `PlayerView.priorityTimeLeftSecs`…), which change
    /// with the time, so they're left out of the comparison with the last view sent
    fn timed(&self, mut v: Value) -> Value {
        let now = Instant::now();
        let timer = self.clock.timer();
        v["priorityTime"] = json!(timer.priority_secs);
        v["bufferTime"] = json!(timer.buffer_secs);
        let saved = now_ms();
        if let Some(Value::Array(players)) = v.get_mut("players") {
            for (seat, p) in players.iter_mut().enumerate() {
                let (left, buffer) = self.clock.view_secs(seat, now);
                let priority = p["hasPriority"].as_bool().unwrap_or(false);
                p["priorityTimeLeftSecs"] = json!(left);
                p["priorityTimeSavedTimeMs"] = json!(saved);
                p["bufferTimeLeft"] = json!(buffer);
                // Java: the player with priority, or the one choosing
                p["timerActive"] = json!(priority || self.asking == Some(seat));
            }
        }
        v
    }

    /// The seat's open question again, its view's clocks as they are now; with none, its board
    fn send_open(&self, seat: Seat) {
        match self.seats[seat].open.clone() {
            Some(mut e) => {
                if let Some(mut v) = e.data.get_mut("gameView").map(Value::take) {
                    // (its events were played already)
                    if let Some(m) = v.as_object_mut() {
                        m.remove("events");
                    }
                    e.data["gameView"] = self.timed(v);
                }
                if self.replaying.is_none() {
                    let _ = self.events.send(e);
                }
            }
            None => {
                if let Some(v) = self.seats[seat].last_view.clone() {
                    self.send(Some(seat), "GAME_UPDATE", &self.game_id, self.timed(v));
                }
            }
        }
    }

    /// The game log's new lines, as the game chat's messages
    fn log(&mut self) {
        let lines: Vec<String> = match &self.game.log {
            Some(l) => l[self.log_seen.min(l.len())..].to_vec(),
            None => return,
        };
        self.log_seen += lines.len();
        if self.replaying.is_some() {
            // a prelude's lines were the earlier game's
            return;
        }
        let turn = format!("T{}.{}", self.game.turn, self.game.step.map(|s| s.name().to_string()).unwrap_or_default());
        for line in lines {
            let line = self.named(&line);
            if let Some(r) = self.record.as_mut() {
                r.line(json!({"log": line, "turn": self.game.turn}));
            }
            if let Some(l) = &self.log_to {
                l.lock().unwrap().push((self.game.turn, line.clone()));
            }
            let message = self.log_ids.text(&self.game, &line);
            let data = json!({"username": "", "message": message, "time": now_ms(), "turnInfo": turn,
                   "color": "BLACK", "messageType": "GAME"});
            if let Some(r) = self.replay.as_mut() {
                r.log(&data);
            }
            self.send(None, "CHATMESSAGE", &self.chat_id.clone(), data);
        }
    }

    /// Seat letters in the engine's lines (`A`, `B`) as the players' names
    fn named(&self, line: &str) -> String {
        let mut out = line.to_string();
        for (seat, name) in self.names.iter().enumerate() {
            let letter = (b'A' + seat as u8) as char;
            out = out.replace(
                &format!("<font color='#20B2AA'>{letter}</font>"),
                &format!("<font color='#20B2AA'>{name}</font>"),
            );
        }
        out
    }

    fn inform(&mut self, line: String) {
        if let Some(l) = self.game.log.as_mut() {
            l.push(line);
        }
        self.log();
    }

    /// `GAME_UPDATE` to each player whose board is out of date
    fn update(&mut self) {
        let started = Instant::now();
        self.update_except(None);
        self.updated_at = Some(Instant::now());
        self.update_gap = run_update_gap(started.elapsed());
        self.update_due = false;
    }

    /// Whether the board can wait for the next update: a run of identical triggers is resolving by itself
    fn update_can_wait(&self) -> bool {
        self.drop_stale
            && !self.game.over
            && self.updated_at.is_some_and(|t| t.elapsed() < self.update_gap)
            && self.seats.iter().enumerate().any(|(s, p)| p.human && p.passing.resolving_run(&self.game, s))
    }

    /// The same, but for the seat about to be asked (its question carries its board)
    fn update_except(&mut self, except: Option<Seat>) {
        if self.replaying.is_some() || !self.seats.iter().any(|p| p.joined) {
            return;
        }
        self.log();
        for seat in self.humans() {
            if !self.seats[seat].joined || Some(seat) == except {
                continue;
            }
            self.seats[seat].ids.clear();
            let view = self.view(seat);
            // (events with no change to show wait for the next view; an action taken back takes its events back too)
            if self.seats[seat].last_view.as_ref() != Some(&view) {
                let events = self.take_events(seat);
                self.seats[seat].last_view = Some(view.clone());
                let mut v = self.timed(view);
                if let Some(e) = events {
                    v["events"] = e;
                }
                self.send(Some(seat), "GAME_UPDATE", &self.game_id.clone(), v);
            }
        }
        if except.is_none() {
            self.replay_frame();
        }
    }

    /// The board as it is now, in the replay: the first human's view, every human's hand beside it
    fn replay_frame(&mut self) {
        if self.replaying.is_some() || self.replay.is_none() {
            return;
        }
        let watch = self.watch_seat();
        let Some(view) = self.seats[watch].last_view.clone() else { return };
        let hands: Vec<(String, Value)> = self
            .humans()
            .into_iter()
            .map(|s| {
                let hand = self.seats[s].last_view.as_ref().map(|v| v["myHand"].clone()).unwrap_or(json!({}));
                (self.names[s].clone(), hand)
            })
            .collect();
        if let Some(r) = self.replay.as_mut() {
            r.frame(&view, &hands);
        }
    }

    /// A player joins (or joins again): the whole board, and their open question
    fn join(&mut self, seat: Seat) {
        if !self.seats[seat].human {
            return;
        }
        if self.seats[seat].joined {
            // a reconnect: the whole view, then the question again
            let view = self.seats[seat].last_view.clone().unwrap_or(Value::Null);
            self.send(Some(seat), "GAME_INIT", &self.game_id.clone(), self.timed(view));
            if self.seats[seat].open.is_some() {
                self.send_open(seat);
            }
            return;
        }
        self.seats[seat].joined = true;
        self.seats[seat].ids.clear();
        let view = self.view(seat);
        // its events so far were before the player came
        self.seats[seat].events_sent = self.game.events.clone().unwrap_or_default();
        self.seats[seat].last_view = Some(view.clone());
        self.send(Some(seat), "GAME_INIT", &self.game_id.clone(), self.timed(view));
        self.log();
    }

    /// The next call: one held for the question, a prelude's, or one from a client
    fn next_call(&mut self, wait: Duration) -> Result<(Seat, Call), RecvTimeoutError> {
        if let Some(c) = self.held.pop_front() {
            return Ok(c);
        }
        if let Some(r) = self.replaying.as_mut() {
            // the prelude's calls only: a client's wait for the game to go live
            return r.calls.pop_front().ok_or(RecvTimeoutError::Disconnected);
        }
        self.calls.recv_timeout(wait)
    }

    /// A call taken: into the record, and into the game's line
    fn took(&mut self, from: Seat, call: &Call) {
        // (`change_settings` records the ones that change something)
        if self.replaying.is_some() || matches!(call, Call::Settings(..)) {
            return;
        }
        self.record_call(from, call);
    }

    fn record_call(&mut self, from: Seat, call: &Call) {
        if matches!(call, Call::Join | Call::Resync | Call::Advise(..) | Call::ExportPuzzle { .. }) {
            if let Some(r) = self.record.as_mut() {
                r.call(from, call, self.game.turn, None);
            }
            return;
        }
        if let Some(r) = self.record.as_mut() {
            let reference = match call {
                Call::Uuid(Some(u)) => self.seats[from].ids.ref_of(u),
                _ => None,
            };
            r.call(from, call, self.game.turn, reference);
        }
        if self.line_start.is_some() {
            self.line_calls.push((from, rename(call, &self.players, &self.line_players)));
        }
    }

    /// A player changed their settings during the game: the steps they stop in and what passes for them, from now on.
    /// `at`: the priority it applies before, when the player isn't being asked.
    fn change_settings(&mut self, from: Seat, user_data: Value, at: Option<u32>) {
        if !self.seats[from].human || !self.seats[from].settings.change(&user_data) {
            return;
        }
        if self.replaying.is_none() {
            self.record_call(from, &Call::Settings(user_data, at));
        }
    }

    /// Settings changed since the last question (during the opponent's turn, say) count at this priority already; a
    /// game played again from its line or its record applies them at the same one
    fn settle_settings(&mut self) {
        self.priorities += 1;
        let now = self.priorities;
        if self.replaying.is_none() {
            if self.drop_stale {
                self.drop_stale_answers(Some(now));
                return;
            }
            while let Ok(c) = self.calls.try_recv() {
                self.held.push_back(c);
            }
        }
        loop {
            let calls = self.replaying.as_mut().map_or(&mut self.held, |r| &mut r.calls);
            if !matches!(calls.front(), Some((_, Call::Settings(_, Some(at)))) if *at == now) {
                return;
            }
            if let Some((from, Call::Settings(user_data, at))) = calls.pop_front() {
                self.change_settings(from, user_data, at);
            }
        }
    }

    /// Waits for every human to join (`gameJoin`); false when one left first
    fn wait_joined(&mut self) -> bool {
        while let Some(missing) = self.humans().into_iter().find(|s| !self.seats[*s].joined) {
            let (from, call) = match self.next_call(IDLE) {
                Ok(c) => c,
                Err(_) => {
                    self.conceded = Some(missing);
                    self.quit = true;
                    return false;
                }
            };
            self.took(from, &call);
            if let Call::Join = call {
                self.join(from);
            } else if self.side_call(from, call) {
                return false;
            }
        }
        true
    }

    /// Asks a seat's player: renders the prompt with its view and waits for an answer that fits it. `None`: the game
    /// stops (a player conceded, quit or is gone; an undo or a rollback).
    fn ask(&mut self, seat: Seat, prompt: Value, accept: &dyn Fn(&Host, &Call) -> Option<Answer>) -> Option<Answer> {
        if self.replaying.is_none() && self.humans().iter().any(|s| !self.seats[*s].joined) && !self.wait_joined() {
            return None;
        }
        self.update_except(Some(seat));
        self.log();
        self.seats[seat].ids.clear();
        let view = self.view(seat);
        let prompt = self.seats[seat].ids.map(&self.game, prompt);
        let method = prompt["method"].as_str().unwrap_or("GAME_SELECT").to_string();
        let mut data = prompt["data"].clone();
        // the player's clock runs while they're asked (`HumanPlayer.waitForResponse`)
        self.asking = Some(seat);
        self.clock.resume(seat, Instant::now());
        let events = if self.replaying.is_none() { self.take_events(seat) } else { None };
        if let Some(d) = data.as_object_mut() {
            let mut v = self.timed(view.clone());
            if let Some(e) = events {
                v["events"] = e;
            }
            d.insert("gameView".into(), v);
        }
        self.seats[seat].last_view = Some(view);
        self.replay_frame();
        if debug() && self.replaying.is_none() {
            eprintln!(
                "host {} t{} {:?} seat {seat}: {} {}",
                self.game_id,
                self.game.turn,
                self.game.step,
                method,
                data["message"].as_str().unwrap_or("")
            );
        }
        let event = Event { method, object_id: self.game_id.clone(), data, to: Some(seat) };
        if self.drop_stale {
            self.drop_stale_answers(None);
        }
        self.seats[seat].open = Some(event.clone());
        if self.replaying.is_none() {
            let _ = self.events.send(event);
        }
        let answer = self.wait(seat, accept);
        self.clock.pause(Instant::now());
        self.asking = None;
        answer
    }

    /// Drains queued `PASS_PRIORITY_*` actions against the current `self.game` before advancing to a new
    /// turn or step, so an F9/F5/F4 pressed during mulligans or while an AI thinks is stamped with the
    /// turn/state it was sent in rather than firing late inside `Host::wait` on the player's next turn.
    fn drain_live_pass_actions(&mut self) {
        if !self.drop_stale || self.replaying.is_some() {
            return;
        }
        while let Ok(c) = self.calls.try_recv() {
            self.held.push_back(c);
        }
        let mut keep = std::collections::VecDeque::new();
        while let Some((from, call)) = self.held.pop_front() {
            if let Call::Action(ref action, _) = call {
                if self.seats.get(from).is_some_and(|p| p.human) && crate::skips::is_pass_action(action) {
                    let game = &self.game;
                    self.seats[from].passing.press(action, game, from);
                    continue;
                }
            }
            keep.push_back((from, call));
        }
        self.held = keep;
    }

    /// The answers already sent, before the question about to be asked: for an earlier one, so dropped (Java's
    /// `HumanPlayer` drops a response nobody waits for). The other calls wait for the question.
    /// Changed settings apply at once (`at`: see `change_settings`).
    fn drop_stale_answers(&mut self, at: Option<u32>) {
        while let Ok((from, call)) = self.calls.try_recv() {
            match call {
                Call::Uuid(_) | Call::Bool(_) | Call::Int(_) | Call::Str(_) | Call::ManaType(_) => {
                    if debug() {
                        eprintln!("host {} dropped a late answer {:?} from seat {from}", self.game_id, call);
                    }
                }
                Call::Settings(user_data, _) => self.change_settings(from, user_data, at),
                other => self.held.push_back((from, other)),
            }
        }
    }

    /// A call from a player who isn't being asked: their settings, a concede, a reconnect, a rollback's consent. True
    /// when the game stops for it.
    fn side_call(&mut self, from: Seat, call: Call) -> bool {
        if !self.seats[from].human {
            return false;
        }
        match call {
            Call::Join => self.join(from),
            Call::Resync => self.send_open(from),
            Call::Settings(user_data, _) => self.change_settings(from, user_data, None),
            Call::Quit => {
                self.conceded = Some(from);
                self.quit = true;
                return true;
            }
            Call::Advise(_, reply) => {
                let _ = reply.send(advice_none("Ask while the game waits for you."));
            }
            Call::ExportPuzzle { name, text, objective, reply } => {
                let res = self.export_puzzle(from, name.as_deref(), text.as_deref(), objective.as_deref());
                let _ = reply.send(res);
            }
            Call::Practice(tool, card, amount, reply) => {
                let problem = self.queue_practice(from, tool, card, amount);
                if let Some(r) = reply {
                    let _ = r.send(problem);
                }
            }
            Call::Action(action, data) => match action.as_str() {
                "CONCEDE" => {
                    self.conceded = Some(from);
                    return true;
                }
                "ADD_PERMISSION_TO_ROLLBACK_TURN" => {
                    if let Some((by, turns)) = self.rollback_request.filter(|(by, _)| *by != from) {
                        self.rollback_request = None;
                        let _ = by;
                        return self.roll_back(from, turns);
                    }
                }
                "DENY_PERMISSION_TO_ROLLBACK_TURN" => {
                    if self.rollback_request.is_some_and(|(by, _)| by != from) {
                        self.rollback_request = None;
                        let name = self.names[from].clone();
                        self.inform(format!("Rollback request denied by <font color='#20B2AA'>{name}</font>"));
                    }
                }
                "ROLLBACK_TURNS" => {
                    self.inform_seat(from, "You can only request a rollback if you have priority.");
                }
                "UNDO" => {}
                "REQUEST_PERMISSION_TO_SEE_HAND_CARDS" => self.request_hand_permission(from, data.as_ref()),
                "ADD_PERMISSION_TO_SEE_HAND_CARDS" => self.grant_hand_permission(from, data.as_ref()),
                "REVOKE_PERMISSIONS_TO_SEE_HAND_CARDS" => self.revoke_hand_permissions(from),
                "PERMISSION_REQUESTS_ALLOWED_ON" => {
                    self.seats[from].permission_requests_allowed = true;
                    self.inform_seat(from, "Permission requests to see your hand cards are now allowed.");
                }
                "PERMISSION_REQUESTS_ALLOWED_OFF" => {
                    self.seats[from].permission_requests_allowed = false;
                    self.inform_seat(from, "Permission requests to see your hand cards are now disabled.");
                }
                "VIEW_LIMITED_DECK" | "VIEW_SIDEBOARD" => self.show_sideboard(from),
                "RESET_AUTO_SELECT_REPLACEMENT_EFFECTS" => {
                    self.seats[from].auto_answers.clear();
                    self.inform_seat(from, "Reset auto-selected replacement effects.");
                }
                a if a.starts_with("REQUEST_AUTO_ANSWER_") => self.auto_answer(from, a, data.as_ref()),
                a if a.starts_with("TRIGGER_AUTO_ORDER_") => self.trigger_order(from, a, data.as_ref()),
                a if self.seats[from].settings.press(a) => pool_payment(&self.game, from, &self.seats[from].settings),
                a => {
                    let before = self.seats[from].passing.pass_flags(&self.game, from);
                    let game = &self.game;
                    self.seats[from].passing.press(a, game, from);
                    if self.seats[from].passing.pass_flags(&self.game, from) != before {
                        self.update_except(self.asking);
                    }
                }
            },
            // an answer from a player nobody asked: dropped (Java's `HumanPlayer` drops it)
            _ => {}
        }
        false
    }

    /// The asked player's answer to the open question; `None` when the game stops (someone left, their time ran out,
    /// an undo, a rollback)
    fn wait(&mut self, seat: Seat, accept: &dyn Fn(&Host, &Call) -> Option<Answer>) -> Option<Answer> {
        loop {
            let wait = match self.clock.remaining(seat, Instant::now()) {
                Some(left) => left.min(IDLE),
                None => IDLE,
            };
            let (from, call) = match self.next_call(wait) {
                Ok(c) => c,
                Err(RecvTimeoutError::Timeout) if self.clock.expired(seat, Instant::now()) => {
                    self.time_out(seat);
                    return None;
                }
                Err(_) if self.replaying.is_some() => {
                    // the prelude's calls ran out before its turn: the game goes live here, at this question
                    self.go_live();
                    if !self.wait_joined() {
                        return None;
                    }
                    self.send_open(seat);
                    continue;
                }
                Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => {
                    self.conceded = Some(seat);
                    self.quit = true;
                    return None;
                }
            };
            self.took(from, &call);
            if self.clock.expired(seat, Instant::now()) {
                // an answer after the time ran out (Java's timer thread ends the game first)
                self.time_out(seat);
                return None;
            }
            if debug() && self.replaying.is_none() {
                // an id: what it names in the game
                let named = match &call {
                    Call::Uuid(Some(u)) => self.seats[from].ids.ref_of(u).map(|r| {
                        let name = playmat_engine::replay::resolve(&self.game, r)
                            .and_then(|a| match a {
                                Answer::Obj(o) => Some(self.game.obj(o).name().to_string()),
                                _ => None,
                            })
                            .unwrap_or_default();
                        format!(" = {r} {name}")
                    }),
                    _ => None,
                };
                eprintln!("host {} <- seat {from} {:?}{}", self.game_id, call, named.unwrap_or_default());
            }
            if from != seat {
                if self.side_call(from, call) {
                    return None;
                }
                continue;
            }
            match &call {
                Call::Join => {
                    self.join(seat);
                    continue;
                }
                Call::Resync => {
                    self.send_open(seat);
                    continue;
                }
                Call::Settings(user_data, _) => {
                    self.change_settings(seat, user_data.clone(), None);
                    continue;
                }
                Call::Quit => {
                    self.conceded = Some(seat);
                    self.quit = true;
                    return None;
                }
                Call::Advise(skill, reply) => {
                    let advice = self.advise(seat, *skill);
                    let _ = reply.send(advice);
                    continue;
                }
                Call::ExportPuzzle { name, text, objective, reply } => {
                    let res = self.export_puzzle(seat, name.as_deref(), text.as_deref(), objective.as_deref());
                    let _ = reply.send(res);
                    continue;
                }
                Call::Practice(tool, card, amount, reply) => {
                    let problem = self.queue_practice(seat, tool.clone(), card.clone(), *amount);
                    if let Some(r) = reply {
                        let _ = r.send(problem.clone());
                    }
                    // at priority it runs now: the game plays on from it
                    if problem.is_empty() && self.at_priority {
                        self.restart = Some(self.game.clone());
                        return None;
                    }
                    continue;
                }
                Call::Action(action, data) => match action.as_str() {
                    "CONCEDE" => {
                        self.conceded = Some(seat);
                        return None;
                    }
                    "UNDO" => {
                        // `GameImpl.undo`: the mana made since the last action is taken back
                        if self.at_priority {
                            if let Some(g) = self.seats[seat].undo_point.take() {
                                self.restart = Some(g);
                                return None;
                            }
                        }
                        continue;
                    }
                    "ROLLBACK_TURNS" => {
                        if !self.at_priority {
                            self.inform_seat(seat, "You can only request a rollback if you have priority.");
                            continue;
                        }
                        let back = data.as_ref().and_then(Value::as_u64).unwrap_or(0) as u32;
                        let others: Vec<Seat> = self.humans().into_iter().filter(|s| *s != seat).collect();
                        if others.is_empty() {
                            // against the AI: nobody else to ask
                            if self.roll_back(seat, back) {
                                return None;
                            }
                        } else if self.rollback_state(back).is_none() {
                            self.inform_seat(seat, "That turn is not available for rollback.");
                        } else {
                            // `GameController.requestPermissionToRollback`: the other player allows it, or not
                            self.rollback_request = Some((seat, back));
                            for other in others {
                                self.ask_rollback(seat, other, back);
                            }
                        }
                        continue;
                    }
                    a if a.starts_with("REQUEST_AUTO_ANSWER_") => {
                        self.auto_answer(seat, a, data.as_ref());
                        continue;
                    }
                    a if a.starts_with("TRIGGER_AUTO_ORDER_") => {
                        self.trigger_order(seat, a, data.as_ref());
                        continue;
                    }
                    "REQUEST_PERMISSION_TO_SEE_HAND_CARDS" => {
                        self.request_hand_permission(seat, data.as_ref());
                        continue;
                    }
                    "ADD_PERMISSION_TO_SEE_HAND_CARDS" => {
                        self.grant_hand_permission(seat, data.as_ref());
                        continue;
                    }
                    "REVOKE_PERMISSIONS_TO_SEE_HAND_CARDS" => {
                        self.revoke_hand_permissions(seat);
                        continue;
                    }
                    "PERMISSION_REQUESTS_ALLOWED_ON" => {
                        self.seats[seat].permission_requests_allowed = true;
                        self.inform_seat(seat, "Permission requests to see your hand cards are now allowed.");
                        continue;
                    }
                    "PERMISSION_REQUESTS_ALLOWED_OFF" => {
                        self.seats[seat].permission_requests_allowed = false;
                        self.inform_seat(seat, "Permission requests to see your hand cards are now disabled.");
                        continue;
                    }
                    "VIEW_LIMITED_DECK" | "VIEW_SIDEBOARD" => {
                        self.show_sideboard(seat);
                        continue;
                    }
                    "RESET_AUTO_SELECT_REPLACEMENT_EFFECTS" => {
                        self.seats[seat].auto_answers.clear();
                        self.inform_seat(seat, "Reset auto-selected replacement effects.");
                        continue;
                    }
                    a if self.seats[seat].settings.press(a) => {
                        // `GameImpl.setManaPaymentMode` (the engine's game shares it with this copy)
                        pool_payment(&self.game, seat, &self.seats[seat].settings);
                        continue;
                    }
                    a => {
                        let before = self.seats[seat].passing.pass_flags(&self.game, seat);
                        let game = &self.game;
                        let pass_now = self.seats[seat].passing.press(a, game, seat);
                        if pass_now {
                            if let Some(answer) = accept(self, &Call::Int(0)) {
                                self.seats[seat].open = None;
                                return Some(answer);
                            }
                        }
                        if self.seats[seat].passing.pass_flags(&self.game, seat) != before {
                            self.update_except(self.asking);
                        }
                        continue;
                    }
                },
                _ => {}
            }
            if let Some(answer) = accept(self, &call) {
                self.seats[seat].open = None;
                return Some(answer);
            }
            // an answer that doesn't fit: the question again (as Java re-asks)
            self.send_open(seat);
        }
    }

    /// `GameSessionPlayer.requestPermissionToRollbackTurn`: the other player's dialog
    fn ask_rollback(&mut self, by: Seat, to: Seat, back: u32) {
        let message = match back {
            0 => "Allow rollback to the start of the current turn?".to_string(),
            1 => "Allow rollback to the start of the previous turn?".to_string(),
            n => format!("Allow to rollback {n} turns?"),
        };
        let data = json!({"title": format!("Request by {}", self.names[by]), "message": message,
            "relatedUserId": self.players.get(by), "relatedUserName": self.names[by], "gameId": self.game_id,
            "button1Text": "Accept", "button1Action": "ADD_PERMISSION_TO_ROLLBACK_TURN",
            "button2Text": "Deny", "button2Action": "DENY_PERMISSION_TO_ROLLBACK_TURN"});
        self.send(Some(to), "USER_REQUEST_DIALOG", &self.game_id.clone(), data);
    }

    /// The game at the start of the turn so many turns ago (0: this one), when it can be gone back to
    fn rollback_state(&self, back: u32) -> Option<Game> {
        let turn = self.game.turn.saturating_sub(back);
        if self.rollback && turn > 0 {
            self.turn_starts.get(&turn).cloned()
        } else {
            None
        }
    }

    /// `GameController`'s `ROLLBACK_TURNS`, asked for by `by` (and allowed by the others): back to the start of the
    /// turn the data says, so many turns ago (0: this one); true when the game goes back
    fn roll_back(&mut self, by: Seat, back: u32) -> bool {
        let turn = self.game.turn.saturating_sub(back);
        let Some(state) = self.rollback_state(back) else {
            self.inform_seat(by, "That turn is not available for rollback.");
            return false;
        };
        // `GameImpl.rollbackTurnsExecution`
        self.inform(format!("<font color='#FF8C00'>Player request: Rolling back to start of turn {turn}</font>"));
        self.turn_starts.split_off(&(turn + 1));
        self.turn_seen = 0;
        self.hopeless_turns.fill((0, 0));
        for p in &mut self.seats {
            p.undo_point = None;
        }
        self.restart = Some(state);
        true
    }

    /// A line in one player's game log only (`Game.informPlayer`)
    fn inform_seat(&mut self, seat: Seat, line: &str) {
        let turn = format!("T{}.{}", self.game.turn, self.game.step.map(|s| s.name().to_string()).unwrap_or_default());
        let data = json!({"username": "", "message": line, "time": now_ms(), "turnInfo": turn,
               "color": "BLACK", "messageType": "GAME"});
        self.send(Some(seat), "CHATMESSAGE", &self.chat_id.clone(), data);
    }

    /// `REQUEST_PERMISSION_TO_SEE_HAND_CARDS`: asks the target player (or auto-grants if target is AI)
    fn request_hand_permission(&mut self, from: Seat, data: Option<&Value>) {
        let target_id = data.and_then(Value::as_str).unwrap_or("");
        let target =
            self.players.iter().position(|p| p == target_id).or_else(|| (0..self.seats.len()).find(|s| *s != from));
        let Some(target) = target.filter(|t| *t != from) else { return };
        if !self.seats[target].human {
            if self.no_practice.is_some() || self.humans().len() != 1 {
                let name = self.names[target].clone();
                self.inform_seat(from, &format!("You cannot ask to see {name}'s hand cards in this game."));
                return;
            }
            if !self.game.watched_hands.contains(&(from, target)) {
                self.game.watched_hands.push((from, target));
            }
            let name = self.names[target].clone();
            self.inform_seat(from, &format!("{name} granted you permission to see their hand cards."));
            self.update();
            return;
        }
        if !self.seats[target].permission_requests_allowed {
            let name = self.names[target].clone();
            self.inform_seat(from, &format!("{name} does not allow requests to see hand cards."));
            return;
        }
        self.seats[target].hand_permission_requester = Some(from);
        let req_name = self.names[from].clone();
        let data = json!({
            "title": format!("Request by {req_name}"),
            "message": format!("{req_name} asks for permission to see your hand cards. Allow?"),
            "relatedUserId": self.players.get(from),
            "relatedUserName": req_name,
            "gameId": self.game_id,
            "button1Text": "Allow",
            "button1Action": "ADD_PERMISSION_TO_SEE_HAND_CARDS",
            "button2Text": "Deny",
            "button2Action": "NONE",
        });
        self.send(Some(target), "USER_REQUEST_DIALOG", &self.game_id.clone(), data);
    }

    /// `ADD_PERMISSION_TO_SEE_HAND_CARDS`: owner grants a viewer access to see their hand
    fn grant_hand_permission(&mut self, owner: Seat, data: Option<&Value>) {
        let viewer = data
            .and_then(Value::as_str)
            .and_then(|id| self.players.iter().position(|p| p == id))
            .or_else(|| self.seats[owner].hand_permission_requester.take());
        let Some(viewer) = viewer.filter(|v| *v != owner) else { return };
        if !self.game.watched_hands.contains(&(viewer, owner)) {
            self.game.watched_hands.push((viewer, owner));
        }
        let owner_name = self.names[owner].clone();
        let viewer_name = self.names[viewer].clone();
        self.inform(format!(
            "<font color='#20B2AA'>{owner_name}</font> granted <font color='#20B2AA'>{viewer_name}</font> permission to see their hand cards."
        ));
        self.update();
    }

    /// `REVOKE_PERMISSIONS_TO_SEE_HAND_CARDS`: owner revokes all hand-view permissions
    fn revoke_hand_permissions(&mut self, owner: Seat) {
        self.game.watched_hands.retain(|(_, o)| *o != owner);
        let owner_name = self.names[owner].clone();
        self.inform(format!("<font color='#20B2AA'>{owner_name}</font> revoked permissions to see their hand cards."));
        self.update();
    }

    /// `VIEW_SIDEBOARD` / `VIEW_LIMITED_DECK`: shows the player's sideboard cards in a client dialog
    fn show_sideboard(&mut self, seat: Seat) {
        let outside = self.game.player(seat).outside.clone();
        if outside.is_empty() {
            self.inform_seat(seat, "Your sideboard is empty.");
            return;
        }
        let cards = playmat_engine::view::cards_view(&self.game, &outside);
        let cards = self.seats[seat].ids.map(&self.game, cards);
        let view = self.view(seat);
        let data = json!({
            "title": "Sideboard",
            "cards": cards,
            "gameView": self.timed(view),
        });
        self.send(Some(seat), "SHOW_CARDS", &self.game_id.clone(), data);
    }

    /// `PlayerImpl.timerTimeout`: the seat's time ran out, it loses
    fn time_out(&mut self, seat: Seat) {
        self.timed_out = Some(seat);
        self.conceded = Some(seat);
    }

    fn auto_answer(&mut self, seat: Seat, action: &str, data: Option<&Value>) {
        let answers = &mut self.seats[seat].auto_answers;
        match action {
            "REQUEST_AUTO_ANSWER_RESET_ALL" => answers.clear(),
            "REQUEST_AUTO_ANSWER_TEXT_YES" | "REQUEST_AUTO_ANSWER_TEXT_NO" => {
                if let Some(text) = data.and_then(Value::as_str) {
                    answers.retain(|(t, _)| t != text);
                    answers.push((text.to_string(), action.ends_with("YES")));
                }
            }
            _ => {}
        }
    }

    /// `HumanPlayer.setTriggerAutoOrder`: a trigger of the open question (by id) or a rule text (by name) to put first
    /// or last from now on
    fn trigger_order(&mut self, seat: Seat, action: &str, data: Option<&Value>) {
        if action == "TRIGGER_AUTO_ORDER_RESET_ALL" {
            self.seats[seat].order_first.clear();
            self.seats[seat].order_last.clear();
            return;
        }
        let Some(data) = data.and_then(Value::as_str) else { return };
        let rule = if action.starts_with("TRIGGER_AUTO_ORDER_ABILITY_") {
            let resolved = match self.seats[seat].ids.answer(&self.game, data) {
                Some(Answer::Trigger(i)) => self.open_triggers.get(i).cloned(),
                _ => None,
            };
            match resolved {
                Some(r) => {
                    self.seats[seat].trigger_rule_by_uuid.insert(data.to_string(), r.clone());
                    r
                }
                None => match self.seats[seat].trigger_rule_by_uuid.get(data).cloned() {
                    Some(r) => r,
                    None => return,
                },
            }
        } else {
            data.to_string()
        };
        let p = &mut self.seats[seat];
        p.order_first.retain(|r| *r != rule);
        p.order_last.retain(|r| *r != rule);
        if action.ends_with("_FIRST") {
            p.order_first.push(rule);
        } else {
            p.order_last.push(rule);
        }
    }

    /// The answer a call gives the open question, if it fits (the ids are the asked player's)
    fn answer_of(&self, q: &Query, call: &Call) -> Option<Answer> {
        let ids = &self.seats[self.asking.unwrap_or_else(|| self.watch_seat())].ids;
        let a = match call {
            Call::Uuid(Some(u)) => ids.answer(&self.game, u).unwrap_or(Answer::Unknown),
            // no id: a dialog's cancel or done
            Call::Uuid(None) => match q {
                Query::ChooseMode { .. } => Answer::ModeCancel,
                _ => Answer::Bool(false),
            },
            Call::Bool(b) => Answer::Bool(*b),
            Call::Int(i) => Answer::Int(*i),
            Call::Str(s) => Answer::Text(s.clone()),
            Call::ManaType(m) => Answer::ManaType(m.clone()),
            _ => return None,
        };
        q.accepts(&a).then_some(a)
    }

    /// The prelude is played: the game is live from here, with this game's timer, settings and drop of late answers;
    /// its players join it
    fn go_live(&mut self) {
        let Some(r) = self.replaying.take() else { return };
        let live = r.live;
        self.clock = Clock::new_for(live.timer, self.seats.len());
        self.drop_stale = live.drop_stale;
        self.bot_pacing = live.rules.bot_pacing;
        self.smart_concede = live.rules.smart_concede;
        self.bot_emotes = live.rules.bot_emotes;
        for (seat, s) in live.seats.iter().enumerate() {
            let p = &mut self.seats[seat];
            if s.user_data.as_ref().is_some_and(Value::is_object) {
                p.user_data = normalize_seat_user_data(s.user_data.as_ref());
            }
            if !p.human {
                continue;
            }
            // the player's settings now (the prelude played by the earlier game's)
            p.settings = Settings::parse(s.user_data.as_ref());
            p.passing = Passing::default();
            self.game.player_mut(seat).no_pool_check = !p.settings.confirm_empty_mana_pool;
            self.game.player_mut(seat).auto_target_off = p.settings.auto_target_level == 0;
            self.game.player_mut(seat).auto_target_all = p.settings.auto_target_level >= 2;
            pool_payment(&self.game, seat, &p.settings);
        }
        self.log_seen = self.game.log.as_ref().map_or(0, Vec::len);
        let turn = self.game.turn;
        self.inform(format!("The game carries on from the start of turn {turn}."));
        // Emit HOST_TURN for the resumed turn immediately so solo saves, "Try this turn again",
        // and "Play an earlier turn" always have it (#482).
        if turn > 0 && !self.game.over {
            self.turn_seen = turn;
            self.turn_line(self.game.active);
        } else {
            self.turn_seen = 0;
        }
    }

    /// `HOST_TURN`: the line to this turn's start, for Java's saves (a solo table's)
    fn turn_line(&mut self, active: Option<Seat>) {
        let Some(start) = self.line_start.clone() else { return };
        if self.replaying.is_some() {
            return;
        }
        let calls: Vec<Value> =
            self.line_calls.iter().map(|(s, c)| json!({"seat": s, "call": crate::record::call_json(c)})).collect();
        let mut line = json!({"start": start, "calls": calls, "turn": self.game.turn});
        if !self.line_ai_answers.is_empty() {
            line["aiAnswers"] = Value::Array(self.line_ai_answers.iter().map(crate::record::answer_json).collect());
        }
        let data = json!({"turn": self.game.turn, "activePlayerId": active.and_then(|s| self.players.get(s)),
            "line": line});
        self.send(None, "HOST_TURN", &self.game_id.clone(), data);
    }

    /// A practice tool for the seat's player, queued for their next priority; why not, or empty
    fn queue_practice(&mut self, seat: Seat, tool: String, card: Option<String>, amount: i32) -> String {
        if let Some(why) = &self.no_practice {
            return why.clone();
        }
        if self.ai.is_none() || self.humans().len() != 1 || !self.seats.get(seat).is_some_and(|s| s.human) {
            return "Practice tools only work in a solo game against the computer.".into();
        }
        let tool = tool.trim().to_uppercase();
        match tool.as_str() {
            "HAND" | "BATTLEFIELD" | "DRAW" if !(1..=10).contains(&amount) => {
                return "Add or draw 1 to 10 cards at a time.".into();
            }
            "HAND" | "BATTLEFIELD" | "DRAW" | "UNTAP_ALL" => {}
            "LIFE" if !(1..=999).contains(&amount) => return "Life must be 1 to 999.".into(),
            "LIFE" => {}
            _ => return format!("Unknown practice tool: {tool}"),
        }
        self.practice.push((seat, tool, card, amount));
        self.practiced = true;
        String::new()
    }

    /// `gameAdvise`: what the AI would do in the seat's place at the open question (`AdviceService.advise`)
    fn advise(&mut self, seat: Seat, skill: u32) -> Value {
        if let Some(why) = &self.no_advice {
            return advice_none(why);
        }
        if self.hints_left == Some(0) {
            return advice_none("You've used this game's hints.");
        }
        if self.ai.is_none() || self.humans().len() != 1 || !self.seats.get(seat).is_some_and(|s| s.human) {
            return advice_none("Advice only works in a solo game against the computer.");
        }
        let Some((for_seat, q)) = self.open_query.clone() else {
            return advice_none("Ask while the game waits for you to act.");
        };
        let rules = TableRules { ai_skill: Some(skill), ..TableRules::default() };
        let mut seats = vec![None; self.seats.len()];
        seats[for_seat] = rules.ai_config();
        let mut advisor = Table::new(seats);
        let began = Instant::now();
        let game = self.game.clone();
        let a = advisor.answer(&game, for_seat, &q);
        let millis = began.elapsed().as_millis() as u64;
        let ids = &self.seats[seat].ids;
        let step = |text: String, o: ObjId| json!({"text": text, "objectId": ids.object(o), "targetIds": []});
        let name = |o: ObjId| game.obj(o).name().to_string();
        let (kind, text, steps) = match (&q, &a) {
            (Query::Priority { .. }, Answer::Obj(o)) => {
                let verb = if game.obj(*o).is(CardType::Land) && game.obj(*o).zone == Zone::Hand {
                    "Play"
                } else if game.obj(*o).zone == Zone::Battlefield {
                    "Use"
                } else {
                    "Cast"
                };
                let t = format!("{verb} {}", name(*o));
                ("PLAY", t.clone(), vec![step(t, *o)])
            }
            (Query::Priority { .. }, Answer::Ability(o, _)) => {
                let t = format!("Activate {}", name(*o));
                ("PLAY", t.clone(), vec![step(t, *o)])
            }
            (Query::Priority { .. }, _) => ("PASS", "Pass: nothing worth doing now.".to_string(), vec![]),
            (Query::Attackers { .. }, Answer::Obj(o)) => {
                let t = format!("{} attacks", name(*o));
                ("ATTACK", format!("Attack with {}", name(*o)), vec![step(t, *o)])
            }
            (Query::Attackers { .. }, _) => ("NO_ATTACK", "Don't attack.".to_string(), vec![]),
            (Query::Blockers { .. }, Answer::Obj(o)) => {
                let t = format!("{} blocks", name(*o));
                ("BLOCK", format!("Block with {}", name(*o)), vec![step(t, *o)])
            }
            (Query::Blockers { .. }, _) => ("NO_BLOCK", "Don't block.".to_string(), vec![]),
            (_, Answer::Obj(o)) => {
                let t = format!("Choose {}", name(*o));
                ("PLAY", t.clone(), vec![step(t, *o)])
            }
            (_, Answer::Player(p)) => ("PLAY", format!("Choose {}", self.names[*p]), vec![]),
            (_, Answer::Bool(b)) => ("PLAY", if *b { "Answer yes." } else { "Answer no." }.to_string(), vec![]),
            _ => ("NONE", "The AI has nothing to say about this question.".to_string(), vec![]),
        };
        let step_name = game.step.map(|s| s.name().to_string()).unwrap_or_default();
        let mut advice = json!({"kind": kind, "text": text, "steps": steps, "millis": millis,
            "when": format!("Turn {}, {}", game.turn, step_name.to_lowercase()),
            "reason": "The Rust AI's pick in your place."});
        // a Career game counts its hints (`AdviceService.advise`): Java marks the game with them at its end
        if let Some(left) = self.hints_left.as_mut() {
            *left -= 1;
            self.hints_given += 1;
            advice["hintsLeft"] = json!(*left);
        }
        advice
    }

    /// `gamePuzzleExport`: snapshot the live board (`PuzzleKit.capture`) for `seat`, including the opponent's hidden
    /// hand and top three library cards for both sides.
    fn export_puzzle(
        &self,
        seat: Seat,
        name: Option<&str>,
        text: Option<&str>,
        objective: Option<&str>,
    ) -> Result<Value, String> {
        const LIBRARY_TOP: usize = 3;
        let n = self.game.players.len();
        if seat >= n {
            return Err("You are not seated in that game.".into());
        }
        if let Some(why) = &self.no_practice {
            return Err(why.clone());
        }
        if self.humans().len() != 1 || !self.seats.get(seat).is_some_and(|s| s.human) {
            return Err("Puzzle export only works in a solo game against the computer.".into());
        }
        let opp_seat = (0..n).find(|&s| s != seat && !self.game.player(s).lost).or_else(|| (0..n).find(|&s| s != seat));

        let side = |target: Option<Seat>, left: &mut Vec<String>, whose: &str| -> Value {
            let Some(s) = target else {
                return json!({
                    "life": 20,
                    "hand": [],
                    "battlefield": [],
                    "graveyard": [],
                    "library": [],
                });
            };
            let p = self.game.player(s);
            let card_names = |ids: &[ObjId]| -> Vec<String> {
                ids.iter()
                    .filter_map(|&id| {
                        let card_name = self.game.obj(id).name().trim();
                        (!card_name.is_empty()).then(|| card_name.to_string())
                    })
                    .collect()
            };
            let hand = card_names(&p.hand);
            let graveyard = card_names(&p.graveyard);
            let top = p.library.len().min(LIBRARY_TOP);
            let library = card_names(&p.library[..top]);
            let mut battlefield = Vec::new();
            for &id in self.game.battlefield.iter() {
                let o = self.game.obj(id);
                if o.controller != s {
                    continue;
                }
                let card_name = o.name().trim();
                if card_name.is_empty() {
                    continue;
                }
                if o.token {
                    left.push(format!("a {card_name} token ({whose})"));
                    continue;
                }
                if o.transformed_in_place || o.front.is_some() || o.face_down || o.flipped {
                    left.push(format!("{card_name}, transformed or face down ({whose})"));
                    continue;
                }
                if self.game.has_subtype(id, "Aura") {
                    left.push(format!("{card_name}, an aura ({whose})"));
                    continue;
                }
                if o.counters.iter().any(|(_, count)| *count > 0) {
                    left.push(format!("counters on {card_name} ({whose})"));
                }
                if o.tapped {
                    battlefield.push(format!("{card_name}|tapped"));
                } else {
                    battlefield.push(card_name.to_string());
                }
            }
            json!({
                "life": p.life,
                "hand": hand,
                "battlefield": battlefield,
                "graveyard": graveyard,
                "library": library,
            })
        };

        let mut left = Vec::new();
        let you_side = side(Some(seat), &mut left, "your");
        let opp_side = side(opp_seat, &mut left, "the opponent's");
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
        let mut fnv: u64 = 0xcbf29ce484222325;
        for b in hash_input.as_bytes() {
            fnv ^= u64::from(*b);
            fnv = fnv.wrapping_mul(0x100000001b3);
        }
        let id = format!("p-{:012x}", fnv & 0x0000_ffff_ffff_ffff);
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

    fn play(&mut self, db: &CardDb) -> Ended {
        if self.replaying.is_none() && !self.wait_joined() {
            return self.finish();
        }
        let n = self.seats.len();
        self.apply_setup_life();
        let is_puzzle = self.setup.as_ref().and_then(|s| s.puzzle.as_ref()).is_some();
        let first = if let Some(pz) = self.setup.as_ref().and_then(|s| s.puzzle.as_ref()) {
            let human = self.humans().first().copied().unwrap_or(0);
            if pz.opponent_first {
                (0..n).find(|s| *s != human).unwrap_or(human)
            } else {
                human
            }
        } else {
            let Some(f) = self.choose_starting_player() else { return self.finish() };
            f
        };
        if !is_puzzle {
            if !self.choose_companions(first) {
                return self.finish();
            }
            let hand_size = self.start_hand_size;
            let smoothed = self.mulligan_kind.eq_ignore_ascii_case("SmoothedLondon");
            for k in 0..n {
                let seat = (first + k) % n;
                if smoothed {
                    self.draw_smoothed_opening_hand(seat, hand_size);
                } else {
                    rules::draw(&mut self.game, seat, hand_size);
                }
            }
            if !self.mulligans(first) {
                return self.finish();
            }
        }
        self.drain_live_pass_actions();
        self.apply_table_emblems(db);
        self.apply_setup(db);
        for seat in 0..n {
            self.game.player_mut(seat).drawn = 0;
        }
        self.game.turn = 1;
        self.game.active = Some(first);
        self.game.priority = Some(first);
        self.game.step = Some(Step::Upkeep);
        self.update();
        self.maybe_emit_opening_hello();
        let mut game = self.game.clone();
        {
            let mut d = HostDecider { host: self };
            // the opening hands' actions (Devourer of Destiny's reveal, Gemstone Caverns), then the first turn
            if rules::opening_hand_actions(&mut game, &mut d, first) {
                d.host.drain_live_pass_actions();
                if !is_puzzle {
                    game.step = Some(Step::Untap);
                }
                game.priority = Some(first);
                rules::play_from_priority(&mut game, &mut d, 0);
            }
        }
        // an undo, a rollback or a practice tool: the engine plays on from the game it goes back to, from its
        // priority question
        while let Some(back) = self.restart.take() {
            if self.conceded.is_some() {
                break;
            }
            game = back;
            // the turn gone back to leans again
            self.leaned_turn = 0;
            self.lean_queue.clear();
            self.ai_runs = Default::default();
            let practice = std::mem::take(&mut self.practice);
            if !practice.is_empty() {
                let mut d = HostDecider { host: self };
                run_practice(&mut game, practice, db, &mut d);
            }
            self.game = game.clone();
            self.update();
            let mut d = HostDecider { host: self };
            rules::play_from_priority_question(&mut game, &mut d, 0);
        }
        self.game = game;
        self.finish()
    }

    /// `SmoothedLondonMulligan`: compares two candidate opening hands and keeps the one whose land ratio is closer to the deck's
    fn draw_smoothed_opening_hand(&mut self, seat: Seat, hand_size: usize) {
        let lib = self.game.player(seat).library.clone();
        if lib.len() < hand_size || hand_size == 0 {
            rules::draw(&mut self.game, seat, hand_size);
            return;
        }
        let total_lands = lib.iter().filter(|id| self.game.obj(**id).is(CardType::Land)).count() as f64;
        let target_lands = (total_lands / lib.len() as f64) * hand_size as f64;
        let mut alt = lib.clone();
        self.game.rng.shuffle(&mut alt);
        let lands_in = |deck: &[ObjId]| {
            deck.iter().take(hand_size).filter(|id| self.game.obj(**id).is(CardType::Land)).count() as f64
        };
        let d1 = (lands_in(&lib) - target_lands).abs();
        let d2 = (lands_in(&alt) - target_lands).abs();
        if d2 < d1 {
            self.game.player_mut(seat).library = alt;
        }
        rules::draw(&mut self.game, seat, hand_size);
    }

    /// Table-level emblems (`MatchOptions.perPlayerEmblemCards` / `globalEmblemCards`)
    fn apply_table_emblems(&mut self, db: &CardDb) {
        for name in &self.per_player_emblems {
            if let Some(card) = db.get(name) {
                for seat in 0..self.seats.len() {
                    playmat_engine::career::emblem_of_card(&mut self.game, seat, &card);
                }
            }
        }
        for name in &self.global_emblems {
            if let Some(card) = db.get(name) {
                playmat_engine::career::emblem_of_card(&mut self.game, 0, &card);
            }
        }
    }

    /// A Career table's edges, puzzle/trial position, Horde, Archenemy, or Two-Headed Giant setup (`CareerSetup.apply`)
    /// Applies Career setup starting life overrides/bonuses before starting-player selection and mulligans so
    /// Raid Boss life totals (e.g. 120 life) display correctly immediately on game start.
    fn apply_setup_life(&mut self) {
        if self.setup_life_applied {
            return;
        }
        let Some(setup) = self.setup.as_ref() else { return };
        if setup.puzzle.is_some() {
            return;
        }
        let human = self.humans().first().copied().unwrap_or(0);
        for seat in 0..self.seats.len() {
            let edge = if seat == human { &setup.you } else { &setup.opponent };
            let Some(edge) = edge else { continue };
            if let Some(life) = edge.life {
                self.game.player_mut(seat).life = life;
            }
            if edge.life_bonus != 0 {
                let p = self.game.player_mut(seat);
                p.life = (p.life + edge.life_bonus).max(1);
            }
        }
        self.setup_life_applied = true;
    }

    fn apply_setup(&mut self, db: &CardDb) {
        let Some(setup) = self.setup.clone() else { return };
        let human = self.humans().first().copied().unwrap_or(0);
        let mut game = self.game.clone();
        if setup.pod {
            game.ends_when_humans_out = true;
        }
        if let Some(pz) = &setup.puzzle {
            let opp = (0..self.seats.len()).find(|s| *s != human).unwrap_or(1.min(self.seats.len() - 1));
            let spec = pz.engine(db);
            let mut d = HostDecider { host: self };
            playmat_engine::career::apply_puzzle(&mut game, &mut d, human, opp, &spec);
        } else {
            // in the game's player order, as Java's loop over the players
            for seat in 0..self.seats.len() {
                let edge = if seat == human { &setup.you } else { &setup.opponent };
                let Some(edge) = edge else { continue };
                let life_applied = self.setup_life_applied;
                let mut d = HostDecider { host: self };
                let mut eng = edge.engine(db);
                if life_applied {
                    eng.life = None;
                    eng.life_bonus = 0;
                }
                playmat_engine::career::edge(&mut game, &mut d, seat, &eng);
                let twists: Vec<_> = edge.timed.iter().filter_map(|t| t.engine(db, Some(human), seat)).collect();
                playmat_engine::career::twists_emblem(&mut game, seat, &twists);
            }
        }
        if let Some(horde) = &setup.horde {
            let spec = horde.engine();
            for seat in 0..self.seats.len() {
                if seat != human {
                    playmat_engine::career::apply_horde(&mut game, human, seat, &spec);
                }
            }
        }
        if let Some(ae) = &setup.archenemy {
            let spec = ae.engine(db);
            playmat_engine::career::apply_archenemy(&mut game, human, &spec);
        }
        if let Some(thg) = &setup.thg {
            let spec = thg.engine();
            playmat_engine::career::apply_thg(&mut game, human, &self.names, &spec);
        }
        self.game = game;
        self.log();
    }

    /// Answers an AI query while enforcing the live thinking wall-clock caps (per turn and per consecutive stretch).
    fn ai_answer(&mut self, game: &Game, seat: Seat, q: &Query) -> Answer {
        if !self.drop_stale {
            self.table.turn_deadline = None;
            return self.table.answer(game, seat, q);
        }
        if let Query::Priority { playable } = q {
            if self.ai_runs.passes(game, seat, playable) {
                let pass = Answer::Bool(false);
                self.table.record(game, q, &pass);
                return pass;
            }
        }
        // the players see the board it thinks about
        if self.update_due {
            self.game = game.clone();
            self.update();
        }
        let now = Instant::now();
        let stretch_start = *self.ai_stretch_started.get_or_insert(now);
        let turn_start = match self.ai_turn_started {
            Some((t, started)) if t == game.turn => started,
            _ => {
                self.ai_turn_started = Some((game.turn, now));
                now
            }
        };
        let stretch_dl = stretch_start + Duration::from_millis(live_ai_max_stretch_ms());
        let turn_dl = turn_start + Duration::from_millis(live_ai_max_turn_ms(self.seats.len()));
        let deadline = stretch_dl.min(turn_dl);
        self.table.turn_deadline = Some(deadline);
        let ans =
            if now >= deadline { self.table.answer_quick(game, seat, q) } else { self.table.answer(game, seat, q) };
        if let (Query::Priority { playable }, Answer::Bool(false)) = (q, &ans) {
            self.ai_runs.arm(game, seat, playable);
        }
        if self.ai_last_update.is_none_or(|t| t.elapsed() >= Duration::from_secs(2)) {
            self.ai_last_update = Some(Instant::now());
            self.game = game.clone();
            self.update();
        }
        ans
    }

    /// The game's end: who won, `GAME_OVER`
    fn finish(&mut self) -> Ended {
        // a game that ended in its prelude (the saved game was over): its players see the end
        if self.replaying.is_some() {
            self.go_live();
        }
        // the last hits of a run that ended the game, before the board that ends it
        if self.update_due {
            self.update();
        }
        let summary = self.summary();
        self.log();
        let n = self.seats.len();
        let horde_info = self.horde_turns_survived();
        let first_human = self.humans().into_iter().next();
        let mut challenge_won = false;
        let mut player_died = false;
        let (winner, reason) = if let Some(loser) = self.conceded {
            self.inform(format!("<font color='#20B2AA'>{}</font> has conceded.", self.names[loser]));
            let other = (0..n).find(|s| *s != loser && !self.game.player(*s).lost);
            if self.timed_out == Some(loser) {
                let line = format!(
                    "<font color='#20B2AA'>{}</font> has run out of time, losing the match.",
                    self.names[loser]
                );
                self.inform(line);
                (other, "timed out".to_string())
            } else {
                (other, if self.quit { "quit" } else { "conceded" }.to_string())
            }
        } else if self.game.over {
            let alive: Vec<Seat> = (0..n).filter(|s| !self.game.player(*s).lost).collect();
            let mut winner = if alive.len() == 1 {
                Some(alive[0])
            } else if !self.game.ally_teams.is_empty() && !alive.is_empty() {
                let first_team = self.game.ally_teams.get(alive[0]);
                if alive.iter().all(|s| self.game.ally_teams.get(*s) == first_team) {
                    Some(alive[0])
                } else {
                    None
                }
            } else {
                None
            };
            // GH #712: when the Horde survival goal is met (e.g. in Endless mode or dying after surviving
            // N Horde turns), mark the challenge as won by the human seat even if the player later died.
            if let (Some((survived, goal)), Some(human)) = (horde_info, first_human) {
                player_died = self.game.player(human).lost;
                if goal > 0 && survived >= goal {
                    challenge_won = true;
                    winner = Some(human);
                }
            }
            (winner, "over".to_string())
        } else {
            (None, "stopped".to_string())
        };
        let message = if challenge_won && player_died {
            let survived = horde_info.map(|(s, _)| s).unwrap_or(0);
            format!("Challenge Victory: survived {survived} of the horde's turns")
        } else {
            match winner {
                Some(w) => format!("Player {} is the winner", self.names[w]),
                None => "Game is a draw".to_string(),
            }
        };
        if self.conceded.is_none() && self.game.over {
            self.maybe_emit_finish_gg();
        }
        self.over(winner, &message);
        let now = Instant::now();
        self.clock.pause(now);
        let time_left: Vec<Option<u32>> = (0..n).map(|s| self.clock.left_secs(s, now)).collect();
        let mut summary = summary;
        if horde_info.is_some() {
            summary["challengeWon"] = json!(challenge_won);
            summary["playerDied"] = json!(player_died);
        }
        // the replay is complete: Java lists it
        summary["replayEvents"] = json!(self.replay.as_mut().map(|r| r.finish()).unwrap_or(0));
        // publicly revealed cards of human seats (battlefield, graveyard, exile, stack) for Bo3 AI sideboarding
        let mut revealed: Vec<String> = Vec::new();
        for seat in self.humans() {
            for o in self.game.objs.iter() {
                if o.owner == seat
                    && matches!(
                        o.zone,
                        playmat_engine::state::Zone::Battlefield
                            | playmat_engine::state::Zone::Graveyard
                            | playmat_engine::state::Zone::Exile
                            | playmat_engine::state::Zone::Stack
                    )
                    && !revealed.contains(&o.def.name)
                {
                    revealed.push(o.def.name.clone());
                }
            }
        }
        if !revealed.is_empty() {
            summary["revealedHumanCards"] = json!(revealed);
        }
        Ended { winner, turns: self.game.turn, reason, time_left, summary }
    }

    fn horde_turns_survived(&self) -> Option<(u32, u32)> {
        let horde = self.setup.as_ref()?.horde.as_ref()?;
        let human = self.humans().into_iter().next().unwrap_or(0);
        let horde_seat = (0..self.seats.len()).find(|&s| s != human)?;
        Some((self.game.horde_turns_survived(horde_seat), horde.goal_survive()))
    }

    /// The end's `summary` (`Ended`), each human's tally counted from the game's whole history
    fn summary(&mut self) -> Value {
        let mut tallies = serde_json::Map::new();
        let mut first = Value::Null;
        for seat in self.humans() {
            let mut tally = crate::tally::Tally::new(seat, self.game.starting_life);
            tally.watch(&self.game, self.game.events.as_deref().unwrap_or_default());
            let report = tally.report(&self.game);
            if first.is_null() {
                first = report.clone();
            }
            tallies.insert(self.players[seat].clone(), report);
        }
        let players: Vec<Value> = (0..self.seats.len())
            .map(|s| {
                let p = self.game.player(s);
                let poison: i32 = p.counters.iter().filter(|(n, _)| n == "poison").map(|(_, k)| *k).sum();
                json!({"life": p.life, "poison": poison})
            })
            .collect();
        let mut summary = json!({"players": players, "tally": first, "tallies": tallies});
        if self.practiced {
            summary["taint"] = json!("practice tools were used");
        }
        if self.hints_given > 0 {
            summary["hints"] = json!(self.hints_given);
        }
        if let Some((horde_turns, horde_goal)) = self.horde_turns_survived() {
            summary["hordeTurns"] = json!(horde_turns);
            summary["hordeGoal"] = json!(horde_goal);
        }
        summary
    }

    fn over(&mut self, _winner: Option<Seat>, message: &str) {
        for seat in self.humans() {
            self.seats[seat].ids.clear();
            let view = self.view(seat);
            self.seats[seat].last_view = Some(view.clone());
            let view = self.timed(view);
            self.send(Some(seat), "GAME_OVER", &self.game_id.clone(), json!({"gameView": view, "message": message}));
        }
        self.replay_frame();
    }

    /// `GameImpl.init`: the table's chooser (a match's last loser), else a random player, chooses who goes first; the
    /// AI always starts itself
    fn choose_starting_player(&mut self) -> Option<Seat> {
        let n = self.seats.len();
        let choosing = match self.chooser {
            Some(seat) if seat < n => seat,
            _ => self.game.rng.next_int_bound(n as i32) as Seat,
        };
        if !self.seats[choosing].human {
            let line =
                format!("<font color='#20B2AA'>{}</font> chooses that they take the first turn", self.names[choosing]);
            self.inform(line);
            return Some(choosing);
        }
        let prompt = prompts::starting_player(n);
        let all_players: Vec<Seat> = (0..n).collect();
        let a = self.ask(choosing, prompt, &|h, c| match h
            .answer_of(&Query::Target { players: all_players.clone(), objs: vec![], required: true }, c)
        {
            Some(Answer::Player(p)) => Some(Answer::Player(p)),
            _ => None,
        })?;
        let Answer::Player(first) = a else { return None };
        let line = if first == choosing {
            format!("<font color='#20B2AA'>{}</font> chooses that they take the first turn", self.names[first])
        } else {
            format!(
                "<font color='#20B2AA'>{}</font> chooses that <font color='#20B2AA'>{}</font> takes the first turn",
                self.names[choosing], self.names[first]
            )
        };
        self.inform(line);
        Some(first)
    }

    /// Pre-game Companion reveal (CR 103.2b): each player with a companion card in their sideboard may reveal one.
    fn choose_companions(&mut self, first: Seat) -> bool {
        let n = self.seats.len();
        for k in 0..n {
            let seat = (first + k) % n;
            let candidates: Vec<ObjId> = self
                .game
                .player(seat)
                .outside
                .iter()
                .copied()
                .filter(|id| {
                    self.game
                        .obj(*id)
                        .def
                        .abilities
                        .iter()
                        .any(|a| matches!(a, playmat_engine::card::AbilityDef::CompanionAbility))
                })
                .collect();
            for cid in candidates {
                let cname = self.game.obj(cid).def.name.clone();
                let reveal = if self.seats[seat].human {
                    let q = Query::YesNo { message: format!("Reveal {cname} as your companion?") };
                    let prompt = prompts::prompt(&self.game, seat, &q);
                    match self.ask(seat, prompt, &|_, c| match c {
                        Call::Bool(b) => Some(Answer::Bool(*b)),
                        _ => None,
                    }) {
                        Some(Answer::Bool(b)) => b,
                        _ => return false,
                    }
                } else {
                    true
                };
                if reveal {
                    self.game.player_mut(seat).companion = Some(cid);
                    let pname = self.names[seat].clone();
                    self.inform(format!("<font color='#20B2AA'>{pname}</font> reveals {cname} as their companion"));
                    break;
                }
            }
        }
        true
    }

    /// Mulligans (London, SmoothedLondon, Vancouver, Paris, CanadianHighlander), starting player first; false when a player left
    fn mulligans(&mut self, first: Seat) -> bool {
        let n = self.seats.len();
        let hand_size = self.start_hand_size;
        let kind = self.mulligan_kind.clone();
        let is_london = kind.eq_ignore_ascii_case("London") || kind.eq_ignore_ascii_case("SmoothedLondon");
        let is_vancouver = kind.eq_ignore_ascii_case("Vancouver");
        let mut kept = vec![false; n];
        let mut taken = vec![0usize; n];
        // `LondonMulligan` / `CanadianHighlander`: the first free ones keep the hand's size
        let free = self.free_mulligans as usize + usize::from(kind.eq_ignore_ascii_case("CanadianHighlander"));
        let size_after = |taken: usize| hand_size.saturating_sub(taken.saturating_sub(free));
        while !kept.iter().all(|&k| k) {
            let mut going = Vec::new();
            for offset in 0..n {
                let seat = (first + offset) % n;
                if kept[seat] {
                    continue;
                }
                let size = size_after(taken[seat] + 1);
                let wants = if size_after(taken[seat]) == 0 {
                    false
                } else if self.seats[seat].human {
                    match self.ask(seat, prompts::mulligan(size), &|_, c| match c {
                        Call::Bool(b) => Some(Answer::Bool(*b)),
                        _ => None,
                    }) {
                        Some(Answer::Bool(b)) => b,
                        _ => return false,
                    }
                } else {
                    let started = Instant::now();
                    let wants = playmat_ai::mulligan::wants(
                        &self.game,
                        seat,
                        taken[seat].saturating_sub(free),
                        self.table.ai.get(seat).and_then(|c| c.as_ref()),
                    );
                    self.pace_bot(BotThinkTier::Complex, seat, started.elapsed());
                    wants
                };
                let name = self.names[seat].clone();
                if wants {
                    self.inform(format!("<font color='#20B2AA'>{name}</font> decides to take mulligan"));
                    going.push(seat);
                } else {
                    self.inform(format!("<font color='#20B2AA'>{name}</font> keeps hand"));
                    kept[seat] = true;
                }
            }
            for seat in going {
                taken[seat] += 1;
                let size = size_after(taken[seat]);
                let for_free = taken[seat] <= free;
                let hand = std::mem::take(&mut self.game.player_mut(seat).hand);
                for id in &hand {
                    self.game.obj_mut(*id).zone = Zone::Library;
                }
                let mut library = std::mem::take(&mut self.game.player_mut(seat).library);
                library.extend(hand);
                self.game.rng.shuffle(&mut library);
                self.game.player_mut(seat).library = library;
                let draw_count = if is_london { hand_size } else { size };
                rules::draw(&mut self.game, seat, draw_count);
                let name = self.names[seat].clone();
                if for_free {
                    self.inform(format!("<font color='#20B2AA'>{name}</font> mulligans for free."));
                } else {
                    let cards = if size == 1 { "card" } else { "cards" };
                    self.inform(format!("<font color='#20B2AA'>{name}</font> mulligans down to {size} {cards}"));
                }
                // London mulligan: put cards over the new size on the bottom, one at a time
                while is_london && self.game.player(seat).hand.len() > size {
                    let more = self.game.player(seat).hand.len() - size;
                    let card = if self.seats[seat].human {
                        let prompt = prompts::mulligan_bottom(&self.game, seat, more);
                        let hand = self.game.player(seat).hand.clone();
                        match self.ask(seat, prompt, &|h, c| match h
                            .answer_of(&Query::Cards { objs: hand.clone(), required: true }, c)
                        {
                            Some(Answer::Obj(o)) if hand.contains(&o) => Some(Answer::Obj(o)),
                            _ => None,
                        }) {
                            Some(Answer::Obj(o)) => o,
                            _ => return false,
                        }
                    } else {
                        let started = Instant::now();
                        let card = playmat_ai::mulligan::bottom(
                            &self.game,
                            seat,
                            self.table.ai.get(seat).and_then(|c| c.as_ref()),
                        );
                        self.pace_bot(BotThinkTier::RoutinePlay, seat, started.elapsed());
                        card
                    };
                    let p = self.game.player_mut(seat);
                    p.hand.retain(|x| *x != card);
                    p.library.push(card);
                    self.game.obj_mut(card).zone = Zone::Library;
                }
                self.update();
            }
        }
        // Vancouver mulligan: each player who kept fewer than starting hand size scries 1
        if is_vancouver {
            for offset in 0..n {
                let seat = (first + offset) % n;
                if self.game.player(seat).hand.len() < hand_size {
                    if let Some(&top) = self.game.player(seat).library.first() {
                        let card_name = self.game.obj(top).def.name.clone();
                        let put_bottom = if self.seats[seat].human {
                            let q = Query::YesNo {
                                message: format!("Scry 1: Put {card_name} on the bottom of your library?"),
                            };
                            let prompt = prompts::prompt(&self.game, seat, &q);
                            match self.ask(seat, prompt, &|_, c| match c {
                                Call::Bool(b) => Some(Answer::Bool(*b)),
                                _ => None,
                            }) {
                                Some(Answer::Bool(b)) => b,
                                _ => return false,
                            }
                        } else {
                            false
                        };
                        if put_bottom {
                            let lib = &mut self.game.player_mut(seat).library;
                            let c = lib.remove(0);
                            lib.push(c);
                        }
                    }
                }
            }
        }
        true
    }

    /// Adaptive human-like think-time delay for live AI seats, subtracting actual compute time so slow searches
    /// never double-wait. Instantaneous when `bot_pacing == BotPacing::Off` or during prelude replay.
    fn pace_bot(&mut self, tier: BotThinkTier, seat: Seat, elapsed: Duration) {
        if self.replaying.is_some() || self.bot_pacing == BotPacing::Off {
            return;
        }
        self.bot_decisions = self.bot_decisions.wrapping_add(1);
        let jitter_seed = (self.lean_seed as u64)
            ^ ((self.game.turn as u64) << 32)
            ^ ((seat as u64) << 24)
            ^ self.bot_decisions.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let rem = pacing_delay(self.bot_pacing, tier, jitter_seed, elapsed);
        if !rem.is_zero() {
            std::thread::sleep(rem);
        }
    }

    /// Emits a table talk emote (`CHATMESSAGE` with `messageType: "TALK"`) from an AI seat.
    fn emit_bot_emote(&mut self, seat: Seat, phrase: &str) {
        if !self.bot_emotes || self.replaying.is_some() || self.seats.get(seat).is_none_or(|p| p.human) {
            return;
        }
        let turn = format!("T{}.{}", self.game.turn, self.game.step.map(|s| s.name().to_string()).unwrap_or_default());
        let data = json!({
            "username": self.names[seat],
            "message": phrase,
            "time": now_ms(),
            "turnInfo": turn,
            "color": "BLUE",
            "messageType": "TALK",
        });
        if let Some(r) = self.replay.as_mut() {
            r.log(&data);
        }
        self.send(None, "CHATMESSAGE", &self.chat_id.clone(), data);
    }

    /// Rare opening "Hello" (~20% of games, at most one AI seat per game).
    fn maybe_emit_opening_hello(&mut self) {
        if !self.bot_emotes || self.replaying.is_some() {
            return;
        }
        for seat in 0..self.seats.len() {
            if self.seats[seat].human {
                continue;
            }
            if bot_emote_roll(self.lean_seed, seat, 0x4845_4C4C) < 20 {
                self.emit_bot_emote(seat, "Hello");
                break;
            }
        }
    }

    /// Rare "Good game" (~35% chance, at most once per AI seat) on smart concession or lethal finish.
    fn maybe_emit_bot_gg(&mut self, seat: Seat) -> bool {
        if !self.bot_emotes
            || self.replaying.is_some()
            || self.seats.get(seat).is_none_or(|p| p.human)
            || self.bot_gg_sent.get(seat).copied().unwrap_or(true)
        {
            return false;
        }
        self.bot_gg_sent[seat] = true;
        if bot_emote_roll(self.lean_seed, seat, 0x4747_4747) < 35 {
            self.emit_bot_emote(seat, "Good game");
            return true;
        }
        false
    }

    /// Emits at most one rare "Good game" (~35%) from an AI seat when a game ends naturally by lethal.
    fn maybe_emit_finish_gg(&mut self) {
        if !self.bot_emotes || self.replaying.is_some() {
            return;
        }
        for seat in 0..self.seats.len() {
            if self.seats[seat].human || self.bot_gg_sent.get(seat).copied().unwrap_or(true) {
                continue;
            }
            if self.maybe_emit_bot_gg(seat) {
                break;
            }
        }
    }

    /// Checks conservative deterministic 1v1 hopelessness for `seat` once per turn (after draw on bot's own turn).
    /// Returns `true` when hopelessness has persisted for 2 consecutive turns and the bot should concede cleanly.
    fn check_smart_concede(&mut self, game: &Game, seat: Seat) -> bool {
        if !self.smart_concede || self.replaying.is_some() || game.players.len() != 2 {
            return false;
        }
        if self.setup.as_ref().is_some_and(|s| s.puzzle.is_some() || s.horde.is_some() || s.archenemy.is_some()) {
            return false;
        }
        // Never check before the bot draws for its own turn
        if game.active == Some(seat) && matches!(game.step, Some(Step::Untap | Step::Upkeep | Step::Draw)) {
            return false;
        }
        let Some((last_turn, streak)) = self.hopeless_turns.get(seat).copied() else {
            return false;
        };
        if last_turn == game.turn {
            return false;
        }
        if is_hopeless_1v1(game, seat) {
            let next_streak = if last_turn + 1 == game.turn { streak + 1 } else { 1 };
            self.hopeless_turns[seat] = (game.turn, next_streak);
            next_streak >= 2
        } else {
            self.hopeless_turns[seat] = (game.turn, 0);
            false
        }
    }
}

/// A call with one game's player ids for another's (a line's calls, played in a later game)
fn rename(call: &Call, from: &[String], to: &[String]) -> Call {
    match call {
        Call::Uuid(Some(u)) => match from.iter().position(|p| p == u) {
            Some(seat) => Call::Uuid(to.get(seat).cloned().or(Some(u.clone()))),
            None => call.clone(),
        },
        c => c.clone(),
    }
}

/// Runs practice tools on the game (`PracticeTools.action`), each announced in the log
fn run_practice(game: &mut Game, tools: Vec<(Seat, String, Option<String>, i32)>, db: &CardDb, d: &mut dyn Decider) {
    for (seat, tool, card, amount) in tools {
        let who = playmat_engine::log::player(seat);
        let n = amount.max(0) as usize;
        let line = match tool.as_str() {
            "HAND" | "BATTLEFIELD" => match card.as_deref().and_then(|c| db.get(c.trim())) {
                None => format!("Practice: the Rust engine has no card named {}.", card.unwrap_or_default()),
                Some(def) => {
                    let name = def.name.clone();
                    for _ in 0..n {
                        if tool == "HAND" {
                            let id = game.create_obj(def.clone(), seat, Zone::Hand);
                            game.player_mut(seat).hand.push(id);
                        } else {
                            let id = game.create_obj(def.clone(), seat, Zone::Exile);
                            rules::put_onto_battlefield(game, d, id, seat);
                        }
                    }
                    let to = if tool == "HAND" { "into their hand" } else { "onto the battlefield" };
                    format!("Practice: {who} puts {amount} {name} {to}.")
                }
            },
            "DRAW" => {
                rules::draw(game, seat, n);
                format!("Practice: {who} draws {amount} {}.", if amount == 1 { "card" } else { "cards" })
            }
            "UNTAP_ALL" => {
                let mine: Vec<ObjId> =
                    game.battlefield.iter().copied().filter(|id| game.obj(*id).controller == seat).collect();
                for id in mine {
                    game.obj_mut(id).tapped = false;
                }
                format!("Practice: {who} untaps everything they control.")
            }
            "LIFE" => {
                game.player_mut(seat).life = amount;
                format!("Practice: {who} sets their life to {amount}.")
            }
            _ => continue,
        };
        if let Some(l) = game.log.as_mut() {
            l.push(line);
        }
    }
}

/// A Career opponent's personality on its attack (`ComputerPlayer6.applyPersonality`), once the AI is done
/// choosing attackers: aggression sends creatures that would only trade, risk ones that could die for nothing, and
/// patience keeps the weakest back while the defender can hit back. What to click: creatures to add, attackers to
/// take back.
fn lean(game: &Game, seat: Seat, creatures: &[ObjId], p: Personality, rng: &mut JavaRandom) -> Vec<ObjId> {
    let opp = game.opponent(seat);
    let power = |id: ObjId| game.power_toughness(id).0;
    let creature = |id: &ObjId| game.has_type(*id, CardType::Creature);
    let blockers: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|b| game.obj(*b).controller == opp && !game.obj(*b).tapped && creature(b))
        .collect();
    // every blocker that could kill the attacker dies to it too
    let trades = |a: ObjId| {
        let (ap, at) = game.power_toughness(a);
        blockers.iter().all(|b| {
            let (bp, bt) = game.power_toughness(*b);
            !(bp >= at && ap < bt)
        })
    };
    let mut attacking: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|a| game.obj(*a).controller == seat && game.obj(*a).attacking.is_some())
        .collect();
    let mut moves = Vec::new();
    for &c in creatures {
        if attacking.contains(&c) || power(c) <= 0 {
            continue;
        }
        let chance = if trades(c) { p.aggression } else { p.risk / 2 };
        if chance > 0 && rng.next_int_bound(100) < chance {
            moves.push(c);
            attacking.push(c);
        }
    }
    let hold = p.patience / 40;
    let pressure = game.battlefield.iter().any(|o| game.obj(*o).controller == opp && creature(o) && power(*o) > 0);
    if hold > 0 && pressure && attacking.len() > 1 {
        attacking.sort_by_key(|a| power(*a));
        for _ in 0..hold {
            if attacking.len() <= 1 {
                break;
            }
            let weakest = attacking.remove(0);
            if moves.contains(&weakest) {
                moves.retain(|m| *m != weakest);
            } else if !game.must_attack(weakest) {
                moves.push(weakest);
            }
        }
    }
    moves
}

/// Java's `Advice.none`
fn advice_none(why: &str) -> Value {
    json!({"kind": "NONE", "text": why, "steps": []})
}

/// The engine's decider: the AI's seat to the Rust AI, the humans' to their clients
struct HostDecider<'a> {
    host: &'a mut Host,
}

impl Decider for HostDecider<'_> {
    fn answer(&mut self, game: &Game, seat: Seat, q: &Query) -> Answer {
        let h = &mut *self.host;
        if h.conceded.is_some() || h.restart.is_some() {
            return Answer::Stop;
        }
        if let Query::Priority { .. } = q {
            // a prelude played to its turn: the game goes live at that turn's first priority
            let at_turn = h.replaying.as_ref().is_some_and(|r| r.calls.is_empty() && game.turn >= r.turn);
            if at_turn {
                h.game = game.clone();
                h.go_live();
                if !h.wait_joined() {
                    return Answer::Stop;
                }
            }
            // each turn's first priority, for a rollback (`GameImpl.saveRollBackGameState`, the last four turns)
            if h.rollback && !h.turn_starts.contains_key(&game.turn) {
                h.turn_starts.insert(game.turn, game.clone());
                while h.turn_starts.len() > 5 {
                    h.turn_starts.pop_first();
                }
            }
            // a new turn's start (a turn rolled back to starts again): the line to it, for a save
            if h.replaying.is_none() && game.turn != h.turn_seen {
                h.turn_seen = game.turn;
                h.game = game.clone();
                h.turn_line(game.active);
            }
        }
        // who answers: the player whose turn another controls (Emrakul, the Promised End; Mindslaver) is answered by
        // that one, as Java's `GameController.perform` sends the controlled player's questions to the controller
        let me = game.turn_controller(seat);
        let replay_ai = |h: &mut Host| -> Option<Answer> {
            let r = h.replaying.as_mut()?;
            let a = r.ai_answers.pop_front()?;
            if q.accepts(&a) {
                h.table.record(game, q, &a);
                if h.line_start.is_some() {
                    h.line_ai_answers.push(a.clone());
                }
                Some(a)
            } else {
                r.ai_answers.clear();
                None
            }
        };
        let record_ai = |h: &mut Host, a: &Answer| {
            if h.line_start.is_some() {
                h.line_ai_answers.push(a.clone());
            }
        };
        if me != seat && !h.seats[me].human {
            // the AI controlling a person's turn has them do nothing they needn't; what they must answer, the quick
            // policy answers
            if let Query::Priority { .. } = q {
                let started = Instant::now();
                let a = Answer::Bool(false);
                let tier = classify_bot_think_tier(game, seat, q, &a);
                h.pace_bot(tier, me, started.elapsed());
                return a;
            }
            if let Some(a) = replay_ai(h) {
                return a;
            }
            let started = Instant::now();
            let a = h.ai_answer(game, seat, q);
            record_ai(h, &a);
            let tier = classify_bot_think_tier(game, seat, q, &a);
            h.pace_bot(tier, me, started.elapsed());
            return a;
        }
        if me == seat && !h.seats[seat].human {
            if let Some(a) = replay_ai(h) {
                return a;
            }
            if matches!(q, Query::Priority { .. }) && h.check_smart_concede(game, seat) {
                h.game = game.clone();
                h.maybe_emit_bot_gg(seat);
                h.conceded = Some(seat);
                return Answer::Stop;
            }
            // a Career opponent's personality: after the AI's own attackers, the ones its leanings add or hold back
            if let Query::Attackers { creatures } = q {
                // what's left of another turn's (the engine stopped asking) isn't this one's
                if h.leaned_turn != game.turn {
                    h.lean_queue.clear();
                }
                if let Some(next) = h.lean_queue.pop_front() {
                    h.table.record(game, q, &next);
                    record_ai(h, &next);
                    h.pace_bot(BotThinkTier::RoutinePlay, seat, Duration::ZERO);
                    return next;
                }
                let started = Instant::now();
                let a = h.ai_answer(game, seat, q);
                let elapsed = started.elapsed();
                let personality = h.setup.as_ref().and_then(|s| s.personality);
                let chosen = if let (Some(p), true) =
                    (personality, !matches!(a, Answer::Obj(_) | Answer::Stop) && h.leaned_turn != game.turn)
                {
                    h.leaned_turn = game.turn;
                    // the turn's own dice: the same after an undo, a rollback or a carried-on game's prelude
                    let mut dice = JavaRandom::new(h.lean_seed ^ ((game.turn as i64) << 24) ^ 0x5ca1_ab1e);
                    let moves = lean(game, seat, creatures, p, &mut dice);
                    if !moves.is_empty() {
                        h.table.take_back();
                        h.lean_queue.extend(moves.into_iter().map(Answer::Obj));
                        h.lean_queue.push_back(a);
                        let next = h.lean_queue.pop_front().unwrap();
                        h.table.record(game, q, &next);
                        next
                    } else {
                        a
                    }
                } else {
                    a
                };
                record_ai(h, &chosen);
                let tier = classify_bot_think_tier(game, seat, q, &chosen);
                h.pace_bot(tier, seat, elapsed);
                return chosen;
            }
            // the AI's clock runs while it thinks at priority (`ComputerPlayer7.priority`)
            if !matches!(q, Query::Priority { .. }) || !h.clock.on() {
                let started = Instant::now();
                let a = h.ai_answer(game, seat, q);
                record_ai(h, &a);
                let tier = classify_bot_think_tier(game, seat, q, &a);
                h.pace_bot(tier, seat, started.elapsed());
                return a;
            }
            let started = Instant::now();
            h.clock.resume(seat, started);
            let a = h.ai_answer(game, seat, q);
            let now = Instant::now();
            h.clock.pause(now);
            if h.clock.expired(seat, now) {
                h.time_out(seat);
                return Answer::Stop;
            }
            record_ai(h, &a);
            let tier = classify_bot_think_tier(game, seat, q, &a);
            h.pace_bot(tier, seat, now.saturating_duration_since(started));
            return a;
        }
        // a question with nothing to choose (`settle_owed`: which of several replacement effects applies first, when
        // they all do the same): the answer changes nothing, so the player isn't shown an empty dialog
        if is_owed_choice(q) {
            let a = Answer::Bool(false);
            h.table.record(game, q, &a);
            return a;
        }
        // `CrewCost` / `SaddleCost` (`TargetImpl.choose`): after Done with creatures chosen, Java's target loop asks
        // one more round for the replay log; confirm it here so the human only clicks Done once
        if matches!(q, Query::Cards { .. }) && game.crewing.as_ref().is_some_and(|c| c.confirmed) {
            let a = Answer::Bool(false);
            h.table.record(game, q, &a);
            return a;
        }
        // a human is now being asked: reset the consecutive AI thinking stretch timer
        h.ai_stretch_started = None;
        h.ai_last_update = None;
        h.drain_live_pass_actions();
        // the host's game is the engine's game while it asks
        h.game = game.clone();
        if let Query::Priority { .. } = q {
            h.settle_settings();
            // a practice tool waits for the player's priority: the game plays on from it
            if !h.practice.is_empty() && h.replaying.is_none() {
                h.restart = Some(game.clone());
                return Answer::Stop;
            }
            // `HumanPlayer.priority`: a spell just cast (an ability just activated) passes at once when the player's
            // settings say so, unless they held priority for it
            if let Some((obj, before)) = h.seats[me].just_played.take() {
                let item = game.stack.iter().skip(before).find(|i| i.card == obj && i.controller == seat);
                let settings = &h.seats[me].settings;
                let pass = match item {
                    Some(i) if i.ability.is_none() && i.delayed.is_none() => settings.pass_after_cast,
                    Some(_) => settings.pass_after_activation,
                    None => false,
                };
                if pass && !h.seats[me].passing.holding {
                    h.seats[me].passing.holding = false;
                    h.table.record(game, q, &Answer::Bool(false));
                    return Answer::Bool(false);
                }
            }
            // held for one action: the next priority asks again
            h.seats[me].passing.holding = false;
            let p = &mut h.seats[me];
            if p.passing.passes(game, seat, &p.settings) {
                h.table.record(game, q, &Answer::Bool(false));
                return Answer::Bool(false);
            }
        }
        // `useFirstManaAbility`: a permanent with several mana abilities uses its first
        if let Query::ChooseAbility { source, abilities } = q {
            let def = &game.obj(*source).def;
            if h.seats[me].settings.use_first_mana_ability
                && abilities.len() > 1
                && abilities.iter().all(|i| def.abilities.get(*i).is_some_and(is_mana_ability))
            {
                let a = Answer::Ability(*source, abilities[0]);
                h.table.record(game, q, &a);
                return a;
            }
        }
        if let Query::YesNo { message } = q {
            if let Some((_, yes)) = h.seats[me].auto_answers.iter().find(|(t, _)| message.contains(t.as_str())) {
                let a = Answer::Bool(*yes);
                h.table.record(game, q, &a);
                return a;
            }
        }
        if let Query::PickTrigger { triggers, .. } = q {
            let rules: Vec<String> =
                triggers.iter().map(|(source, rule)| rule.replace("{this}", game.obj(*source).name())).collect();
            loop {
                let open = match auto_order(&h.seats[me].order_first, &h.seats[me].order_last, &rules) {
                    Ok(i) => {
                        let a = Answer::Trigger(i);
                        h.table.record(game, q, &a);
                        return a;
                    }
                    Err(open) if game.picking_alike && h.seats[me].settings.auto_order_triggers => {
                        let a = Answer::Trigger(open[0]);
                        h.table.record(game, q, &a);
                        return a;
                    }
                    Err(open) => open,
                };
                // the question lists only the triggers with no order set
                let mut prompt = prompts::prompt(game, seat, q);
                for i in (0..rules.len()).filter(|i| !open.contains(i)) {
                    let r = format!("T{seat}.{i}");
                    if let Some(cards) = prompt["data"]["cardsView1"].as_object_mut() {
                        cards.remove(&r);
                    }
                    if let Some(t) = prompt["data"]["targets"].as_array_mut() {
                        t.retain(|x| x.as_str() != Some(r.as_str()));
                    }
                }
                h.open_triggers = rules.clone();
                let q2 = q.clone();
                // no id: "put it last" was just set, so the order is looked at again
                let answer = h.ask(me, prompt, &|h, c| match c {
                    Call::Uuid(None) => Some(Answer::Unknown),
                    _ => h.answer_of(&q2, c),
                });
                h.open_triggers.clear();
                match answer {
                    Some(Answer::Unknown) => continue,
                    Some(a) => {
                        h.table.record(game, q, &a);
                        return a;
                    }
                    None => return Answer::Stop,
                }
            }
        }
        let mut prompt = prompts::prompt(game, seat, q);
        prompts::offer_names(&mut prompt, q, &h.cards);
        let q2 = q.clone();
        h.at_priority = matches!(q, Query::Priority { .. });
        h.open_query = Some((seat, q.clone()));
        let answer = h.ask(me, prompt, &|h, c| h.answer_of(&q2, c));
        h.open_query = None;
        h.at_priority = false;
        match answer {
            Some(a) => {
                h.table.record(game, q, &a);
                if let Query::Priority { playable } = q {
                    if let Answer::Obj(o) | Answer::Ability(o, _) = &a {
                        h.seats[me].just_played = Some((*o, game.stack.len()));
                    }
                    if matches!(a, Answer::Bool(false)) && !h.seats[me].passing.holding {
                        let p = &mut h.seats[me];
                        p.passing.arm_same_effect_run(game, &p.settings);
                    }
                    // a permanent clicked for its mana: undoable until the player does anything else
                    let mana = matches!(a, Answer::Obj(o) if !playable.contains(&o) && game.battlefield.contains(&o));
                    let p = &mut h.seats[me];
                    if !mana {
                        p.undo_point = None;
                    } else if p.undo_point.is_none() {
                        p.undo_point = Some(game.clone());
                    }
                }
                a
            }
            None => Answer::Stop,
        }
    }

    fn traced(&mut self, game: &Game) {
        // the AI's plays and what resolves show as they happen
        let h = &mut *self.host;
        h.drain_live_pass_actions();
        h.game = game.clone();
        if h.update_can_wait() {
            h.update_due = true;
            // (its lines point at cards by where they are now)
            h.log();
        } else {
            h.update();
        }
    }

    fn stopped(&self) -> bool {
        self.host.conceded.is_some() || self.host.restart.is_some()
    }
}

/// Preserves all `userData` fields (including bot cosmetics: avatar, sleeve, playmat, cloth, frame, title, level)
/// while ensuring `avatarId` defaults to `0` when omitted.
fn normalize_seat_user_data(raw: Option<&Value>) -> Value {
    let mut obj = match raw {
        Some(Value::Object(m)) => m.clone(),
        _ => serde_json::Map::new(),
    };
    obj.entry("avatarId").or_insert_with(|| json!(0));
    Value::Object(obj)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BotThinkTier {
    /// Trivial empty-stack passes with 0 legal plays or routine mana taps
    TrivialPass,
    /// Routine land drops or single-play / straightforward actions
    RoutinePlay,
    /// Mulligans, combat blockers, multi-candidate stack decisions, or low-life turns
    Complex,
}

fn classify_bot_think_tier(game: &Game, seat: Seat, q: &Query, answer: &Answer) -> BotThinkTier {
    match q {
        Query::PlayMana { .. } => BotThinkTier::TrivialPass,
        Query::ChooseAbility { .. } if game.unpaid.is_some() || game.mana_paid.is_some() => BotThinkTier::TrivialPass,
        Query::Priority { playable } => {
            let real_plays = playable
                .iter()
                .filter(|&&id| {
                    let o = game.obj(id);
                    !(o.zone == Zone::Battlefield && o.def.abilities.iter().all(|a| a.mana().is_some()))
                })
                .count();
            if real_plays == 0 && matches!(answer, Answer::Bool(false)) {
                BotThinkTier::TrivialPass
            } else if (!game.stack.is_empty() && real_plays >= 2)
                || (game.player(seat).life <= 6 && real_plays >= 1)
                || (real_plays >= 3 && !matches!(answer, Answer::Bool(false)))
            {
                BotThinkTier::Complex
            } else {
                BotThinkTier::RoutinePlay
            }
        }
        Query::Blockers { creatures } => {
            if creatures.is_empty() {
                BotThinkTier::TrivialPass
            } else {
                let already_blocking = game.battlefield.iter().any(|&id| {
                    let o = game.obj(id);
                    o.controller == seat && !o.blocking.is_empty()
                });
                if already_blocking {
                    BotThinkTier::RoutinePlay
                } else {
                    BotThinkTier::Complex
                }
            }
        }
        Query::BlockTarget { attackers } => {
            if attackers.len() >= 2 {
                BotThinkTier::Complex
            } else {
                BotThinkTier::RoutinePlay
            }
        }
        Query::Attackers { creatures } => {
            if creatures.is_empty() {
                BotThinkTier::TrivialPass
            } else {
                let already_attacking = game.battlefield.iter().any(|&id| {
                    let o = game.obj(id);
                    o.controller == seat && o.attacking.is_some()
                });
                if !already_attacking && (creatures.len() >= 2 || game.player(seat).life <= 6) {
                    BotThinkTier::Complex
                } else {
                    BotThinkTier::RoutinePlay
                }
            }
        }
        _ => {
            if game.player(seat).life <= 6 {
                BotThinkTier::Complex
            } else {
                BotThinkTier::RoutinePlay
            }
        }
    }
}

/// Computes remaining sleep duration for a bot decision after subtracting actual compute `elapsed`.
fn pacing_delay(pacing: BotPacing, tier: BotThinkTier, jitter_seed: u64, elapsed: Duration) -> Duration {
    let (min_ms, max_ms) = match (pacing, tier) {
        (BotPacing::Off, _) => return Duration::ZERO,
        (BotPacing::Natural, BotThinkTier::TrivialPass) => (50u64, 120u64),
        (BotPacing::Natural, BotThinkTier::RoutinePlay) => (250u64, 450u64),
        (BotPacing::Natural, BotThinkTier::Complex) => (700u64, 1400u64),
        (BotPacing::Fast, BotThinkTier::TrivialPass) => (0u64, 30u64),
        (BotPacing::Fast, BotThinkTier::RoutinePlay) => (80u64, 150u64),
        (BotPacing::Fast, BotThinkTier::Complex) => (200u64, 350u64),
    };
    let mut z = jitter_seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let span = max_ms.saturating_sub(min_ms) + 1;
    let target_ms = min_ms + (z % span);
    Duration::from_millis(target_ms).saturating_sub(elapsed)
}

/// Deterministic 0..100 roll for seeded bot emotes.
fn bot_emote_roll(seed: i64, seat: Seat, salt: u64) -> u32 {
    let mut z = (seed as u64) ^ ((seat as u64).wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15)) ^ salt;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) % 100) as u32
}

/// Conservative deterministic hopelessness check for 1v1 games:
/// - 2 seats only, turn >= 5, empty stack, past bot's draw step on bot's turn
/// - 0 cards in hand, no commander in command zone, no uncast companion, no planeswalkers or non-mana activated
///   abilities on battlefield, and no playable/graveyard-castable cards in graveyard or exile
/// - Opponent at >= 6 life (out of single topdeck burn range) and bot has no lifelink creatures or lethal backswing
/// - Opponent has overwhelming unavoidable combat lethal even assuming all bot creatures can untap and block optimally
fn is_hopeless_1v1(game: &Game, seat: Seat) -> bool {
    if game.players.len() != 2 || game.turn < 5 || !game.stack.is_empty() {
        return false;
    }
    if game.active == Some(seat) && matches!(game.step, Some(Step::Untap | Step::Upkeep | Step::Draw)) {
        return false;
    }
    let me = game.player(seat);
    let opp = game.opponent(seat);
    let them = game.player(opp);
    if me.life <= 0 || them.life < 6 || !me.hand.is_empty() {
        return false;
    }
    if game.command.iter().any(|&id| game.obj(id).owner == seat) {
        return false;
    }
    if me.companion.is_some_and(|cid| game.obj(cid).zone == Zone::Outside) {
        return false;
    }
    let mut bot_blockers: Vec<(i32, bool)> = Vec::new();
    let mut bot_total_power: i32 = 0;
    let mut opp_attackers: Vec<(i32, bool, bool)> = Vec::new();

    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller == seat {
            if game.has_type(id, CardType::Planeswalker) {
                return false;
            }
            if o.def.abilities.iter().any(|a| a.activated().is_some() && a.mana().is_none()) {
                return false;
            }
            if game.has_type(id, CardType::Creature) {
                let (p, t) = game.power_toughness(id);
                if p > 0 && game.has_ability(id, &AbilityDef::LifelinkAbility) {
                    return false;
                }
                bot_total_power += p.max(0);
                let blocks_fliers =
                    game.has_ability(id, &AbilityDef::FlyingAbility) || game.has_ability(id, &AbilityDef::ReachAbility);
                bot_blockers.push((t.max(0), blocks_fliers));
            }
        } else if o.controller == opp && game.has_type(id, CardType::Creature) {
            if game.has_ability(id, &AbilityDef::DefenderAbility) {
                continue;
            }
            if o.counters.iter().any(|(name, cnt)| name.eq_ignore_ascii_case("stun") && *cnt > 0) {
                continue;
            }
            let (p, _) = game.power_toughness(id);
            if p <= 0 {
                continue;
            }
            let eff_dmg = if game.has_ability(id, &AbilityDef::DoubleStrikeAbility) { p.saturating_mul(2) } else { p };
            let flying = game.has_ability(id, &AbilityDef::FlyingAbility);
            let trample = game.has_ability(id, &AbilityDef::TrampleAbility);
            opp_attackers.push((eff_dmg, flying, trample));
        }
    }
    if bot_total_power >= them.life {
        return false;
    }
    for &id in me.graveyard.iter().chain(game.exile.iter()) {
        let o = game.obj(id);
        if o.owner != seat {
            continue;
        }
        if game.may_play_now(id, seat)
            || (o.zone == Zone::Graveyard
                && o.def.abilities.iter().any(|a| {
                    a.from_graveyard()
                        || matches!(
                            a,
                            AbilityDef::FlashbackAbility { .. }
                                | AbilityDef::EscapeAbility { .. }
                                | AbilityDef::HarmonizeAbility { .. }
                                | AbilityDef::MayhemAbility { .. }
                        )
                }))
        {
            return false;
        }
    }
    if opp_attackers.is_empty() {
        return false;
    }
    // Sort attackers highest damage first; greedily assign bot's highest-toughness eligible blocker to each
    opp_attackers.sort_by_key(|a| std::cmp::Reverse(a.0));
    bot_blockers.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut used = vec![false; bot_blockers.len()];
    let mut unavoidable: i32 = 0;
    for (dmg, flying, trample) in opp_attackers {
        let chosen = bot_blockers
            .iter()
            .enumerate()
            .find(|(idx, (_, can_block_fly))| !used[*idx] && (!flying || *can_block_fly))
            .map(|(idx, (t, _))| (idx, *t));
        match chosen {
            Some((idx, tough)) => {
                used[idx] = true;
                if trample {
                    unavoidable = unavoidable.saturating_add((dmg - tough).max(0));
                }
            }
            None => {
                unavoidable = unavoidable.saturating_add(dmg);
            }
        }
    }
    unavoidable >= me.life && (unavoidable >= me.life + 4 || bot_blockers.is_empty())
}

/// Whether an ability is a mana ability (its variant's name: `…ManaAbility`)
fn is_mana_ability(a: &playmat_engine::card::AbilityDef) -> bool {
    let name = format!("{a:?}");
    name.split(|c: char| !c.is_alphanumeric()).next().is_some_and(|v| v.ends_with("ManaAbility"))
}

/// How the player's pool pays (`ManaPool.autoPayment`, `autoPaymentRestricted`): never by itself, by itself once mana
/// was made for the payment (the engine's stock), or always
fn pool_payment(game: &Game, seat: Seat, settings: &Settings) {
    game.set_pool_mode(seat, !settings.pool_automatic, settings.pool_automatic && !settings.pool_restricted);
}

fn debug() -> bool {
    std::env::var_os("PLAYMAT_HOST_DEBUG").is_some()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// `HumanPlayer.chooseTriggeredAbility`'s auto order: a trigger set to go first, else the only one not set to go last
/// (or the first of those set last); Err with the places the player has to choose among
fn auto_order(first: &[String], last: &[String], rules: &[String]) -> Result<usize, Vec<usize>> {
    if let Some(i) = rules.iter().position(|r| first.contains(r)) {
        return Ok(i);
    }
    let open: Vec<usize> = (0..rules.len()).filter(|i| !last.contains(&rules[*i])).collect();
    match open.len() {
        0 => Ok(0),
        1 => Ok(open[0]),
        _ => Err(open),
    }
}

/// The engine's owed replacement-effect question (`rules::settle_owed`): no choices, and the answer changes nothing.
/// Other questions with no choices (a card name, a creature type) are answered from lists the client has.
fn is_owed_choice(q: &Query) -> bool {
    matches!(q, Query::Choice { message, choices } if choices.is_empty() && message.starts_with("Choose a replacement"))
}

#[cfg(test)]
mod tests {
    use super::{auto_order, is_owed_choice, lean, CareerSetup, Edge, Personality, TableRules};
    use playmat_engine::decide::Query;
    use playmat_engine::rng::JavaRandom;
    use playmat_engine::state::{Game, ObjId, Seat, Zone};
    use serde_json::json;
    use std::sync::Arc;

    /// a ladder bot's pin rides the table's rules and a record's, and old rules without one read as before (#435)
    #[test]
    fn a_pinned_seat_plays_its_pin() {
        let light = playmat_ai::entrants::label(&playmat_ai::entrants::skill(Some(3)).unwrap());
        let rules = TableRules::of(&json!({"aiSkill": 7, "aiPin": light}));
        assert_eq!(format!("{:?}", rules.ai_config()), format!("{:?}", playmat_ai::entrants::skill(Some(3))));
        assert_eq!(TableRules::of(&rules.json()).ai_pin, rules.ai_pin);
        let old = TableRules::of(&json!({"aiSkill": 7}));
        assert!(old.ai_pin.is_none());
        assert!(old.json().get("aiPin").is_none());
        assert_eq!(format!("{:?}", old.ai_config()), format!("{:?}", playmat_ai::entrants::skill(Some(7))));
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn trigger_auto_order() {
        let rules = s(&["a", "b", "c"]);
        // nothing set: the player chooses among all
        assert_eq!(auto_order(&[], &[], &rules), Err(vec![0, 1, 2]));
        // one set first goes first
        assert_eq!(auto_order(&s(&["b"]), &[], &rules), Ok(1));
        // first wins over last
        assert_eq!(auto_order(&s(&["c"]), &s(&["c"]), &rules), Ok(2));
        // two set last: the one left goes
        assert_eq!(auto_order(&[], &s(&["a", "c"]), &rules), Ok(1));
        // one set last: the player chooses among the others
        assert_eq!(auto_order(&[], &s(&["a"]), &rules), Err(vec![1, 2]));
        // all set last: the first
        assert_eq!(auto_order(&[], &rules, &rules), Ok(0));
    }

    #[test]
    fn trigger_auto_order_name_and_uuid_replay_outside_prompt() {
        use super::{Host, SeatStart, Start};
        use std::sync::mpsc::channel;
        let seat = |name: &str, human: bool| SeatStart {
            player_id: format!("00000000-0000-0000-0000-00000000000{}", u8::from(!human)),
            name: name.into(),
            human,
            deck: vec!["Forest".to_string(); 20],
            printings: Vec::new(),
            user_data: None,
            ..SeatStart::default()
        };
        let start = Start {
            game_id: "7r1663r0-0000-0000-0000-000000000000".into(),
            seed: 5,
            seats: vec![seat("Me", true), seat("Computer", false)],
            rules: TableRules::default(),
            timer: crate::Timer::default(),
            chooser: None,
            record: None,
            replay: None,
            log_to: None,
            drop_stale: false,
            prelude: None,
            lines: false,
            allow_unverified: false,
        };
        let db = playmat_engine::cards();
        let (_calls_tx, calls_in) = channel();
        let (events_out, _events_rx) = channel();
        let mut host = Host::new(start, &db, "chat".into(), calls_in, events_out, Default::default());
        let uuid = host.seats[0].ids.of_ref(&host.game, "T0.0").expect("T0.0 uuid");
        host.seats[0].trigger_rule_by_uuid.insert(uuid.clone(), "Rule A".into());
        // Replaying UUID outside an open prompt still resolves via trigger_rule_by_uuid.
        host.trigger_order(0, "TRIGGER_AUTO_ORDER_ABILITY_FIRST", Some(&json!(uuid)));
        assert_eq!(host.seats[0].order_first, vec!["Rule A"]);
        // Name-based rule works at any time without open_triggers.
        host.trigger_order(0, "TRIGGER_AUTO_ORDER_NAME_LAST", Some(&json!("Rule B")));
        assert_eq!(host.seats[0].order_last, vec!["Rule B"]);
        host.trigger_order(0, "TRIGGER_AUTO_ORDER_RESET_ALL", None);
        assert!(host.seats[0].order_first.is_empty());
        assert!(host.seats[0].order_last.is_empty());
    }

    /// A live (or not) host against a quick AI, and a game with `n` identical triggers of the human's on the stack
    fn run_of_triggers(live: bool, n: usize) -> (super::Host, Game) {
        use super::{Host, SeatStart, Start};
        use playmat_ai::duel::{new_duel, Deck};
        use playmat_engine::state::{StackItem, Step};
        let seat = |human: bool| SeatStart {
            player_id: format!("00000000-0000-0000-0000-00000000000{}", u8::from(!human)),
            name: if human { "Me" } else { "Computer" }.into(),
            human,
            deck: vec!["Forest".to_string(); 20],
            ..SeatStart::default()
        };
        let start = Start {
            game_id: "7r1663r0-0000-0000-0000-000000000001".into(),
            seed: 5,
            seats: vec![seat(true), seat(false)],
            rules: TableRules { ai_skill: Some(0), ..TableRules::default() },
            timer: crate::Timer::default(),
            chooser: None,
            record: None,
            replay: None,
            log_to: None,
            drop_stale: live,
            prelude: None,
            lines: false,
            allow_unverified: false,
        };
        let db = playmat_engine::cards();
        let (_, calls) = std::sync::mpsc::channel();
        let (events, _) = std::sync::mpsc::channel();
        let host = Host::new(start, &db, "chat".into(), calls, events, Default::default());
        let deck = Deck::parse("d", "20 Forest\n40 Llanowar Elves");
        let mut game = new_duel(&db, [&deck, &deck], 1, 0).unwrap();
        (game.turn, game.step, game.active) = (3, Some(Step::PrecombatMain), Some(0));
        let elves = *game.players[0].library.iter().find(|id| game.obj(**id).name() == "Llanowar Elves").unwrap();
        game.move_to(elves, Zone::Battlefield);
        for _ in 0..n {
            Arc::make_mut(&mut game.stack).push(StackItem { ability: Some((0, 0)), ..StackItem::spell(elves, 0) });
        }
        (host, game)
    }

    #[test]
    fn the_live_ai_passes_a_run_without_a_think_for_each_copy() {
        use playmat_engine::decide::Answer;
        for (live, thinks) in [(true, 5), (false, 24)] {
            let (mut host, mut game) = run_of_triggers(live, 24);
            let priority = Query::Priority { playable: Vec::new() };
            let before = host.table.answers;
            while !game.stack.is_empty() {
                assert_eq!(host.ai_answer(&game, 1, &priority), Answer::Bool(false));
                Arc::make_mut(&mut game.stack).pop();
            }
            // (`Table::answer` counts; a copy passed without it doesn't)
            assert_eq!(host.table.answers - before, thinks, "live: {live}");
        }
    }

    /// each copy may ask the AI the same thing ("you may draw a card"): it's a new question each time, not one it
    /// answered in vain (`Repeats`)
    #[test]
    fn the_ai_answers_every_copy_of_a_run_the_same() {
        let (mut host, mut game) = run_of_triggers(true, 24);
        let priority = Query::Priority { playable: Vec::new() };
        let draw = Query::YesNo { message: "Draw a card?".into() };
        let mut answers = Vec::new();
        while !game.stack.is_empty() {
            host.ai_answer(&game, 1, &priority);
            Arc::make_mut(&mut game.stack).pop();
            answers.push(host.ai_answer(&game, 1, &draw));
        }
        assert!(answers.iter().all(|a| *a == answers[0]), "{answers:?}");
    }

    /// Triggers the engine calls alike go on the stack without a question (`calls` is closed: one would never be
    /// answered)
    #[test]
    fn alike_triggers_are_not_asked_about() {
        use playmat_engine::decide::{Answer, Decider};
        let (mut host, mut game) = run_of_triggers(true, 1);
        let source = game.stack[0].card;
        game.picking_alike = true;
        let q = Query::PickTrigger { count: 2, triggers: vec![(source, "Rule A".into()), (source, "Rule A".into())] };
        assert!(host.seats[0].settings.auto_order_triggers, "on by default");
        assert_eq!(super::HostDecider { host: &mut host }.answer(&game, 0, &q), Answer::Trigger(0));
        // an order the player set comes first
        host.seats[0].order_last = s(&["Rule B"]);
        let q = Query::PickTrigger { count: 2, triggers: vec![(source, "Rule B".into()), (source, "Rule A".into())] };
        assert_eq!(super::HostDecider { host: &mut host }.answer(&game, 0, &q), Answer::Trigger(1));
        let off = json!({"userSkipPrioritySteps": {}, "autoOrderTrigger": false});
        assert!(!crate::skips::Settings::parse(Some(&off)).auto_order_triggers);
    }

    #[test]
    fn the_board_waits_only_while_a_run_resolves() {
        use playmat_engine::decide::Decider;
        use std::time::Instant;
        let run = |live: bool| {
            let (mut host, game) = run_of_triggers(live, 4);
            let p = &mut host.seats[0];
            p.passing.arm_same_effect_run(&game, &p.settings);
            host.game = game.clone();
            host.update();
            (host, game)
        };
        let traced = |host: &mut super::Host, game: &Game| {
            // (the test may be slow)
            host.updated_at = host.updated_at.map(|_| Instant::now());
            host.update_gap = super::RUN_UPDATE_GAP;
            super::HostDecider { host }.traced(game);
            host.update_due
        };
        let (mut host, mut game) = run(true);
        Arc::make_mut(&mut game.stack).pop();
        assert!(traced(&mut host, &game), "the next copy's board waits");
        // the AI thinks about the board the players see
        // (not only because it's a while since its last progress update)
        host.ai_last_update = Some(Instant::now());
        host.ai_answer(&game, 1, &Query::Priority { playable: Vec::new() });
        assert!(!host.update_due);
        // long enough after the last one
        host.update_gap = super::RUN_UPDATE_GAP;
        host.updated_at = Instant::now().checked_sub(super::RUN_UPDATE_GAP);
        super::HostDecider { host: &mut host }.traced(&game);
        assert!(!host.update_due);
        // the game or the run over
        let mut over = game.clone();
        over.over = true;
        assert!(!traced(&mut host, &over));
        Arc::make_mut(&mut game.stack).clear();
        assert!(!traced(&mut host, &game));
        // a record's replay sends every one
        let (mut host, game) = run(false);
        assert!(!traced(&mut host, &game));
        // a board that takes long to make is sent less often, but every second still
        let gap = |ms| super::run_update_gap(std::time::Duration::from_millis(ms)).as_millis();
        assert_eq!([gap(5), gap(200), gap(900)], [150, 600, 1000]);
    }

    /// Settings changed during the game count from the next priority on, and a game's line has them where they applied
    #[test]
    fn changed_settings_reach_the_game() {
        use super::{Call, Host, Replaying, SeatStart, Start};
        use serde_json::Value;
        use std::sync::mpsc::channel;
        let start = |drop_stale: bool| Start {
            game_id: "57095000-0000-0000-0000-000000000000".into(),
            seed: 5,
            seats: [true, false]
                .map(|human| SeatStart {
                    player_id: format!("00000000-0000-0000-0000-00000000000{}", u8::from(!human)),
                    name: if human { "Me" } else { "Computer" }.into(),
                    human,
                    deck: vec!["Forest".to_string(); 20],
                    ..SeatStart::default()
                })
                .to_vec(),
            rules: TableRules::default(),
            timer: crate::Timer::default(),
            chooser: None,
            record: None,
            replay: None,
            log_to: None,
            drop_stale,
            prelude: None,
            lines: true,
            allow_unverified: false,
        };
        let db = playmat_engine::cards();
        let host = |drop_stale: bool| {
            let (calls, calls_in) = channel();
            // (the events' receiver may be gone: nobody reads them here)
            (Host::new(start(drop_stale), &db, "chat".into(), calls_in, channel().0, Default::default()), calls)
        };
        let fast = |on: bool| json!({"passPriorityCast": on});
        let set = |h: &Host| h.seats[0].settings.pass_after_cast;
        let lines = |h: &Host| -> Vec<Value> { h.line_calls.iter().map(|c| crate::record::call_json(&c.1)).collect() };

        // nobody is being asked: it applies at the next priority, and the line says which
        let (mut h, calls) = host(true);
        h.settle_settings();
        calls.send((0, Call::Settings(fast(true), None))).unwrap();
        // settings that change nothing in the game leave no trace, nor does an AI's seat
        calls.send((0, Call::Settings(fast(true), None))).unwrap();
        calls.send((1, Call::Settings(fast(true), None))).unwrap();
        calls.send((0, Call::Resync)).unwrap();
        h.settle_settings();
        assert!(set(&h));
        assert!(!h.seats[1].settings.pass_after_cast);
        assert_eq!(lines(&h), [json!({"settings": fast(true), "at": 2})]);
        assert_eq!(h.held.len(), 1, "the other calls wait for the question");

        // played again, from a line or from a record: the same priority, not before
        let line = h.line_calls.clone();
        let (mut again, _calls) = host(true);
        let live = Box::new(start(true));
        again.replaying = Some(Replaying { calls: line.clone().into(), ai_answers: Default::default(), turn: 9, live });
        let (record, calls) = host(false);
        line.into_iter().for_each(|c| calls.send(c).unwrap());
        for mut h in [again, record] {
            h.settle_settings();
            assert!(!set(&h));
            h.settle_settings();
            assert!(set(&h));
        }
    }

    #[test]
    fn owed_replacement_choice_is_not_shown() {
        let owed = Query::Choice { message: "Choose a replacement effect to apply first".into(), choices: Vec::new() };
        assert!(is_owed_choice(&owed));
        let color = Query::Choice { message: "Choose a color".into(), choices: s(&["Red", "Green"]) };
        assert!(!is_owed_choice(&color));
        let named = Query::Choice { message: "Card name".into(), choices: Vec::new() };
        assert!(!is_owed_choice(&named));
    }

    /// a Career table's setup rides the rules and a record's
    #[test]
    fn a_career_setup_round_trips() {
        let v = json!({"hintsLeft": 2, "noPractice": "Practice tools are off in Career games.",
            "setup": {"opponent": {"life": 25, "lifeBonus": 0, "cards": 1,
                "permanents": [{"name": "Llanowar Elves", "tapped": true}], "log": " starts with an edge: 25 life."},
                "personality": {"aggression": 60, "risk": -20, "patience": 200}}});
        let rules = TableRules::of(&v);
        assert_eq!(rules.hints_left, Some(2));
        let setup = rules.setup.clone().unwrap();
        assert!(setup.you.is_none());
        let edge = setup.opponent.clone().unwrap();
        assert_eq!(edge.life, Some(25));
        assert_eq!(edge.permanents, vec![("Llanowar Elves".to_string(), true)]);
        assert_eq!(setup.personality, Some(Personality { aggression: 60, risk: -20, patience: 100 }), "clamped");
        assert_eq!(TableRules::of(&rules.json()), rules);
        let plain = TableRules::of(&json!({}));
        assert!(plain.setup.is_none() && plain.hints_left.is_none());
        assert!(plain.json().get("setup").is_none());
        // (records from before it keep their questions)
        assert!(!plain.alike_runs && plain.json().get("alikeRuns").is_none());
        let new = TableRules { alike_runs: true, ..plain };
        assert_eq!(TableRules::of(&new.json()), new);
        let _ = (CareerSetup::default(), Edge::default());
    }

    /// A turn the human controls (Emrakul, the Promised End): the controlled player's questions go to the human, whose
    /// view lists that player's hand as whole cards and what they can play; the human casts from it, paying with a
    /// dual land of theirs (Java's `GameController.perform`, `GameSessionPlayer.processControlledPlayers`)
    #[test]
    fn the_controller_plays_a_controlled_turn() {
        use super::{Call, Event, Host, HostDecider, SeatStart, Start};
        use playmat_engine::state::Step;
        use serde_json::Value;
        use std::sync::mpsc::channel;
        use std::time::Duration;
        let seat = |name: &str, human: bool| SeatStart {
            player_id: format!("00000000-0000-0000-0000-00000000000{}", u8::from(!human)),
            name: name.into(),
            human,
            deck: vec!["Forest".to_string(); 20],
            printings: Vec::new(),
            user_data: None,
            ..SeatStart::default()
        };
        let start = Start {
            game_id: "c0n7r01d-0000-0000-0000-000000000000".into(),
            seed: 5,
            seats: vec![seat("Me", true), seat("Computer", false)],
            rules: TableRules::default(),
            timer: crate::Timer::default(),
            chooser: None,
            record: None,
            replay: None,
            log_to: None,
            drop_stale: false,
            prelude: None,
            lines: false,
            allow_unverified: false,
        };
        let db = playmat_engine::cards();
        let (calls, calls_in) = channel();
        let (events_out, events) = channel::<Event>();
        let thread = std::thread::spawn(move || {
            let mut h = Host::new(start, &db, "chat".into(), calls_in, events_out, Default::default());
            let mut game = h.game.clone();
            let spell = game.create_obj(db.get("Call of the Conclave").unwrap().clone(), 1, Zone::Hand);
            game.player_mut(1).hand.push(spell);
            creature(&mut game, &db, "Temple Garden", 1);
            creature(&mut game, &db, "Forest", 1);
            creature(&mut game, &db, "Misty Rainforest", 1);
            game.turn = 2;
            game.active = Some(1);
            game.priority = Some(1);
            game.step = Some(Step::PrecombatMain);
            game.controlled_by.push((1, 0));
            h.game = game.clone();
            let mut d = HostDecider { host: &mut h };
            playmat_engine::rules::play_from_priority(&mut game, &mut d, 0);
            game
        });
        calls.send((0, Call::Join)).unwrap();
        let card = |v: &Value, zone: &str, name: &str| -> Option<String> {
            v[zone].as_object()?.iter().find(|(_, c)| c["name"] == name).map(|(id, _)| id.clone())
        };
        let mut cast = None;
        let mut garden_tapped = false;
        for _ in 0..200 {
            let e = events.recv_timeout(Duration::from_secs(120)).expect("the host asks");
            let prompt = !matches!(e.method.as_str(), "GAME_UPDATE" | "GAME_INIT" | "CHATMESSAGE");
            if !prompt {
                continue;
            }
            assert_eq!(e.to, Some(0), "the controlled player's questions go to its controller: {}", e.method);
            let v = &e.data["gameView"];
            let theirs = v["players"].as_array().unwrap().iter().find(|p| p["name"] == "Computer").unwrap();
            let land = |name: &str| {
                theirs["battlefield"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .find(|(_, c)| c["name"] == name)
                    .map(|(id, c)| (id.clone(), c["tapped"] == true))
            };
            match e.method.as_str() {
                "GAME_SELECT" if cast.is_none() => {
                    assert_eq!(v["priorityPlayerName"], "Computer");
                    let hand = &v["opponentHands"]["Computer"];
                    let id =
                        card(&v["opponentHands"], "Computer", "Call of the Conclave").expect("their hand is listed");
                    assert_eq!(hand[&id]["manaCostLeftStr"], serde_json::json!(["{G}", "{W}"]), "a whole card view");
                    assert_eq!(hand[&id]["cardTypes"], serde_json::json!(["SORCERY"]));
                    assert!(v["myHand"].as_object().unwrap().is_empty(), "the controller's own hand is theirs");
                    let playable = &v["canPlayObjects"]["objects"][&id]["basicCastAbilities"][0]["value"];
                    assert_eq!(playable, "Cast Call of the Conclave", "{}", v["canPlayObjects"]);
                    let fetch = land("Misty Rainforest").unwrap().0;
                    assert!(v["canPlayObjects"]["objects"].get(&fetch).is_some(), "{}", v["canPlayObjects"]);
                    cast = Some(id.clone());
                    calls.send((0, Call::Uuid(Some(id)))).unwrap();
                }
                "GAME_PLAY_MANA" => {
                    // only what can pay is offered: the lands still untapped, not the fetch land
                    let offered = v["canPlayObjects"]["objects"].as_object().unwrap();
                    let fetch = land("Misty Rainforest").unwrap().0;
                    assert!(!offered.contains_key(&fetch), "{}", v["canPlayObjects"]);
                    assert!(offered.contains_key(&land("Forest").unwrap().0), "{}", v["canPlayObjects"]);
                    let (garden, tapped) = land("Temple Garden").unwrap();
                    let next = if tapped { land("Forest").unwrap().0 } else { garden };
                    calls.send((0, Call::Uuid(Some(next)))).unwrap();
                }
                "GAME_CHOOSE_ABILITY" => {
                    // the dual land's white
                    let (id, _) = e.data["choices"]
                        .as_object()
                        .unwrap()
                        .iter()
                        .find(|(_, r)| r.as_str().is_some_and(|r| r.contains("{W}")))
                        .expect("a {W} ability");
                    garden_tapped = true;
                    calls.send((0, Call::Uuid(Some(id.clone())))).unwrap();
                }
                "GAME_SELECT" => {
                    // the spell is cast: on the stack, theirs, paid with both lands
                    assert!(card(v, "stack", "Call of the Conclave").is_some(), "{}", v["stack"]);
                    assert!(land("Temple Garden").unwrap().1);
                    assert!(land("Forest").unwrap().1);
                    assert!(garden_tapped, "the dual land asked for its color");
                    calls.send((0, Call::Quit)).unwrap();
                    break;
                }
                m => panic!("unexpected {m}: {}", e.data),
            }
        }
        let game = thread.join().unwrap();
        assert!(cast.is_some());
        assert!(game.player(1).hand.is_empty(), "cast from the controlled hand");
    }

    fn creature(game: &mut Game, db: &playmat_engine::card::CardDb, name: &str, seat: Seat) -> ObjId {
        let id = game.create_obj(db.get(name).unwrap().clone(), seat, Zone::Battlefield);
        Arc::make_mut(&mut game.battlefield).push(id);
        id
    }

    /// `ComputerPlayer6.applyPersonality`: aggression sends what would only trade, risk what dies for nothing, patience
    /// holds the weakest back
    #[test]
    fn a_personality_leans_on_the_attack() {
        let db = playmat_engine::cards();
        let mut game = Game::new(2, JavaRandom::new(7).state());
        let bear = creature(&mut game, &db, "Runeclaw Bear", 0);
        let elves = creature(&mut game, &db, "Llanowar Elves", 0);
        // the defender's 2/2 trades with the bear, and kills the elves for nothing
        let _blocker = creature(&mut game, &db, "Runeclaw Bear", 1);
        let mut rng = JavaRandom::new(1);
        let all_in = Personality { aggression: 100, risk: 200, patience: 0 };
        assert_eq!(lean(&game, 0, &[bear, elves], all_in, &mut rng), vec![bear, elves]);
        let trades_only = Personality { aggression: 100, risk: 0, patience: 0 };
        assert_eq!(lean(&game, 0, &[bear, elves], trades_only, &mut rng), vec![bear]);
        let timid = Personality { aggression: -100, risk: -100, patience: 0 };
        assert!(lean(&game, 0, &[bear, elves], timid, &mut rng).is_empty());
        // patience 40: with the defender able to hit back, the weakest of two attackers stays home
        let patient = Personality { aggression: 100, risk: 200, patience: 40 };
        assert_eq!(lean(&game, 0, &[bear, elves], patient, &mut rng), vec![bear]);
    }

    #[test]
    fn export_puzzle_captures_opponent_hand_and_top_libraries() {
        use super::{Call, Event, Host, HostDecider, SeatStart, Start};
        use playmat_engine::state::Step;
        use std::sync::mpsc::channel;
        use std::time::Duration;

        let seat = |name: &str, human: bool| SeatStart {
            player_id: format!("00000000-0000-0000-0000-00000000001{}", u8::from(!human)),
            name: name.into(),
            human,
            deck: vec!["Mountain".to_string(); 20],
            printings: Vec::new(),
            user_data: None,
            ..SeatStart::default()
        };
        let start = Start {
            game_id: "pu221e00-0000-0000-0000-000000000000".into(),
            seed: 9,
            seats: vec![seat("Me", true), seat("Computer", false)],
            rules: TableRules::default(),
            timer: crate::Timer::default(),
            chooser: None,
            record: None,
            replay: None,
            log_to: None,
            drop_stale: false,
            prelude: None,
            lines: false,
            allow_unverified: false,
        };
        let db = playmat_engine::cards();
        let (calls, calls_in) = channel();
        let (events_out, events) = channel::<Event>();
        let thread = std::thread::spawn(move || {
            let mut h = Host::new(start, &db, "chat".into(), calls_in, events_out, Default::default());
            let mut game = h.game.clone();
            game.player_mut(0).life = 14;
            game.player_mut(1).life = 5;
            game.player_mut(0).hand.clear();
            game.player_mut(1).hand.clear();
            game.player_mut(0).graveyard.clear();
            game.player_mut(1).graveyard.clear();
            game.player_mut(0).library.clear();
            game.player_mut(1).library.clear();

            let bolt = game.create_obj(db.get("Lightning Bolt").unwrap().clone(), 0, Zone::Hand);
            game.player_mut(0).hand.push(bolt);
            let shock = game.create_obj(db.get("Shock").unwrap().clone(), 0, Zone::Graveyard);
            game.player_mut(0).graveyard.push(shock);
            for card_name in ["Mountain", "Plains", "Island", "Swamp"] {
                let id = game.create_obj(db.get(card_name).unwrap().clone(), 0, Zone::Library);
                game.player_mut(0).library.push(id);
            }
            let _mtn = creature(&mut game, &db, "Mountain", 0);
            let bear = creature(&mut game, &db, "Grizzly Bears", 0);
            let bear_zcc = game.obj(bear).zcc;
            game.obj_mut(bear).tapped = true;
            game.obj_mut(bear).add_counters("+1/+1", 1);
            let tok = creature(&mut game, &db, "Raging Goblin", 0);
            game.obj_mut(tok).token = true;

            for card_name in ["Opt", "Wind Drake"] {
                let id = game.create_obj(db.get(card_name).unwrap().clone(), 1, Zone::Hand);
                game.player_mut(1).hand.push(id);
            }
            let growth = game.create_obj(db.get("Giant Growth").unwrap().clone(), 1, Zone::Graveyard);
            game.player_mut(1).graveyard.push(growth);
            for card_name in ["Forest", "Swamp", "Mountain", "Island"] {
                let id = game.create_obj(db.get(card_name).unwrap().clone(), 1, Zone::Library);
                game.player_mut(1).library.push(id);
            }
            let aura = creature(&mut game, &db, "Pacifism", 1);
            game.obj_mut(aura).attached_to = Some((bear, bear_zcc));
            let facedown = creature(&mut game, &db, "Runeclaw Bear", 1);
            game.obj_mut(facedown).face_down = true;

            game.turn = 3;
            game.active = Some(0);
            game.priority = Some(0);
            game.step = Some(Step::PrecombatMain);
            h.game = game.clone();
            let mut d = HostDecider { host: &mut h };
            playmat_engine::rules::play_from_priority(&mut game, &mut d, 0);
            game
        });
        calls.send((0, Call::Join)).unwrap();
        for _ in 0..50 {
            let e = events.recv_timeout(Duration::from_secs(60)).expect("host event");
            if e.method == "GAME_SELECT" {
                break;
            }
        }
        let (reply_tx, reply_rx) = channel();
        calls
            .send((
                0,
                Call::ExportPuzzle {
                    name: Some("Hidden Check".into()),
                    text: None,
                    objective: Some("win".into()),
                    reply: reply_tx,
                },
            ))
            .unwrap();
        let exported = reply_rx.recv_timeout(Duration::from_secs(10)).expect("puzzle reply").expect("export ok");
        assert_eq!(exported["puzzle"]["name"], json!("Hidden Check"));
        assert_eq!(exported["puzzle"]["you"]["life"], json!(14));
        assert_eq!(exported["puzzle"]["you"]["hand"], json!(["Lightning Bolt"]));
        assert_eq!(exported["puzzle"]["you"]["graveyard"], json!(["Shock"]));
        assert_eq!(exported["puzzle"]["you"]["library"], json!(["Mountain", "Plains", "Island"]));
        assert_eq!(exported["puzzle"]["opponent"]["life"], json!(5));
        assert_eq!(exported["puzzle"]["opponent"]["hand"], json!(["Opt", "Wind Drake"]));
        assert_eq!(exported["puzzle"]["opponent"]["graveyard"], json!(["Giant Growth"]));
        assert_eq!(exported["puzzle"]["opponent"]["library"], json!(["Forest", "Swamp", "Mountain"]));
        let bf = exported["puzzle"]["you"]["battlefield"].as_array().unwrap();
        assert!(bf.contains(&json!("Mountain")));
        assert!(bf.contains(&json!("Grizzly Bears|tapped")));
        let left = exported["left"].as_array().unwrap();
        assert!(left.iter().any(|x| x.as_str().is_some_and(|s| s.contains("Raging Goblin token"))));
        assert!(left.iter().any(|x| x.as_str().is_some_and(|s| s.contains("counters on Grizzly Bears"))));
        assert!(left.iter().any(|x| x.as_str().is_some_and(|s| s.contains("Pacifism, an aura"))));
        assert!(left.iter().any(|x| x.as_str().is_some_and(|s| s.contains("transformed or face down"))));

        calls.send((0, Call::Quit)).unwrap();
        let _ = thread.join().unwrap();
    }

    #[test]
    fn start_with_lists_all_missing_cards() {
        let db = std::sync::Arc::new(playmat_engine::cards());
        let (tx, rx) = std::sync::mpsc::channel();
        let start = super::Start {
            game_id: "g-missing".into(),
            seed: 1,
            seats: vec![
                super::SeatStart {
                    player_id: "p0".into(),
                    name: "Alice".into(),
                    human: true,
                    deck: vec!["Fake Card Alpha".into(), "Fake Card Beta".into(), "Fake Card Alpha".into()],
                    printings: Vec::new(),
                    commanders: Vec::new(),
                    commander_printings: Vec::new(),
                    sideboard: Vec::new(),
                    sideboard_printings: Vec::new(),
                    user_data: None,
                },
                super::SeatStart {
                    player_id: "p1".into(),
                    name: "Bob".into(),
                    human: false,
                    deck: vec!["Mountain".into()],
                    printings: Vec::new(),
                    commanders: Vec::new(),
                    commander_printings: Vec::new(),
                    sideboard: Vec::new(),
                    sideboard_printings: Vec::new(),
                    user_data: None,
                },
            ],
            rules: super::TableRules::default(),
            timer: super::Timer::default(),
            chooser: None,
            record: None,
            replay: None,
            log_to: None,
            drop_stale: false,
            prelude: None,
            lines: false,
            allow_unverified: true,
        };
        let err = match super::HostedGame::start_with(start, db, (tx, rx)) {
            Ok(_) => panic!("expected missing card error"),
            Err(e) => e,
        };
        assert_eq!(err, "cards not yet implemented in Playmat: Fake Card Alpha, Fake Card Beta");
    }

    #[test]
    fn raid_boss_life_applies_once_before_start_and_parses_phases() {
        let setup_json = json!({
            "opponent": {
                "lifeBonus": 80,
                "phases": [
                    {
                        "atLife": 80,
                        "say": "The Ur-Dragon roars!",
                        "tokens": [
                            { "name": "Dragon", "power": 4, "toughness": 4, "colors": "R", "count": 2, "abilities": ["flying"] }
                        ]
                    },
                    {
                        "atLife": 40,
                        "say": "Ancient dragonfire!",
                        "draw": 3,
                        "tokens": [
                            { "name": "Dragon", "power": 5, "toughness": 5, "colors": "R", "count": 2, "abilities": ["flying", "haste"] }
                        ]
                    }
                ]
            }
        });
        let setup = super::CareerSetup::of(&setup_json).expect("career setup parses");
        let opp = setup.opponent.as_ref().expect("opponent edge");
        assert_eq!(opp.life_bonus, 80);
        assert_eq!(opp.timed.len(), 2, "both raid phases must convert to timed life triggers");
        assert_eq!(opp.timed[0].when, "life");
        assert_eq!(opp.timed[0].life, Some(80));
        assert_eq!(opp.timed[0].then.as_ref().unwrap().tokens.len(), 1);
        assert_eq!(opp.timed[1].then.as_ref().unwrap().cards, 3);

        let db = playmat_engine::cards();
        let (tx, _rx) = std::sync::mpsc::channel();
        let (_calls_tx, calls_rx) = std::sync::mpsc::channel();
        let start = super::Start {
            game_id: "raid-test".into(),
            seed: 42,
            seats: vec![
                super::SeatStart {
                    player_id: "p0".into(),
                    name: "Hero".into(),
                    human: true,
                    deck: vec!["Mountain".into(); 10],
                    printings: Vec::new(),
                    commanders: Vec::new(),
                    commander_printings: Vec::new(),
                    sideboard: Vec::new(),
                    sideboard_printings: Vec::new(),
                    user_data: None,
                },
                super::SeatStart {
                    player_id: "p1".into(),
                    name: "Raid Boss".into(),
                    human: false,
                    deck: vec!["Mountain".into(); 10],
                    printings: Vec::new(),
                    commanders: Vec::new(),
                    commander_printings: Vec::new(),
                    sideboard: Vec::new(),
                    sideboard_printings: Vec::new(),
                    user_data: None,
                },
            ],
            rules: super::TableRules { starting_life: 40, setup: Some(setup), ..super::TableRules::default() },
            timer: super::Timer::default(),
            chooser: None,
            record: None,
            replay: None,
            log_to: None,
            drop_stale: false,
            prelude: None,
            lines: false,
            allow_unverified: true,
        };
        let mut host = super::Host::new(start, &db, "chat".into(), calls_rx, tx, Default::default());
        host.apply_setup_life();
        assert_eq!(host.game.player(0).life, 40);
        assert_eq!(host.game.player(1).life, 120, "raid boss must start at 120 life immediately");
        host.apply_setup(&db);
        assert_eq!(host.game.player(1).life, 120, "lifeBonus must not be applied twice after mulligans");
    }

    fn make_test_host(
        seats: Vec<(&str, &str, bool)>,
        rules: super::TableRules,
    ) -> (super::Host, std::sync::mpsc::Receiver<super::Event>) {
        let db = playmat_engine::cards();
        let (tx, rx) = std::sync::mpsc::channel();
        let (_calls_tx, calls_rx) = std::sync::mpsc::channel();
        let start = super::Start {
            game_id: "sec-host-test".into(),
            seed: 7,
            seats: seats
                .into_iter()
                .map(|(id, name, human)| super::SeatStart {
                    player_id: id.into(),
                    name: name.into(),
                    human,
                    deck: vec!["Mountain".into(); 10],
                    printings: Vec::new(),
                    commanders: Vec::new(),
                    commander_printings: Vec::new(),
                    sideboard: Vec::new(),
                    sideboard_printings: Vec::new(),
                    user_data: None,
                })
                .collect(),
            rules,
            timer: super::Timer::default(),
            chooser: None,
            record: None,
            replay: None,
            log_to: None,
            drop_stale: false,
            prelude: None,
            lines: false,
            allow_unverified: true,
        };
        let host = super::Host::new(start, &db, "chat".into(), calls_rx, tx, Default::default());
        (host, rx)
    }

    #[test]
    fn export_puzzle_refuses_multi_human_and_no_practice() {
        let (mixed, _) = make_test_host(
            vec![("p0", "Alice", true), ("p1", "Bob", true), ("p2", "AI", false)],
            super::TableRules::default(),
        );
        assert!(mixed.export_puzzle(0, None, None, None).is_err());

        let (pvp, _) = make_test_host(vec![("p0", "Alice", true), ("p1", "Bob", true)], super::TableRules::default());
        assert!(pvp.export_puzzle(0, None, None, None).is_err());

        let (ranked, _) = make_test_host(
            vec![("p0", "Alice", true), ("p1", "AI", false)],
            super::TableRules { no_practice: Some("Ranked game".into()), ..super::TableRules::default() },
        );
        assert_eq!(ranked.export_puzzle(0, None, None, None).unwrap_err(), "Ranked game");

        let (solo, _) = make_test_host(vec![("p0", "Alice", true), ("p1", "AI", false)], super::TableRules::default());
        assert!(solo.export_puzzle(0, Some("Solo"), None, Some("win")).is_ok());
        assert!(solo.export_puzzle(1, Some("AI"), None, Some("win")).is_err());
    }

    #[test]
    fn practice_and_advise_refuse_multi_human_mixed_pod() {
        let (mut mixed, _) = make_test_host(
            vec![("p0", "Alice", true), ("p1", "Bob", true), ("p2", "AI", false)],
            super::TableRules::default(),
        );
        assert!(mixed.ai.is_some());
        mixed.open_query = Some((0, Query::Priority { playable: Vec::new() }));

        let err = mixed.queue_practice(0, "DRAW".into(), None, 1);
        assert!(!err.is_empty(), "mixed pod must refuse practice");
        assert!(mixed.practice.is_empty());
        assert!(!mixed.practiced);

        let advice = mixed.advise(0, 5);
        assert_eq!(advice["kind"], json!("NONE"), "mixed pod must refuse advice");

        let (mut solo, _) =
            make_test_host(vec![("p0", "Alice", true), ("p1", "AI", false)], super::TableRules::default());
        assert_eq!(solo.queue_practice(0, "DRAW".into(), None, 1), "");
        assert_eq!(solo.practice.len(), 1);
        assert!(solo.practiced);
    }

    #[test]
    fn request_hand_permission_refuses_ai_when_no_practice() {
        let (mut ranked, rx) = make_test_host(
            vec![("p0", "Alice", true), ("p1", "AI", false)],
            super::TableRules { no_practice: Some("Ranked game".into()), ..super::TableRules::default() },
        );
        ranked.request_hand_permission(0, Some(&json!("p1")));
        assert!(!ranked.game.watched_hands.contains(&(0, 1)), "must not grant AI hand view when no_practice is set");
        let evt = rx.try_recv().expect("refusal message");
        assert_eq!(evt.method, "CHATMESSAGE");
        assert_eq!(evt.to, Some(0));

        let (mut mixed, mixed_rx) = make_test_host(
            vec![("p0", "Alice", true), ("p1", "Bob", true), ("p2", "AI", false)],
            super::TableRules::default(),
        );
        mixed.request_hand_permission(0, Some(&json!("p2")));
        assert!(!mixed.game.watched_hands.contains(&(0, 2)), "must not auto-grant AI hand view in multi-human pods");
        let mixed_evt = mixed_rx.try_recv().expect("refusal message");
        assert_eq!(mixed_evt.method, "CHATMESSAGE");
        assert_eq!(mixed_evt.to, Some(0));

        let (mut casual, _) =
            make_test_host(vec![("p0", "Alice", true), ("p1", "AI", false)], super::TableRules::default());
        casual.request_hand_permission(0, Some(&json!("p1")));
        assert!(casual.game.watched_hands.contains(&(0, 1)), "casual game still allows AI hand view");
    }

    #[test]
    fn ranked_table_rules_round_trip_and_defaults() {
        let def = TableRules::of(&json!({}));
        assert_eq!(def.bot_pacing, super::BotPacing::Off);
        assert!(!def.smart_concede);
        assert!(!def.bot_emotes);
        let def_json = def.json();
        assert!(def_json.get("botPacing").is_none());
        assert!(def_json.get("smartConcede").is_none());
        assert!(def_json.get("botEmotes").is_none());

        let v = json!({
            "aiSkill": 7,
            "aiPin": "policy=ismcts+net=builtin+hide=1+samples=4+mulligan_net=1+belief_pass=1",
            "aiPlaybook": "profile:midrange",
            "botPacing": "natural",
            "smartConcede": true,
            "botEmotes": true
        });
        let rules = TableRules::of(&v);
        assert_eq!(rules.bot_pacing, super::BotPacing::Natural);
        assert!(rules.smart_concede);
        assert!(rules.bot_emotes);
        assert_eq!(rules.ai_playbook.as_deref(), Some("profile:midrange"));
        let back = TableRules::of(&rules.json());
        assert_eq!(back, rules);

        let fast = TableRules::of(&json!({"botPacing": "FAST"}));
        assert_eq!(fast.bot_pacing, super::BotPacing::Fast);
        assert_eq!(fast.json()["botPacing"], json!("fast"));
    }

    #[test]
    fn bot_pacing_ranges_determinism_and_elapsed_subtraction() {
        use super::{classify_bot_think_tier, pacing_delay, BotPacing, BotThinkTier};
        use playmat_engine::decide::Answer;
        use std::time::Duration;

        // Off is always zero
        assert_eq!(pacing_delay(BotPacing::Off, BotThinkTier::Complex, 42, Duration::ZERO), Duration::ZERO);

        // Natural and Fast bounds + determinism
        for seed in 0..100u64 {
            let nat_pass = pacing_delay(BotPacing::Natural, BotThinkTier::TrivialPass, seed, Duration::ZERO);
            assert!((50..=120).contains(&nat_pass.as_millis()));
            assert_eq!(nat_pass, pacing_delay(BotPacing::Natural, BotThinkTier::TrivialPass, seed, Duration::ZERO));

            let nat_play = pacing_delay(BotPacing::Natural, BotThinkTier::RoutinePlay, seed, Duration::ZERO);
            assert!((250..=450).contains(&nat_play.as_millis()));

            let nat_complex = pacing_delay(BotPacing::Natural, BotThinkTier::Complex, seed, Duration::ZERO);
            assert!((700..=1400).contains(&nat_complex.as_millis()));

            let fast_pass = pacing_delay(BotPacing::Fast, BotThinkTier::TrivialPass, seed, Duration::ZERO);
            assert!(fast_pass.as_millis() <= 30);

            let fast_play = pacing_delay(BotPacing::Fast, BotThinkTier::RoutinePlay, seed, Duration::ZERO);
            assert!((80..=150).contains(&fast_play.as_millis()));

            let fast_complex = pacing_delay(BotPacing::Fast, BotThinkTier::Complex, seed, Duration::ZERO);
            assert!((200..=350).contains(&fast_complex.as_millis()));
        }

        // Subtracting compute elapsed prevents double-waiting
        let raw = pacing_delay(BotPacing::Natural, BotThinkTier::RoutinePlay, 7, Duration::ZERO);
        let sub = pacing_delay(BotPacing::Natural, BotThinkTier::RoutinePlay, 7, Duration::from_millis(100));
        assert_eq!(sub, raw.saturating_sub(Duration::from_millis(100)));
        assert_eq!(
            pacing_delay(BotPacing::Natural, BotThinkTier::RoutinePlay, 7, Duration::from_secs(2)),
            Duration::ZERO
        );

        // Tier classification checks
        let db = playmat_engine::cards();
        let mut g = Game::new(2, JavaRandom::new(1).state());
        g.player_mut(1).life = 20;
        let q_empty = Query::Priority { playable: vec![] };
        assert_eq!(classify_bot_think_tier(&g, 1, &q_empty, &Answer::Bool(false)), BotThinkTier::TrivialPass);

        let mtn = g.create_obj(db.get("Mountain").unwrap().clone(), 1, Zone::Hand);
        g.player_mut(1).hand.push(mtn);
        let q_land = Query::Priority { playable: vec![mtn] };
        assert_eq!(classify_bot_think_tier(&g, 1, &q_land, &Answer::Obj(mtn)), BotThinkTier::RoutinePlay);

        // Low-life turn upgrades playable decision to Complex
        g.player_mut(1).life = 5;
        assert_eq!(classify_bot_think_tier(&g, 1, &q_land, &Answer::Obj(mtn)), BotThinkTier::Complex);

        // Combat blockers decision is Complex
        let bear = creature(&mut g, &db, "Grizzly Bears", 1);
        let q_block = Query::Blockers { creatures: vec![bear] };
        assert_eq!(classify_bot_think_tier(&g, 1, &q_block, &Answer::Obj(bear)), BotThinkTier::Complex);
    }

    #[test]
    fn smart_concede_is_conservative_and_concedes_after_two_hopeless_turns() {
        use super::{is_hopeless_1v1, Host, SeatStart, Start};
        use playmat_engine::state::Step;
        use std::sync::mpsc::channel;

        let db = playmat_engine::cards();
        let mut g = Game::new(2, JavaRandom::new(3).state());
        g.turn = 6;
        g.active = Some(0);
        g.step = Some(Step::PrecombatMain);
        g.player_mut(0).life = 18;
        g.player_mut(1).life = 8;
        // Opponent has 12 power on board; bot has empty hand and empty board
        creature(&mut g, &db, "Colossal Dreadmaw", 0);
        creature(&mut g, &db, "Colossal Dreadmaw", 0);

        assert!(is_hopeless_1v1(&g, 1), "empty hand/board vs 12 trampling power at 8 life on T6 is hopeless");

        // Never hopeless before turn 5
        g.turn = 4;
        assert!(!is_hopeless_1v1(&g, 1), "must not concede before turn 5");
        g.turn = 6;

        // Never hopeless when bot has a card in hand
        let card = g.create_obj(db.get("Forest").unwrap().clone(), 1, Zone::Hand);
        g.player_mut(1).hand.push(card);
        assert!(!is_hopeless_1v1(&g, 1), "must not concede when bot has cards in hand");
        g.player_mut(1).hand.clear();

        // Never hopeless before bot's draw step on bot's own turn
        g.active = Some(1);
        g.step = Some(Step::Upkeep);
        assert!(!is_hopeless_1v1(&g, 1), "must not concede during own upkeep before drawing");
        g.step = Some(Step::PrecombatMain);
        assert!(is_hopeless_1v1(&g, 1));

        // Never hopeless when opponent is in single topdeck burn range (life < 6)
        g.player_mut(0).life = 3;
        assert!(!is_hopeless_1v1(&g, 1), "must not concede when opp is at 3 life");
        g.player_mut(0).life = 18;

        // Never hopeless when bot controls a permanent with a non-mana activated ability
        let out_perm = creature(&mut g, &db, "Prodigal Pyromancer", 1);
        assert!(!is_hopeless_1v1(&g, 1), "must not concede with activated ability out");
        Arc::make_mut(&mut g.battlefield).retain(|&id| id != out_perm);

        // Two-consecutive-turn streak requirement on Host::check_smart_concede
        let make_seat = |name: &str, human: bool| SeatStart {
            player_id: format!("00000000-0000-0000-0000-00000000002{}", u8::from(!human)),
            name: name.into(),
            human,
            deck: vec!["Mountain".to_string(); 20],
            ..SeatStart::default()
        };
        let start = Start {
            game_id: "5c0ncede-0000-0000-0000-000000000000".into(),
            seed: 11,
            seats: vec![make_seat("Alice", true), make_seat("Bot", false)],
            rules: TableRules { smart_concede: true, ..TableRules::default() },
            timer: crate::Timer::default(),
            chooser: None,
            record: None,
            replay: None,
            log_to: None,
            drop_stale: false,
            prelude: None,
            lines: false,
            allow_unverified: true,
        };
        let (_calls, calls_in) = channel();
        let (events_out, _events) = channel();
        let mut h = Host::new(start, &db, "chat".into(), calls_in, events_out, Default::default());
        g.turn = 5;
        assert!(!h.check_smart_concede(&g, 1), "first hopeless turn should only start streak");
        // Repeated checks on same turn do not double-count
        assert!(!h.check_smart_concede(&g, 1), "same turn must not advance streak");
        g.turn = 6;
        assert!(h.check_smart_concede(&g, 1), "second consecutive hopeless turn triggers concession");
    }

    #[test]
    fn bot_cosmetics_and_emotes_pass_through_to_client_views() {
        use super::{bot_emote_roll, Call, Event, HostedGame, SeatStart, Start};
        use std::time::Duration;

        // Distribution sanity check for seeded emotes (~20% Hello, ~35% GG)
        let hellos = (0..1000i64).filter(|&s| bot_emote_roll(s, 1, 0x4845_4C4C) < 20).count();
        let ggs = (0..1000i64).filter(|&s| bot_emote_roll(s, 1, 0x4747_4747) < 35).count();
        assert!((140..=260).contains(&hellos), "expected ~20% hello rate, got {hellos}/1000");
        assert!((280..=420).contains(&ggs), "expected ~35% gg rate, got {ggs}/1000");

        // Find a seed that deterministically triggers opening Hello for seat 1
        let hello_seed = (0..200i64).find(|&s| bot_emote_roll(s, 1, 0x4845_4C4C) < 20).expect("hello seed");

        let bot_looks = json!({
            "avatar": "chandra",
            "sleeve": "rakdos",
            "playmat": "kaladesh",
            "frame": "gold",
            "title": "Pyromancer",
            "level": 27
        });
        let start = Start {
            game_id: "c05me71c-0000-0000-0000-000000000000".into(),
            seed: hello_seed,
            seats: vec![
                SeatStart {
                    player_id: "p-human".into(),
                    name: "Alice".into(),
                    human: true,
                    deck: vec!["Mountain".to_string(); 40],
                    user_data: Some(json!({"avatarId": 5})),
                    ..SeatStart::default()
                },
                SeatStart {
                    player_id: "p-bot".into(),
                    name: "Kira".into(),
                    human: false,
                    deck: vec!["Mountain".to_string(); 40],
                    user_data: Some(bot_looks.clone()),
                    ..SeatStart::default()
                },
            ],
            rules: TableRules { bot_emotes: true, ..TableRules::default() },
            timer: crate::Timer::default(),
            chooser: Some("p-bot".into()),
            record: None,
            replay: None,
            log_to: None,
            drop_stale: false,
            prelude: None,
            lines: false,
            allow_unverified: true,
        };
        // Also verify record round-trip preserves bot userData
        let rec_json = crate::record::start_json(&start);
        let rec_back = crate::record::start_of(&rec_json).expect("start_of round-trip");
        assert_eq!(rec_back.seats[1].user_data, Some(bot_looks.clone()));

        let db = Arc::new(playmat_engine::cards());
        let game = HostedGame::start(start, db).expect("start hosted game");
        game.call(Call::Join);

        let mut saw_cosmetics = false;
        let mut saw_hello = false;
        for _ in 0..80 {
            let e: Event = game.events.recv_timeout(Duration::from_secs(30)).expect("event");
            if e.method == "GAME_INIT" || e.method == "GAME_UPDATE" {
                let players = e.data["players"].as_array().expect("players");
                let bot = players.iter().find(|p| p["name"] == "Kira").expect("bot player");
                assert_eq!(bot["userData"]["avatar"], json!("chandra"));
                assert_eq!(bot["userData"]["sleeve"], json!("rakdos"));
                assert_eq!(bot["userData"]["playmat"], json!("kaladesh"));
                assert_eq!(bot["userData"]["frame"], json!("gold"));
                assert_eq!(bot["userData"]["title"], json!("Pyromancer"));
                assert_eq!(bot["userData"]["level"], json!(27));
                assert_eq!(bot["userData"]["avatarId"], json!(0));
                saw_cosmetics = true;
            }
            if e.method == "GAME_ASK" {
                // Keep opening hand so game reaches Turn 1 and triggers opening Hello
                game.call(Call::Bool(false));
            }
            if e.method == "CHATMESSAGE"
                && e.data["messageType"] == json!("TALK")
                && e.data["username"] == json!("Kira")
                && e.data["message"] == json!("Hello")
            {
                saw_hello = true;
                break;
            }
            if e.method == "GAME_SELECT" && saw_cosmetics && saw_hello {
                break;
            }
        }
        game.call(Call::Quit);
        let _ = game.join();
        assert!(saw_cosmetics, "bot cosmetics must appear in client game view userData");
        assert!(saw_hello, "bot should emit opening Hello CHATMESSAGE with TALK type");
    }

    #[test]
    fn brawl_and_commander_game_types_start_cleanly() {
        use super::{Call, Host, HostedGame, SeatStart, Start};
        use std::sync::mpsc::channel;
        use std::time::Duration;

        let db = Arc::new(playmat_engine::cards());

        // 1. Brawl Two Player Duel: commander zone enabled, no 21 commander damage rule
        let brawl_start = Start {
            game_id: "braw1000-0000-0000-0000-000000000000".into(),
            seed: 1,
            seats: vec![
                SeatStart {
                    player_id: "b0".into(),
                    name: "Alice".into(),
                    human: true,
                    deck: vec!["Forest".to_string(); 59],
                    commanders: vec!["Isamaru, Hound of Konda".into()],
                    ..SeatStart::default()
                },
                SeatStart {
                    player_id: "b1".into(),
                    name: "Bot".into(),
                    human: false,
                    deck: vec!["Plains".to_string(); 59],
                    commanders: vec!["Isamaru, Hound of Konda".into()],
                    ..SeatStart::default()
                },
            ],
            rules: TableRules {
                starting_life: 25,
                free_mulligans: 1,
                game_type: Some("Brawl Two Player Duel".into()),
                ..TableRules::default()
            },
            timer: crate::Timer::default(),
            chooser: None,
            record: None,
            replay: None,
            log_to: None,
            drop_stale: false,
            prelude: None,
            lines: false,
            allow_unverified: true,
        };
        let (_c, ci) = channel();
        let (eo, _e) = channel();
        let h_brawl = Host::new(brawl_start, &db, "chat".into(), ci, eo, Default::default());
        assert!(h_brawl.game.commander_rules.enabled);
        assert!(!h_brawl.game.commander_rules.check_commander_damage);
        assert_eq!(h_brawl.game.player(0).life, 25);
        assert_eq!(h_brawl.game.command.len(), 2);

        // 2. Commander Two Player Duel: commander zone enabled + 21 commander damage
        let cmdr_2p = Start {
            game_id: "cmdr2p00-0000-0000-0000-000000000000".into(),
            seed: 2,
            seats: vec![
                SeatStart {
                    player_id: "c0".into(),
                    name: "Alice".into(),
                    human: true,
                    deck: vec!["Plains".to_string(); 99],
                    commanders: vec!["Isamaru, Hound of Konda".into()],
                    ..SeatStart::default()
                },
                SeatStart {
                    player_id: "c1".into(),
                    name: "Bot".into(),
                    human: false,
                    deck: vec!["Plains".to_string(); 99],
                    commanders: vec!["Isamaru, Hound of Konda".into()],
                    ..SeatStart::default()
                },
            ],
            rules: TableRules {
                starting_life: 40,
                free_mulligans: 1,
                game_type: Some("Commander Two Player Duel".into()),
                ..TableRules::default()
            },
            timer: crate::Timer::default(),
            chooser: None,
            record: None,
            replay: None,
            log_to: None,
            drop_stale: false,
            prelude: None,
            lines: false,
            allow_unverified: true,
        };
        let (_c, ci) = channel();
        let (eo, _e) = channel();
        let h_2p = Host::new(cmdr_2p, &db, "chat".into(), ci, eo, Default::default());
        assert!(h_2p.game.commander_rules.enabled);
        assert!(h_2p.game.commander_rules.check_commander_damage);
        assert_eq!(h_2p.game.player(0).life, 40);
        assert_eq!(h_2p.game.command.len(), 2);

        // 3. Commander Free For All (4-player pod: 1 human + 3 AI seats)
        let pod_seat = |idx: usize, name: &str, human: bool| SeatStart {
            player_id: format!("pod-{idx}"),
            name: name.into(),
            human,
            deck: vec!["Plains".to_string(); 99],
            commanders: vec!["Isamaru, Hound of Konda".into()],
            user_data: (!human).then(|| json!({"avatar": format!("bot-{idx}"), "level": 10 + idx})),
            ..SeatStart::default()
        };
        let cmdr_ffa = Start {
            game_id: "cmdrffa0-0000-0000-0000-000000000000".into(),
            seed: 3,
            seats: vec![
                pod_seat(0, "Alice", true),
                pod_seat(1, "Bot1", false),
                pod_seat(2, "Bot2", false),
                pod_seat(3, "Bot3", false),
            ],
            rules: TableRules {
                starting_life: 40,
                free_mulligans: 1,
                game_type: Some("Commander Free For All".into()),
                ends_when_humans_out: true,
                ai_pin: Some("hide=1+samples=2+mulligan_net=1".into()),
                ..TableRules::default()
            },
            timer: crate::Timer::default(),
            chooser: Some("pod-1".into()),
            record: None,
            replay: None,
            log_to: None,
            drop_stale: false,
            prelude: None,
            lines: false,
            allow_unverified: true,
        };
        let game = HostedGame::start(cmdr_ffa, db).expect("start 4-player Commander FFA");
        game.call(Call::Join);
        let init = game.events.recv_timeout(Duration::from_secs(30)).expect("GAME_INIT");
        assert_eq!(init.method, "GAME_INIT");
        let players = init.data["players"].as_array().expect("4 players");
        assert_eq!(players.len(), 4);
        assert_eq!(players[0]["life"], json!(40));
        assert_eq!(players[3]["userData"]["avatar"], json!("bot-3"));
        assert_eq!(players[3]["userData"]["level"], json!(13));
        game.call(Call::Quit);
        let _ = game.join();
    }

    #[test]
    fn skill_8_mythic_config_and_time_ms_integrate_cleanly_with_bot_pacing() {
        use super::{pacing_delay, BotPacing, BotThinkTier};
        use std::time::Duration;

        // TableRules with aiSkill: 8 resolves Mythic Boss config with net=mythic and time_ms=800
        let rules = TableRules::of(&json!({
            "aiSkill": 8,
            "botPacing": "natural",
            "smartConcede": true,
            "botEmotes": true
        }));
        let cfg = rules.ai_config().expect("skill 8 ai config");
        assert_eq!(cfg.net.as_deref(), Some("mythic"));
        assert_eq!(cfg.time_ms, 800);
        assert_eq!(cfg.leaf_blend, 1000);
        assert!(cfg.hide);

        // A 750-1100ms neural search subtracts elapsed compute time cleanly so BotPacing never double-waits
        let neural_elapsed = Duration::from_millis(800);
        assert_eq!(
            pacing_delay(BotPacing::Natural, BotThinkTier::RoutinePlay, 42, neural_elapsed),
            Duration::ZERO,
            "routine play target (250-450ms) must not add extra wait after 800ms neural search"
        );
        assert_eq!(
            pacing_delay(BotPacing::Fast, BotThinkTier::Complex, 42, neural_elapsed),
            Duration::ZERO,
            "fast complex target (200-350ms) must not add extra wait after 800ms neural search"
        );
        let nat_complex = pacing_delay(BotPacing::Natural, BotThinkTier::Complex, 42, neural_elapsed);
        assert!(
            nat_complex <= Duration::from_millis(600),
            "natural complex target (700-1400ms) minus 800ms compute leaves at most 600ms, got {nat_complex:?}"
        );
    }

    #[test]
    fn host_view_exposes_live_passed_flags_for_stack_priority_chips() {
        let (mut host, game) = run_of_triggers(false, 1);
        host.game = game;
        let player_by_name = |v: &serde_json::Value, name: &str| {
            v["players"].as_array().unwrap().iter().find(|p| p["name"] == name).expect("player present").clone()
        };

        // Initially no player has a standing pass flag set.
        let v = host.view(0);
        let p0 = player_by_name(&v, "Me");
        assert_eq!(p0["passedTurn"], false);
        assert_eq!(p0["passedUntilEndOfTurn"], false);
        assert_eq!(p0["passedUntilNextMain"], false);
        assert_eq!(p0["passedUntilStackResolved"], false);
        assert_eq!(p0["passedAllTurns"], false);
        assert_eq!(p0["passedUntilEndStepBeforeMyTurn"], false);

        // Seat 0 sets F10 (resolve stack) while stack is non-empty -> visible in seat 0's view.
        assert!(host.seats[0].passing.press("PASS_PRIORITY_UNTIL_STACK_RESOLVED", &host.game, 0));
        let v = host.view(0);
        let p0 = player_by_name(&v, "Me");
        assert_eq!(p0["passedUntilStackResolved"], true);
        assert_eq!(p0["passedAllTurns"], false);

        // Seat 0 switches to F9 -> passedAllTurns becomes true and passedUntilStackResolved clears.
        assert!(host.seats[0].passing.press("PASS_PRIORITY_UNTIL_MY_NEXT_TURN", &host.game, 0));
        let v = host.view(0);
        let p0 = player_by_name(&v, "Me");
        assert_eq!(p0["passedAllTurns"], true);
        assert_eq!(p0["passedUntilStackResolved"], false);

        // Cancel clears every flag in the view.
        assert!(!host.seats[0].passing.press("PASS_PRIORITY_CANCEL_ALL_ACTIONS", &host.game, 0));
        let v = host.view(0);
        let p0 = player_by_name(&v, "Me");
        assert_eq!(p0["passedAllTurns"], false);
        assert_eq!(p0["passedTurn"], false);
    }

    #[test]
    fn start_of_game_f9_with_inari_stops_does_not_skip_turn_1_main_phase_1() {
        use super::{Call, HostedGame, SeatStart, Start};
        use std::time::{Duration, Instant};
        let db = playmat_engine::cards();
        let inari_user_data = json!({
            "userSkipPrioritySteps": {
                "yourTurn": {
                    "upkeep": true, "draw": false, "main1": true,
                    "beforeCombat": false, "endOfCombat": false, "main2": true, "endOfTurn": true
                },
                "opponentTurn": {
                    "upkeep": true, "draw": false, "main1": true,
                    "beforeCombat": false, "endOfCombat": false, "main2": true, "endOfTurn": true
                },
                "stopOnAllEndPhases": true
            }
        });
        let start = Start {
            game_id: "inari-f9-test".into(),
            seed: 42,
            seats: vec![
                SeatStart {
                    player_id: "p0".into(),
                    name: "Inari".into(),
                    human: true,
                    deck: vec!["Forest".to_string(); 60],
                    user_data: Some(inari_user_data),
                    ..SeatStart::default()
                },
                SeatStart {
                    player_id: "p1".into(),
                    name: "Bot".into(),
                    human: false,
                    deck: vec!["Forest".to_string(); 60],
                    ..SeatStart::default()
                },
            ],
            rules: TableRules { ai_skill: Some(1), ..TableRules::default() },
            timer: crate::Timer::default(),
            chooser: Some("p0".into()),
            record: None,
            replay: None,
            log_to: None,
            drop_stale: true,
            prelude: None,
            lines: false,
            allow_unverified: true,
        };
        let game = HostedGame::start(start, std::sync::Arc::new(db)).expect("start game");
        game.call(Call::Join);

        let mut logs: Vec<String> = Vec::new();
        let mut kept_mulligan = false;
        let mut saw_turn1_upkeep = false;
        let mut saw_turn1_main1 = false;
        let deadline = Instant::now() + Duration::from_secs(30);

        while Instant::now() < deadline {
            let ev = game.events.recv_timeout(Duration::from_secs(10)).expect("game event");
            if ev.method == "CHATMESSAGE" {
                if let Some(msg) = ev.data["message"].as_str() {
                    logs.push(msg.to_string());
                }
            }
            if ev.method == "GAME_TARGET" {
                // Seat 0 chooses to go first so Turn 1 is "Turn 1 · You".
                let first_id = ev.data["targets"][0].as_str().expect("starting player target").to_string();
                game.call(Call::Uuid(Some(first_id)));
            }
            if ev.method == "GAME_ASK" && ev.data["options"]["webPrompt"].as_str() == Some("mulligan") {
                // Keep opening hand, then immediately queue F9 before Turn 1 starts.
                game.call(Call::Bool(false));
                game.call(Call::Action("PASS_PRIORITY_UNTIL_MY_NEXT_TURN".into(), None));
                kept_mulligan = true;
            }
            if ev.method == "GAME_SELECT" && kept_mulligan {
                let turn = ev.data["gameView"]["turn"].as_u64().unwrap_or(0);
                let step = ev.data["gameView"]["step"].as_str().unwrap_or("");
                let active = ev.data["gameView"]["activePlayerName"].as_str().unwrap_or("");
                if turn == 1 && active == "Inari" && step == "UPKEEP" && !saw_turn1_upkeep {
                    saw_turn1_upkeep = true;
                    // Pass Turn 1 Upkeep normally.
                    game.call(Call::Bool(false));
                } else if turn == 1 && active == "Inari" && step == "PRECOMBAT_MAIN" {
                    saw_turn1_main1 = true;
                    break;
                } else {
                    panic!("unexpected GAME_SELECT after start-of-game F9: turn={turn} active={active} step={step}");
                }
            }
        }

        assert!(saw_turn1_upkeep, "must stop at Turn 1 Upkeep with Inari stops");
        assert!(saw_turn1_main1, "must stop at Turn 1 Main Phase 1 instead of skipping straight to combat");
        assert!(
            logs.iter().any(|l| l.contains("skips Draw step")),
            "starting player still skips Turn 1 Draw step per rules: {logs:?}"
        );
        assert!(
            !logs.iter().any(|l| l.contains("skips attack")),
            "must NOT have skipped Main Phase 1 into Declare Attackers (`skips attack`): {logs:?}"
        );

        game.call(Call::Quit);
        let _ = game.join();
    }
}
