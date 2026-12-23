//! A Rust copy of a game Java hosts, kept in step answer by answer, so the Rust AI can play a seat of it
//! (docs/rust/Ai.md). Java is the game; this side follows.
//!
//! Java starts the copy from the game at its first priority (the same start as a shadow game), then, each time it
//! asks the AI's seat a question, sends what happened since: the other seat's answers (`DecisionLog` references) and
//! its trace (state fingerprints). The copy plays those answers, checks its own fingerprints against Java's, and when
//! it reaches the same question for the AI's seat, searches and sends back the answer as a `DecisionLog` reference.
//! Any difference (a fingerprint, who is asked, an answer that doesn't fit) ends the copy: Java plays on without it.
//!
//! The messages are JSON lines. Java sends `start` (once), `decision`, `trace`, `ask` and `end`; this side answers
//! `start` with `ready` (or `error`) and each `ask` with `answer` or `diverged`.

use crate::search::{Config, Table};
use playmat_engine::card::CardDb;
use playmat_engine::decide::{Answer, Decider, Query};
use playmat_engine::fingerprint;
use playmat_engine::replay::{reference, resolve, ShadowDecision, ShadowDeck, ShadowGame, ShadowStart};
use playmat_engine::rules;
use playmat_engine::state::{Game, Seat, Zone};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::{BufRead, Write};

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Message {
    Start {
        seat: Seat,
        start: ShadowStart,
        #[serde(default)]
        config: Option<ConfigJson>,
        /// the seat auto-chooses at level 2, as Java's AI players do (a human's default is 1)
        #[serde(default, rename = "autoTargetAll")]
        auto_target_all: bool,
        /// the other seat is asked at every priority (Java logs the passes its settings make)
        #[serde(default, rename = "everyPriority")]
        every_priority: bool,
        /// the other seat's `confirmEmptyManaPool`
        #[serde(default, rename = "poolCheck")]
        pool_check: Option<bool>,
        /// game log lines will come: keep the engine's to compare
        #[serde(default)]
        log: bool,
    },
    /// the prompt the other seat's client gets with its question now (`RustPrompts.prompt`)
    Prompt {
        prompt: Value,
    },
    /// a line of Java's game log (`RustPrompts.logLine`)
    Log {
        line: String,
    },
    Decision {
        #[serde(default)]
        asked: String,
        #[serde(flatten)]
        decision: ShadowDecision,
    },
    Trace {
        fp: String,
        /// the fingerprint's text (PLAYMAT_AI_DEBUG), to show a difference
        #[serde(default)]
        text: Option<String>,
    },
    Ask {
        #[serde(default)]
        question: String,
        /// recorded shadow question text (for pre-#642 Equip compatibility in shadow mirror tests)
        #[serde(default)]
        asked: String,
        /// Java's own answer, to follow instead of searching (replaying a recorded game through the copy)
        #[serde(default)]
        follow: Option<ShadowDecision>,
    },
    /// the other seat's view as its client gets it now, ids mapped (docs/rust/Views.md), and the players' names
    View {
        view: Value,
        #[serde(default)]
        names: Vec<String>,
        /// whether each seat's player is human (`PlayerView.isHuman`)
        #[serde(default)]
        humans: Vec<bool>,
    },
    End,
}

/// The other seat's views compared with this copy's: how many, how many differ, and by field path how many differ in it
#[derive(Default, Debug)]
pub struct ViewTally {
    pub compared: u64,
    pub differing: u64,
    pub fields: std::collections::BTreeMap<String, u64>,
    /// a field's first difference: where, Java's value and this copy's
    pub examples: std::collections::BTreeMap<String, String>,
}

impl ViewTally {
    fn add(&mut self, java: &Value, rust: &Value) {
        self.add_as("", java, rust)
    }

    /// a view or prompt compared, its fields named after `prefix`
    fn add_as(&mut self, prefix: &str, java: &Value, rust: &Value) {
        let d = playmat_engine::view::compare(java, rust);
        self.compared += 1;
        if d.is_empty() {
            return;
        }
        self.differing += 1;
        let mut seen = Vec::new();
        for x in &d {
            let field = format!("{}{}", prefix, playmat_engine::view::field_of(&x.path));
            if !seen.contains(&field) {
                *self.fields.entry(field.clone()).or_default() += 1;
                self.examples
                    .entry(field.clone())
                    .or_insert_with(|| format!("{}: Java {} | Rust {}", x.path, x.java, x.rust));
                seen.push(field);
            }
        }
    }

    /// a prompt the engine doesn't render yet: one that differs
    fn unrendered(&mut self, method: &str, example: String) {
        self.compared += 1;
        self.differing += 1;
        let field = format!("unrendered {method}");
        *self.fields.entry(field.clone()).or_default() += 1;
        self.examples.entry(field).or_insert(example);
    }

    /// the line Java's log gets: `views {"compared":n,"differing":m,"fields":{…},"examples":[…]}`: the 20 most common
    /// fields, and the first difference of the 10 most common
    pub fn report(&self) -> String {
        format!("views {}", self.json())
    }

    fn json(&self) -> Value {
        let mut top: Vec<(&String, &u64)> = self.fields.iter().collect();
        top.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let fields: serde_json::Map<String, Value> =
            top.iter().take(20).map(|(k, v)| ((*k).clone(), json!(v))).collect();
        let examples: Vec<&String> = top.iter().take(10).filter_map(|(k, _)| self.examples.get(*k)).collect();
        json!({"compared": self.compared, "differing": self.differing, "fields": fields, "examples": examples})
    }
}

/// The game log's lines compared, answer by answer: Java's (`lines.0`) and this copy's (`lines.1`), by how many
/// questions came before them
#[derive(Default, Debug)]
pub struct LogTally {
    pub lines: std::collections::BTreeMap<usize, (Vec<String>, Vec<String>)>,
    /// once counted: Java's lines compared, those this copy didn't write the same, by template the lines only Java
    /// wrote (`-`) and only this copy (`+`), with a first example
    pub compared: u64,
    pub differing: u64,
    pub fields: std::collections::BTreeMap<String, u64>,
    pub examples: std::collections::BTreeMap<String, String>,
}

impl LogTally {
    /// Counts the lines before question `upto` (where the copy left Java's game: what's after can't match)
    pub fn count(&mut self, upto: usize) {
        for (_, (java, mut rust)) in std::mem::take(&mut self.lines).into_iter().filter(|(k, _)| *k < upto) {
            for j in java {
                self.compared += 1;
                if let Some(i) = rust.iter().position(|r| *r == j) {
                    rust.remove(i);
                } else {
                    self.differing += 1;
                    self.note(format!("- {}", playmat_engine::log::template(&j)), j);
                }
            }
            for r in rust {
                self.note(format!("+ {}", playmat_engine::log::template(&r)), r);
            }
        }
    }

    fn note(&mut self, field: String, line: String) {
        *self.fields.entry(field.clone()).or_default() += 1;
        self.examples.entry(field).or_insert(line);
    }

    /// the line Java's log gets: `log {"compared":n,"differing":m,"fields":{…},"examples":[…]}`
    pub fn report(&self) -> String {
        let t = ViewTally {
            compared: self.compared,
            differing: self.differing,
            fields: self.fields.clone(),
            examples: self.examples.clone(),
        };
        format!("log {}", t.json())
    }
}

/// What a copy compared with Java's: the other seat's views and prompts, and the game log
#[derive(Default, Debug)]
pub struct Compared {
    pub views: ViewTally,
    pub prompts: ViewTally,
    pub log: LogTally,
}

#[derive(Deserialize, Default)]
struct ConfigJson {
    budget: Option<u64>,
    width: Option<usize>,
    #[serde(rename = "extraTurns")]
    extra_turns: Option<u32>,
}

/// Runs one game: reads Java's messages from `input`, writes answers to `out`, until Java ends the game, the copy
/// differs, or the input closes.
pub fn run(db: &CardDb, input: impl BufRead, out: impl Write) -> Result<(), String> {
    let mut compared = Compared::default();
    let result = run_counting(db, input, out, &mut compared);
    // the views, prompts and log lines compared, for the server's log and metrics
    eprintln!("{}", compared.views.report());
    eprintln!("prompts {}", compared.prompts.json());
    eprintln!("{}", compared.log.report());
    result
}

/// [`run`], with what it compared with Java's counted in `compared`
pub fn run_counting(
    db: &CardDb,
    input: impl BufRead,
    mut out: impl Write,
    compared: &mut Compared,
) -> Result<(), String> {
    let mut lines = input.lines();
    let first = lines.next().ok_or("no start message")?.map_err(|e| e.to_string())?;
    let (seat, start, cfg, auto_all, every, pool_check, log) = match serde_json::from_str::<Message>(&first) {
        Ok(Message::Start { seat, start, config, auto_target_all, every_priority, pool_check, log }) => {
            (seat, start, config.unwrap_or_default(), auto_target_all, every_priority, pool_check, log)
        }
        Ok(_) => return Err("the first message must be start".into()),
        Err(e) => return Err(format!("bad start message: {e}")),
    };
    let shadow = ShadowGame {
        version: 1,
        seed: 0,
        decks: Vec::<ShadowDeck>::new(),
        start,
        decisions: Vec::new(),
        questions: Vec::new(),
        trace: Vec::new(),
        views: Vec::new(),
        prompts: Vec::new(),
        log: Vec::new(),
        result: String::new(),
        turns: 0,
    };
    let mut game = match shadow.start_game(db) {
        Ok(g) => g,
        Err(e) => {
            send(&mut out, json!({"type": "error", "message": e}));
            return Err(e);
        }
    };
    if log {
        game.log = Some(Vec::new());
    }
    game.player_mut(seat).auto_target_all = auto_all;
    // the Java AI's seat (auto-targets at level 2): its pool always pays by itself
    game.player_mut(seat).no_stock = auto_all;
    let other = game.player_mut(game.opponent(seat));
    other.every_priority = every;
    other.no_pool_check = pool_check == Some(false);
    send(&mut out, json!({"type": "ready"}));
    let d = Config::default();
    let config = Config {
        budget: cfg.budget.unwrap_or(d.budget),
        width: cfg.width.unwrap_or(d.width),
        extra_turns: cfg.extra_turns.unwrap_or(d.extra_turns),
        ..d
    };
    let mut ai = vec![None, None];
    ai[seat] = Some(config);
    let mut mirror = Mirror {
        lines: Box::new(lines),
        out: Box::new(out),
        bot: seat,
        table: Table::new(ai),
        java: VecDeque::new(),
        rust: VecDeque::new(),
        last: None,
        texts: VecDeque::new(),
        rust_texts: VecDeque::new(),
        diverged: None,
        differs: None,
        ended: false,
        asked: 0,
        waiting: false,
        views: &mut compared.views,
        prompts: &mut compared.prompts,
        log: &mut compared.log,
        questions: 0,
        log_seen: 0,
        pending_line: None,
    };
    rules::play_from_priority(&mut game, &mut mirror, 0);
    // the engine's last lines, after the last question
    mirror.take_log(&game);
    if let Some(why) = mirror.diverged.clone() {
        // where, for the server's log
        let why = format!("turn {}, {:?}: {why}", game.turn, game.step);
        // the question Java is waiting on, if any, gets the news
        if !mirror.waiting {
            mirror.drain_to_ask();
        }
        let mut m = json!({"type": "diverged", "message": why});
        // a state that differs: Java's hash and this copy's text, so the server can log the lines that differ
        if let Some((java, rust)) = mirror.differs.take() {
            m["javaFp"] = json!(java);
            m["rustText"] = json!(rust);
        }
        mirror.send(m);
        // the lines up to the question where it left Java's game
        let upto = mirror.questions.saturating_sub(1);
        mirror.log.count(upto);
        return Err(why);
    }
    if !mirror.ended {
        mirror.send(json!({"type": "over"}));
        // Java's game ends a moment later: its last messages still find the process
        while let Some(Ok(line)) = mirror.lines.next() {
            match serde_json::from_str::<Message>(&line) {
                Ok(Message::End) => break,
                Ok(Message::Log { line }) => mirror.log.lines.entry(mirror.questions).or_default().0.push(line),
                // Java's game goes on where this one ended: a difference
                Ok(Message::Ask { .. }) => {
                    mirror.send(json!({"type": "over"}));
                    break;
                }
                _ => {}
            }
        }
    }
    mirror.log.count(usize::MAX);
    Ok(())
}

fn send(out: &mut dyn Write, v: Value) {
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

struct Mirror<'a> {
    lines: Box<dyn Iterator<Item = std::io::Result<String>> + 'a>,
    out: Box<dyn Write + 'a>,
    bot: Seat,
    table: Table,
    /// Java's fingerprints not yet compared, and this copy's
    java: VecDeque<String>,
    rust: VecDeque<String>,
    last: Option<String>,
    /// fingerprint texts, Java's (PLAYMAT_AI_DEBUG only) and this copy's
    texts: VecDeque<String>,
    rust_texts: VecDeque<String>,
    diverged: Option<String>,
    /// at a fingerprint that differs: Java's hash and this copy's text
    differs: Option<(String, String)>,
    ended: bool,
    asked: u64,
    /// Java is waiting on an answer this side couldn't give
    waiting: bool,
    views: &'a mut ViewTally,
    prompts: &'a mut ViewTally,
    log: &'a mut LogTally,
    /// the questions asked so far: a log line is counted with those before it
    questions: usize,
    /// the engine's log lines already counted
    log_seen: usize,
    /// one pushed-back input line when auto-confirming a 1-option hand ability for pre-#610 shadow traces
    pending_line: Option<String>,
}

impl Mirror<'_> {
    /// the engine's new log lines, after the questions so far
    fn take_log(&mut self, game: &Game) {
        if let Some(lines) = &game.log {
            for l in &lines[self.log_seen.min(lines.len())..] {
                self.log.lines.entry(self.questions).or_default().1.push(l.clone());
            }
            self.log_seen = lines.len();
        }
    }

    fn send(&mut self, v: Value) {
        send(&mut self.out, v);
    }

    fn differ(&mut self, why: String) {
        if self.diverged.is_none() {
            self.diverged = Some(why);
        }
    }

    fn compare(&mut self) {
        while let (Some(j), Some(r)) = (self.java.front(), self.rust.front()) {
            if j != r {
                let why = format!("the state differs from Java's at a trace point (Java {j}, Rust {r})");
                if let (Some(jt), Some(rt)) = (self.texts.front(), self.rust_texts.front()) {
                    eprintln!("--- Java\n{jt}--- Rust\n{rt}");
                }
                if let Some(rt) = self.rust_texts.front() {
                    self.differs = Some((j.clone(), rt.clone()));
                }
                self.differ(why);
                return;
            }
            self.java.pop_front();
            self.rust.pop_front();
            self.texts.pop_front();
            self.rust_texts.pop_front();
        }
    }

    /// Reads up to Java's next question (after the copy stopped), so a `diverged` answers it.
    fn drain_to_ask(&mut self) {
        if self.ended {
            return;
        }
        for line in self.lines.by_ref() {
            let Ok(line) = line else { return };
            match serde_json::from_str::<Message>(&line) {
                Ok(Message::Ask { .. }) => return,
                Ok(Message::End) => {
                    self.ended = true;
                    return;
                }
                _ => {}
            }
        }
    }
}

impl Decider for Mirror<'_> {
    fn answer(&mut self, game: &Game, seat: Seat, q: &Query) -> Answer {
        // Java's lines read while this question is asked come after the same answers as the engine's so far
        self.take_log(game);
        let at = self.questions;
        self.questions += 1;
        loop {
            if self.diverged.is_some() || self.ended {
                return Answer::Stop;
            }
            let line = match self.pending_line.take() {
                Some(line) => line,
                None => match self.lines.next() {
                    Some(Ok(line)) => line,
                    _ => {
                        self.ended = true;
                        return Answer::Stop;
                    }
                },
            };
            if std::env::var_os("PLAYMAT_AI_DEBUG").is_some() {
                let pool = game.player(seat).mana_pool;
                eprintln!("seat {seat} (pool {pool:?}) asked {q:?}; Java says {line}");
            }
            let msg = match serde_json::from_str::<Message>(&line) {
                Ok(m) => m,
                Err(e) => {
                    self.differ(format!("bad message {line:?}: {e}"));
                    return Answer::Stop;
                }
            };
            match msg {
                Message::Start { .. } => self.differ("a second start".into()),
                // (at the other seat's question, before its answer: this copy is asked the same now)
                Message::View { view, names, humans } => {
                    if seat != self.bot {
                        let names: Vec<&str> = names.iter().map(String::as_str).collect();
                        let mut rust = playmat_engine::view::game_view(game, seat, &names);
                        if let Some(Value::Array(players)) = rust.get_mut("players") {
                            for (p, human) in players.iter_mut().zip(&humans) {
                                p["isHuman"] = json!(human);
                            }
                        }
                        self.views.add(&view, &rust);
                    }
                }
                // (at the other seat's question too: the prompt it's asked with)
                Message::Prompt { prompt } => {
                    if seat != self.bot {
                        let method = prompt["method"].as_str().unwrap_or("?").to_string();
                        match playmat_engine::prompt::prompt_view(game, seat, q) {
                            Some(rust) => self.prompts.add_as(&format!("{method} "), &prompt, &rust),
                            None => {
                                let example = prompt["data"]["message"].as_str().unwrap_or("").to_string();
                                self.prompts.unrendered(&method, example)
                            }
                        }
                    }
                }
                Message::Log { line } => self.log.lines.entry(at).or_default().0.push(line),
                Message::End => self.ended = true,
                Message::Trace { fp, text } => {
                    if let Some(t) = text {
                        self.texts.push_back(t);
                    }
                    self.java.push_back(fp);
                    self.compare();
                }
                Message::Decision { asked, decision } => {
                    // which of several replacement effects applies first (Archon of Emeria's and a land's own "enters
                    // tapped", say): Java asks more often than the engine, which asks only where it owes the question;
                    // either order gives the same state, and a fingerprint shows it if not
                    let owed =
                        matches!(q, Query::Choice { message, .. } if message.starts_with("Choose a replacement"));
                    if !owed && decision.string.as_deref().is_some_and(replacement_key) {
                        continue;
                    }
                    // Pre-#610 shadow recordings skipped the 1-option picker for non-primary hand abilities;
                    // if the recorded decision is not that ability or a null-cancel, replay it on the next query.
                    if let Query::ChooseAbility { source, abilities } = q {
                        if abilities.len() == 1 && game.obj(*source).zone == playmat_engine::state::Zone::Hand {
                            let is_null_cancel = decision.seat == seat
                                && decision.target.is_none()
                                && decision.bool.is_none()
                                && decision.string.is_none()
                                && decision.integer.is_none()
                                && decision.mana_type.is_none();
                            let matches_ability = decision.seat == seat
                                && decode(game, &decision) == Some(Answer::Ability(*source, abilities[0]));
                            if !matches_ability && !is_null_cancel {
                                self.pending_line = Some(line);
                                return Answer::Ability(*source, abilities[0]);
                            }
                        }
                    }
                    // Pre-#642 shadow recordings auto-targeted EquipAbility when only one legal creature existed;
                    // if the recorded decision is not that target or a null-cancel, replay it on the next query.
                    if let Query::Target { players, objs, .. } = q {
                        let is_equip = game.stack.last().is_some_and(|i| {
                            i.ability.is_some_and(|(idx, _)| {
                                matches!(
                                    game.item_def(i).abilities.get(idx),
                                    Some(playmat_engine::card::AbilityDef::EquipAbility { .. })
                                )
                            })
                        });
                        if is_equip && players.is_empty() && objs.len() == 1 {
                            let not_pick_target = !asked.is_empty() && !asked.starts_with("PICK_TARGET");
                            let is_null_cancel = decision.seat == seat
                                && decision.target.is_none()
                                && decision.bool.is_none()
                                && decision.string.is_none()
                                && decision.integer.is_none()
                                && decision.mana_type.is_none();
                            let matches_target =
                                decision.seat == seat && decode(game, &decision) == Some(Answer::Obj(objs[0]));
                            if not_pick_target || (!matches_target && !is_null_cancel) {
                                self.pending_line = Some(line);
                                return Answer::Obj(objs[0]);
                            }
                        }
                    }
                    if seat == self.bot || decision.seat != seat {
                        self.differ(format!(
                            "Java has seat {}'s answer, but here seat {seat} is asked {q:?}",
                            decision.seat
                        ));
                        continue;
                    }
                    let Some(a) = decode(game, &decision) else {
                        self.differ(format!("Java's answer {decision:?} names nothing here ({q:?})"));
                        continue;
                    };
                    if !q.accepts(&a) {
                        self.differ(format!("Java's answer {a:?} doesn't fit {q:?}"));
                        continue;
                    }
                    self.table.record(game, q, &a);
                    return a;
                }
                Message::Ask { question, asked, follow } => {
                    if let Query::ChooseAbility { source, abilities } = q {
                        if abilities.len() == 1 && game.obj(*source).zone == playmat_engine::state::Zone::Hand {
                            let kind = question.split_whitespace().next().unwrap_or("");
                            let matches_live =
                                seat == self.bot && follow.is_none() && (kind.is_empty() || kind == "CHOOSE_ABILITY");
                            let matches_follow = seat == self.bot
                                && follow.as_ref().is_some_and(|d| {
                                    let is_null_cancel = d.target.is_none()
                                        && d.bool.is_none()
                                        && d.string.is_none()
                                        && d.integer.is_none()
                                        && d.mana_type.is_none();
                                    decode(game, d) == Some(Answer::Ability(*source, abilities[0])) || is_null_cancel
                                });
                            if !matches_live && !matches_follow {
                                self.pending_line = Some(line);
                                return Answer::Ability(*source, abilities[0]);
                            }
                        }
                    }
                    // Pre-#642 shadow recordings auto-targeted EquipAbility when only one legal creature existed.
                    if let Query::Target { players, objs, .. } = q {
                        let is_equip = game.stack.last().is_some_and(|i| {
                            i.ability.is_some_and(|(idx, _)| {
                                matches!(
                                    game.item_def(i).abilities.get(idx),
                                    Some(playmat_engine::card::AbilityDef::EquipAbility { .. })
                                )
                            })
                        });
                        if is_equip && players.is_empty() && objs.len() == 1 && follow.is_some() {
                            let not_pick_target = !asked.is_empty() && !asked.starts_with("PICK_TARGET");
                            let matches_follow = seat == self.bot
                                && follow.as_ref().is_some_and(|d| {
                                    let is_null_cancel = d.target.is_none()
                                        && d.bool.is_none()
                                        && d.string.is_none()
                                        && d.integer.is_none()
                                        && d.mana_type.is_none();
                                    decode(game, d) == Some(Answer::Obj(objs[0])) || is_null_cancel
                                });
                            if not_pick_target || !matches_follow {
                                self.pending_line = Some(line);
                                return Answer::Obj(objs[0]);
                            }
                        }
                    }
                    self.waiting = true;
                    if seat != self.bot {
                        self.differ(format!("Java asks the AI ({question}), but here seat {seat} is asked {q:?}"));
                        continue;
                    }
                    let kind = question.split_whitespace().next().unwrap_or("");
                    // a choice the engine doesn't ask (a color or type for mana paying a generic cost): Java takes its
                    // first option; if that changes anything, the next fingerprint differs
                    if kind == "CHOOSE_CHOICE" && !matches!(q, Query::Choice { .. }) && seat == self.bot {
                        self.waiting = false;
                        // the color of "any color" mana the engine made for the one color owed
                        let color = match game.any_color_made {
                            Some(c) if question.contains("[White, Blue, Black, Red, Green]") => {
                                ["White", "Blue", "Black", "Red", "Green"][c.index()]
                            }
                            _ => "",
                        };
                        self.send(json!({"type": "answer", "string": color}));
                        continue;
                    }
                    if let Some(want) = java_kind(q) {
                        if !kind.is_empty() && !want.contains(&kind) {
                            self.differ(format!("Java asks the AI {question}, but here it's asked {q:?}"));
                            continue;
                        }
                    }
                    self.asked += 1;
                    let a = match follow {
                        Some(d) => match decode(game, &d) {
                            Some(a) => {
                                self.table.record(game, q, &a);
                                // what the AI would send for it must name the same thing
                                if let Some(v) = encode(game, seat, q, &a) {
                                    let back: Option<ShadowDecision> =
                                        serde_json::from_value(json!({"seat": seat, "target": v.get("target"),
                                            "bool": v.get("bool"), "integer": v.get("integer"),
                                            "string": v.get("string"), "manaType": v.get("manaType")}))
                                        .ok();
                                    if back.as_ref().and_then(|b| decode(game, b)).as_ref() != Some(&a) {
                                        self.differ(format!(
                                            "{a:?} goes to Java as {v} and doesn't come back the same"
                                        ));
                                        continue;
                                    }
                                }
                                let mut v = serde_json::to_value(&d).unwrap_or_default();
                                v["type"] = json!("answer");
                                self.waiting = false;
                                self.send(v);
                                return a;
                            }
                            None => {
                                self.differ(format!("the answer to follow {d:?} names nothing here"));
                                continue;
                            }
                        },
                        None => self.table.answer(game, seat, q),
                    };
                    match encode(game, seat, q, &a) {
                        Some(v) => {
                            self.waiting = false;
                            self.send(v)
                        }
                        None => {
                            self.differ(format!("no way to tell Java the answer {a:?} to {q:?}"));
                            continue;
                        }
                    }
                    return a;
                }
            }
        }
    }

    fn traced(&mut self, game: &Game) {
        if self.diverged.is_some() {
            return;
        }
        let text = fingerprint::text(game);
        let hash = fingerprint::hash_text(&text);
        if self.last.as_ref() == Some(&hash) {
            return;
        }
        self.rust_texts.push_back(text);
        self.last = Some(hash.clone());
        self.rust.push_back(hash);
        self.compare();
    }

    fn stopped(&self) -> bool {
        self.diverged.is_some() || self.ended
    }
}

/// The Java dialogs (`PlayerQueryEvent.QueryType`) a question can be; None: not checked
fn java_kind(q: &Query) -> Option<&'static [&'static str]> {
    Some(match q {
        Query::Priority { .. } | Query::Attackers { .. } | Query::Blockers { .. } => &["SELECT"],
        Query::PlayMana { .. } => &["PLAY_MANA"],
        Query::Target { .. } | Query::Cards { .. } => &["PICK_TARGET"],
        Query::YesNo { .. } => &["ASK"],
        Query::ChooseAbility { .. } => &["CHOOSE_ABILITY"],
        Query::ChooseMode { .. } => &["CHOOSE_MODE"],
        Query::Choice { .. } => &["CHOOSE_CHOICE"],
        Query::Amount { .. } => &["AMOUNT", "PLAY_X_MANA"],
        Query::MultiAmount { .. } => &["MULTI_AMOUNT"],
        _ => return None,
    })
}

/// A key of Java's replacement-effect choice: the effect's id and the source's, both UUIDs
fn replacement_key(s: &str) -> bool {
    let uuid = |p: &str| p.len() == 36 && p.chars().all(|c| c == '-' || c.is_ascii_hexdigit());
    s.split_once('_').is_some_and(|(a, b)| uuid(a) && uuid(b))
}

/// A Java answer as the engine's
pub fn decode(game: &Game, d: &ShadowDecision) -> Option<Answer> {
    Some(if let Some(r) = &d.target {
        resolve(game, r)?
    } else if let Some(s) = &d.string {
        Answer::Text(s.clone())
    } else if let Some(i) = d.integer {
        Answer::Int(i)
    } else if let Some(m) = &d.mana_type {
        Answer::ManaType(m.clone())
    } else {
        Answer::Bool(d.bool.unwrap_or(false))
    })
}

/// The engine's answer as a Java `DecisionLog` answer (`{"type":"answer", target|bool|integer|string|manaType}`)
pub fn encode(game: &Game, seat: Seat, _q: &Query, a: &Answer) -> Option<Value> {
    let v = match a {
        Answer::Bool(b) => json!({"bool": b}),
        Answer::Int(i) => json!({"integer": i}),
        Answer::Text(s) => json!({"string": s}),
        Answer::ManaType(m) => json!({"manaType": m}),
        Answer::Player(p) => json!({"target": format!("P{p}")}),
        Answer::Obj(o) => {
            let r = reference(game, *o);
            if r.starts_with('?') {
                return None;
            }
            json!({"target": r})
        }
        Answer::Ability(o, k) => {
            let r = reference(game, *o);
            if r.starts_with('?') {
                return None;
            }
            let room = !game.obj(*o).def.room.is_empty()
                && (game.obj(*o).zone == Zone::Hand
                    || (game.obj(*o).def.aftermath && game.obj(*o).zone == Zone::Graveyard));
            // (a back face's abilities numbered after its spell ability, as `replay` reads them)
            let k = if room { *k } else { k + game.obj(*o).java_ability_offset() };
            json!({"target": format!("{r}{}{k}", if room { "h" } else { "a" })})
        }
        Answer::Trigger(i) => json!({"target": format!("T{seat}.{i}")}),
        Answer::Mode(k) => json!({"target": format!("S0sm{k}")}),
        Answer::ModeDone => json!({"target": "MD"}),
        Answer::ModeCancel => json!({"target": "MC"}),
        Answer::Unknown | Answer::Stop => return None,
    };
    let mut v = v;
    v["type"] = json!("answer");
    Some(v)
}
