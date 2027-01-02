//! The search: each question the AI's seat is asked, it tries every sensible answer on a copy of the game, plays each
//! copy on to the end of the turn with the quick answers (`Policy`) for both seats, and keeps the answer whose game
//! scores best (`eval`). Copies are cheap (the engine's state is shared until changed), so this is a lot of whole
//! turns per decision instead of a deep tree of single actions.
//!
//! A copy can only be resumed where the engine asks `Query::Priority` (`rules::play_from_priority_question`), so the
//! table keeps the game as it was at the last priority question and every answer given since: a copy replays those
//! answers to get back to the question being searched.

use crate::decision::{Choice, Decision, DecisionPolicy, Hidden, PolicyKind, Root};
use crate::eval;
use crate::policy::{Policy, Repeats};
use playmat_engine::decide::{Answer, Decider, Query};
use playmat_engine::state::{Game, Seat, Zone};

/// Monotonic timer that never panics on `wasm32-unknown-unknown` (where `std::time::Instant::now` traps).
struct Timer {
    #[cfg(not(target_arch = "wasm32"))]
    start: std::time::Instant,
}

impl Timer {
    #[inline]
    fn start() -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            start: std::time::Instant::now(),
        }
    }

    #[inline]
    fn elapsed_nanos(&self) -> u128 {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.start.elapsed().as_nanos()
        }
        #[cfg(target_arch = "wasm32")]
        {
            0
        }
    }
}

#[derive(Clone, Debug)]
pub struct Config {
    /// answers a search may spend in its playouts, over all its candidates
    pub budget: u64,
    /// most candidates tried per question (the quick answer's pick first)
    pub width: usize,
    /// turns a playout goes past the current one (0: to the end of this turn)
    pub extra_turns: u32,
    /// answers one playout may give before it's cut off
    pub playout_cap: u64,
    /// who answers the seat's decisions (`PLAYMAT_AI_POLICY`)
    pub policy: PolicyKind,
    /// threads a search may use (`Mcts`; `PLAYMAT_AI_THREADS`)
    pub threads: usize,
    /// playouts start from hands and libraries sampled from what the seat can't see (`hidden`), not the real game
    pub hide: bool,
    /// playouts per candidate (each on its own sample when `hide`), spent by sequential halving
    pub samples: usize,
    /// the playouts' quick answers: 1 the first ones, 2 with instant-speed play and abilities (`policy`)
    pub playout: u8,
    /// the score: 1 Java's `GameStateEvaluator2`, 2 the one fitted to game results (`eval::fitted`)
    pub eval: u8,
    /// attacks and blocks chosen as whole plans (`combat`), not one creature at a time
    pub plans: bool,
    /// keep or mulligan by playing sample hands out (`mulligan`), not by counting lands
    pub mulligan_sim: bool,
    /// chance per thousand that a searched question gets a random candidate instead (lower skill levels; 0 never)
    pub blunder: u32,
    /// the network a `net` or `netsearch` policy, or `eval` 3, uses: a `.pmnet` path, `None` the built-in one
    pub net: Option<String>,
    /// the network policy's temperature, per thousand: 0 always its best answer, 1000 a sample of its policy
    pub temp: u32,
    /// `netsearch`: how far the searched values move the network's policy, per thousand (`selfplay::NetSearch`)
    pub eta: u32,
    /// a network (`.pmnet` path, or `builtin`) that answers the playouts' questions instead of the quick answers;
    /// `None` the quick answers
    pub rollout: Option<String>,
    /// `gumbel`: how many candidates the search plays out (the likelier ones under Gumbel-top-k)
    pub consider: usize,
    /// `ismcts`: PUCT's exploration constant, per thousand
    pub cpuct: u32,
    /// `ismcts`: at most this many iterations (playouts) a decision, whatever the budget
    pub iters: u32,
    /// Forge-inspired AI playbook id (`profile:<arch>` or `<format>/<deck>`), `None` for generic heuristics
    pub playbook: Option<String>,
    /// `ismcts`: weight per thousand on the expanded leaf's neural value vs rollout eval (0: rollout only, 1000: pure value-leaf, no rollout)
    pub leaf_blend: u32,
    /// `ismcts`: use Gumbel-top-k sequential halving at the root and completed-Q policy targets
    pub gumbel_root: bool,
    /// apply `temp` only on turns `<= temp_turn` (0: apply on all turns)
    pub temp_turn: u32,
    /// `ismcts`: optional wall-clock cap in ms per decision (0: disabled, deterministic iteration count)
    pub time_ms: u32,
    /// `ismcts` + `gumbel_root`: Q-value scaling factor `c_scale` per thousand (default 250 -> 0.25)
    pub c_scale: u32,
    /// `ismcts` + `gumbel_root`: root-parallel determinization worker threads (1 = sequential; >1 = parallel across worlds)
    pub par: u32,
    /// `ismcts` + `gumbel_root`: independent tree per determinized world (eliminates strategy fusion even at par=1)
    pub multi_tree: bool,
    /// `ismcts` + pure value-leaf: use cached neural policy (not heuristic `quick`) while resolving mid-combat/stack quiescence
    pub quiesce_net: bool,
    /// keep/mulligan and London bottom using the neural value head (`net.state`) instead of heuristic/goldfish rules
    pub mulligan_net: bool,
    /// Phase 3: top-K multiset Rao-Blackwellized belief resampling over 6*k proposals
    pub belief_ms: bool,
    /// Phase 3: belief-conditioned entropic/counterfactual risk blend at root (0 = off, 1..500 = alpha/1000)
    pub cfr_root: u32,
    /// Phase 3: intra-tree Virtual-Loss batch size for GPU/batched leaf evaluation (1 = sequential, 4..16 = batched)
    pub vloss: usize,
    /// Phase 3: saddle-point Regret-Matching+ adversarial belief tilting at root
    pub rm_root: bool,
    /// external decider endpoint (`tcp://host:port[?obs=1]` or `cmd:<command>`) for `PolicyKind::External`
    pub external: Option<String>,
    /// Pre-Phase-4: exact MCTS-Solver proven terminal win/loss propagation (undiluted by stale shallow visits)
    pub solver: bool,
    /// Pre-Phase-4: Leela/KataGo Node-Value FPU (use node.v_eval instead of visited-kid average wsum/visited)
    pub fpu_vnode: bool,
    /// Pre-Phase-4: logarithmic dynamic c_puct(N) = cpuct * (1 + ln((N + 197) / 196))
    pub cpuct_dyn: bool,
    /// Pre-Phase-4: Bayesian pass-history belief reweighting when opp holds >= 2 untapped lands
    pub belief_pass: bool,
    /// KataGo forced playouts / self-play exploration factor (0 = off; e.g. 200 = k=2.0 when temp > 0)
    pub forced_k: u32,
    pub threat_w: u32,
    /// Progressive determinization schedule across sequential halving rounds (half worlds in early rounds, full worlds in final half)
    pub prog_worlds: bool,
    /// Per-action neural Q initialization (`TxV2` `act_q`) centered zero-mean advantage added to node FPU on unvisited children
    pub act_q_fpu: bool,
    /// Sharpness-guided dynamic iteration budgeting across trivial vs tactical/stack/combat decisions
    pub dyn_iters: bool,
}

impl Default for Config {
    /// The settings `PLAYMAT_AI_POLICY` and `PLAYMAT_AI_THREADS` (default: playouts, and up to 4 threads) apply here
    fn default() -> Self {
        let threads = std::env::var("PLAYMAT_AI_THREADS")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get().min(4)));
        let policy = PolicyKind::from_env();
        // the network's search as measured (#390 Track B): on samples of what the seat can't see, scored by the
        // network's value
        let netsearch = matches!(policy, PolicyKind::NetSearch | PolicyKind::Gumbel | PolicyKind::Ismcts);
        let hide_default = netsearch || policy == PolicyKind::External;
        Config {
            budget: 6000,
            width: 12,
            // one turn past this one, the v2 playouts and the fitted score: each SPRT-accepted on constructed-2
            // (#390; docs/rust/Ai.md)
            extra_turns: 1,
            playout_cap: 1500,
            policy,
            threads: threads.max(1),
            hide: hide_default,
            samples: if netsearch { 4 } else { 1 },
            playout: 2,
            eval: if netsearch { 3 } else { 2 },
            plans: false,
            mulligan_sim: false,
            blunder: 0,
            net: None,
            temp: 0,
            eta: 10_000,
            rollout: None,
            consider: 4,
            cpuct: 300,
            iters: 256,
            playbook: None,
            leaf_blend: 0,
            gumbel_root: false,
            temp_turn: 0,
            time_ms: 0,
            c_scale: 250,
            par: 1,
            multi_tree: false,
            quiesce_net: false,
            mulligan_net: false,
            belief_ms: false,
            cfr_root: 0,
            vloss: 1,
            rm_root: false,
            external: std::env::var("PLAYMAT_EXT_URL").ok(),
            solver: false,
            fpu_vnode: false,
            cpuct_dyn: false,
            belief_pass: false,
            forced_k: 0,
            threat_w: 0,
            prog_worlds: false,
            act_q_fpu: false,
            dyn_iters: false,
        }
    }
}

/// One searched decision, for the bench
#[derive(Clone, Debug)]
pub struct DecisionStat {
    pub game: usize,
    pub seat: Seat,
    pub turn: u32,
    pub kind: &'static str,
    pub nanos: u128,
    pub nodes: u64,
    pub options: usize,
    pub permanents: usize,
}

/// A seat's decider and the config kind it was built from (`None` when set with `set_policy`).
type SeatDecider = (Option<PolicyKind>, Box<dyn DecisionPolicy>);

/// Answers both seats of a game: searched for AI seats, quick for the others (`ai[seat] == None`).
pub struct Table {
    pub ai: Vec<Option<Config>>,
    policy: Vec<Policy>,
    repeats: Repeats,
    /// each seat's decider, built from its config's `policy` (or set with `set_policy`)
    deciders: Vec<Option<SeatDecider>>,
    /// the game at the last priority question, and the answers since
    snapshot: Option<Game>,
    since: Vec<Answer>,
    /// what each seat has seen, for searches that sample what they can't (`Config::hide`)
    hidden: Vec<Hidden>,
    /// each seat's combat plan still to give (`Config::plans`)
    plan: Vec<std::collections::VecDeque<Answer>>,
    pub stats: Vec<DecisionStat>,
    pub answers: u64,
    /// the game stops after this many answers (a guard against a game that never ends)
    pub max_answers: u64,
    /// optional per-game wall-clock deadline (`PLAYMAT_GAME_TIMEOUT_SECS`)
    pub deadline: Option<std::time::Instant>,
    /// optional per-stretch/per-turn AI thinking deadline set by the host for live games
    pub turn_deadline: Option<std::time::Instant>,
    stop: bool,
}

impl Table {
    pub fn new(ai: Vec<Option<Config>>) -> Table {
        let n = ai.len();
        let policy = ai
            .iter()
            .map(|c| {
                let v = c.as_ref().map_or(1, |c| c.playout);
                let pb = c.as_ref().and_then(|c| crate::playbook::resolve(c.playbook.as_deref()));
                Policy::with_playbook(v, pb)
            })
            .collect();
        Table {
            hidden: (0..n).map(Hidden::new).collect(),
            plan: vec![Default::default(); n],
            ai,
            policy,
            repeats: Repeats::default(),
            deciders: (0..n).map(|_| None).collect(),
            snapshot: None,
            since: Vec::new(),
            stats: Vec::new(),
            answers: 0,
            max_answers: 200_000,
            #[cfg(not(target_arch = "wasm32"))]
            deadline: std::env::var("PLAYMAT_GAME_TIMEOUT_SECS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|&secs| secs > 0)
                .map(|secs| std::time::Instant::now() + std::time::Duration::from_secs(secs)),
            #[cfg(target_arch = "wasm32")]
            deadline: None,
            turn_deadline: None,
            stop: false,
        }
    }

    /// Has `policy` answer `seat`'s decisions instead of the one its config names (a Jev, LLM or ONNX decider).
    /// The seat still needs a config: it gives the policy its budget and width.
    pub fn set_policy(&mut self, seat: Seat, policy: Box<dyn DecisionPolicy>) {
        self.deciders[seat] = Some((None, policy));
    }

    /// The name of the policy answering `seat`'s decisions, `None` for a seat on the quick answers alone
    pub fn policy_name(&self, seat: Seat) -> Option<String> {
        let cfg = self.ai.get(seat).cloned().flatten()?;
        Some(match self.deciders.get(seat).and_then(|d| d.as_ref()) {
            Some((None, p)) => p.name().to_string(),
            _ => cfg.policy.name().to_string(),
        })
    }

    /// Whether the game was cut off by `max_answers` or `deadline`
    pub fn stopped_early(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.stop || self.deadline.is_some_and(|dl| std::time::Instant::now() >= dl)
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.stop
        }
    }

    /// Notes an answer given by someone else (a mirrored game's other seat), so later searches can replay it.
    pub fn record(&mut self, game: &Game, q: &Query, a: &Answer) {
        self.observe(game);
        if matches!(q, Query::Priority { .. }) {
            self.snapshot = Some(playout_copy(game));
            self.since.clear();
            self.repeats.clear();
        }
        self.since.push(a.clone());
    }

    /// Takes back the last answer this table gave: the host gives others in its place first (a Career opponent's
    /// personality adds attackers), then this one, each noted with `record`, so the table's line stays the game's
    pub fn take_back(&mut self) -> Option<Answer> {
        self.since.pop()
    }

    /// Notes what the seats that search on samples see now
    fn observe(&mut self, game: &Game) {
        for (seat, cfg) in self.ai.iter().enumerate() {
            if cfg.as_ref().is_some_and(|c| c.hide) {
                self.hidden[seat].observe(game);
            }
        }
    }

    /// The AI's answer for `seat` (searched when the seat has a config), without recording it.
    pub fn decide(&mut self, game: &Game, seat: Seat, q: &Query) -> Answer {
        if matches!(q, Query::Priority { .. }) {
            self.snapshot = Some(playout_copy(game));
            self.since.clear();
        }
        let filtered;
        let q = match q {
            Query::Priority { playable } => {
                let pol = &mut self.policy[seat];
                filtered = Query::Priority { playable: pol.playable(game, seat, playable) };
                &filtered
            }
            _ => q,
        };
        let quick = match q {
            Query::Priority { playable } => self.policy[seat].priority(game, seat, playable),
            _ => self.policy[seat].answer(game, seat, q),
        };
        let chosen = self.search(game, seat, q, quick);
        if matches!(q, Query::Priority { .. }) {
            self.policy[seat].played(&chosen);
        }
        chosen
    }

    fn search(&mut self, game: &Game, seat: Seat, q: &Query, quick: Answer) -> Answer {
        let Some(mut cfg) = self.ai.get(seat).cloned().flatten() else { return quick };
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dl) = self.turn_deadline {
            let rem_ms = dl.saturating_duration_since(std::time::Instant::now()).as_millis() as u64;
            if rem_ms < 50 {
                return quick;
            }
            let cap_ms = rem_ms.min(u32::MAX as u64) as u32;
            cfg.time_ms = if cfg.time_ms == 0 { cap_ms } else { cfg.time_ms.min(cap_ms) };
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dl) = self.deadline {
            let rem_ms = dl.saturating_duration_since(std::time::Instant::now()).as_millis() as u64;
            if rem_ms < 4_000 {
                return quick;
            }
            if rem_ms < 90_000 {
                let cap_ms = (rem_ms / 28).clamp(15, 2500) as u32;
                cfg.time_ms = if cfg.time_ms == 0 { cap_ms } else { cfg.time_ms.min(cap_ms) };
            }
        }
        // In live games (time_ms > 0), bound multiplayer search and off-turn empty-stack priority probes.
        if cfg.time_ms > 0 {
            if game.players.len() > 2 {
                cfg.extra_turns = 0;
                cfg.budget = cfg.budget.min(1200);
                cfg.playout_cap = cfg.playout_cap.min(400);
            }
            if matches!(q, Query::Priority { .. }) && game.active != Some(seat) && game.stack.is_empty() {
                cfg.time_ms = cfg.time_ms.min(350);
                cfg.width = cfg.width.min(4);
                cfg.budget = cfg.budget.min(400);
                cfg.extra_turns = 0;
            }
        }
        let combat = matches!(q, Query::Attackers { .. } | Query::Blockers { .. } | Query::BlockTarget { .. });
        let picking_attack_defender = matches!(q, Query::Target { .. })
            && game.step == Some(playmat_engine::state::Step::DeclareAttackers)
            && game.stack.is_empty();
        if !combat && !picking_attack_defender {
            self.plan[seat].clear();
        } else if combat {
            if let Some(a) = self.plan[seat].pop_front() {
                return a;
            }
        }
        if cfg.plans && cfg.policy == PolicyKind::Playouts && !matches!(q, Query::BlockTarget { .. }) {
            if let Some(a) = self.plan_combat(game, seat, q, &quick, &cfg) {
                return a;
            }
        }
        let candidates = candidates(game, seat, q, &quick, cfg.width);
        if candidates.len() < 2 {
            return candidates.into_iter().next().unwrap_or(quick);
        }
        // a lower skill's mistakes: now and then a candidate at random instead of the search (never a payment)
        if cfg.blunder > 0 && !matches!(q, Query::PlayMana { .. }) {
            let r = self.roll();
            if r % 1000 < cfg.blunder as u64 {
                return candidates[(r >> 10) as usize % candidates.len()].clone();
            }
        }
        let hidden = cfg.hide.then(|| self.hidden[seat].clone());
        let root = self.snapshot.clone().map(|snapshot| Root {
            snapshot,
            since: self.since.clone(),
            hidden,
            playout: cfg.playout,
            rollout: cfg.rollout.as_ref().map(|p| crate::net::of(&Some(p.clone()))),
            seat,
            playbook: crate::playbook::resolve(cfg.playbook.as_deref()),
        });
        let slot = &mut self.deciders[seat];
        if !matches!(slot, Some((None, _))) && slot.as_ref().map(|(k, _)| *k) != Some(Some(cfg.policy)) {
            *slot = Some((Some(cfg.policy), cfg.policy.build(seat)));
        }
        let decider = &mut slot.as_mut().unwrap().1;
        let start = Timer::start();
        let d = Decision {
            game,
            seat,
            query: q,
            quick: &quick,
            candidates: &candidates,
            config: &cfg,
            root: root.as_ref(),
        };
        let choice = decider.decide(&d);
        let nodes = choice.as_ref().map_or(0, |c| c.nodes);
        self.stats.push(DecisionStat {
            game: 0,
            seat,
            turn: game.turn,
            kind: kind(q),
            nanos: start.elapsed_nanos(),
            nodes,
            options: candidates.len(),
            permanents: game.battlefield.len(),
        });
        match choice {
            Some(c) if q.accepts(&c.answer) => c.answer,
            _ => quick,
        }
    }
}

/// The default search: each candidate played to the end of the turn (`extra_turns` more) and the one whose game
/// scores best kept. With one sample of the real game (`samples` 1, no `hide`), each candidate is played once and
/// `budget` is split evenly over them. Otherwise each candidate is played on `samples` copies on average, spent by
/// sequential halving (every candidate on the same first copies, then the better half on more, and so on), and
/// scores are averaged as values in 0..1 (`eval::value`); the copies are samples of what the seat can't see when
/// `hide` is on.
pub struct Playouts;

impl DecisionPolicy for Playouts {
    fn name(&self) -> &str {
        "playouts"
    }

    fn decide(&mut self, d: &Decision) -> Option<Choice> {
        let root = d.root?;
        let cfg = d.config;
        let stop = d.game.turn + 1 + cfg.extra_turns;
        let k = d.candidates.len();
        let per = (cfg.budget / k as u64).clamp(50, cfg.playout_cap);
        #[cfg(not(target_arch = "wasm32"))]
        let deadline =
            (cfg.time_ms > 0).then(|| std::time::Instant::now() + std::time::Duration::from_millis(cfg.time_ms as u64));
        #[cfg(target_arch = "wasm32")]
        let deadline: Option<std::time::Instant> = None;
        if cfg.samples <= 1 && root.hidden.is_none() {
            let mut nodes = 0;
            let mut best = (i64::MIN, d.quick.clone());
            for c in d.candidates.iter() {
                if nodes >= cfg.budget {
                    break;
                }
                #[cfg(not(target_arch = "wasm32"))]
                if deadline.is_some_and(|dl| std::time::Instant::now() >= dl) {
                    break;
                }
                match root.play_out_until(c, per, stop, None, deadline) {
                    Ok(o) => {
                        nodes += o.nodes;
                        let score = eval::score_with(&o.game, d.seat, cfg);
                        if score > best.0 {
                            best = (score, c.clone());
                        }
                    }
                    Err(n) => nodes += n,
                }
            }
            return Some(Choice { answer: best.1, nodes });
        }
        let plans: Vec<Vec<Answer>> = d.candidates.iter().map(|c| vec![c.clone()]).collect();
        let (best, nodes) = sampled_until(root, d.game, d.seat, cfg, &plans, per, stop, deadline);
        Some(Choice { answer: d.candidates[best].clone(), nodes })
    }
}

/// Plays each plan (a candidate's answers in order) on `config.samples` copies on average by sequential halving, and
/// gives the best plan's index and the nodes spent. The copies are samples of what `seat` can't see when the root
/// has `hidden`, else the real game first and library shuffles after.
pub fn sampled(
    root: &Root,
    game: &Game,
    seat: Seat,
    cfg: &Config,
    plans: &[Vec<Answer>],
    per: u64,
    stop: u32,
) -> (usize, u64) {
    #[cfg(not(target_arch = "wasm32"))]
    let deadline =
        (cfg.time_ms > 0).then(|| std::time::Instant::now() + std::time::Duration::from_millis(cfg.time_ms as u64));
    #[cfg(target_arch = "wasm32")]
    let deadline: Option<std::time::Instant> = None;
    sampled_until(root, game, seat, cfg, plans, per, stop, deadline)
}

#[allow(clippy::too_many_arguments)]
fn sampled_until(
    root: &Root,
    game: &Game,
    seat: Seat,
    cfg: &Config,
    plans: &[Vec<Answer>],
    per: u64,
    stop: u32,
    deadline: Option<std::time::Instant>,
) -> (usize, u64) {
    let base = eval::score_with(game, seat, cfg);
    let seed = ((game.turn as u64) << 40) ^ ((root.since.len() as u64) << 16) ^ seat as u64 ^ 0x2545_f491;
    let samples = cfg.samples.max(1);
    let mut worlds: Vec<Option<Game>> = Vec::new();
    let mut world = |j: usize| -> Game {
        if worlds.len() <= j {
            worlds.resize(j + 1, None);
        }
        worlds[j]
            .get_or_insert_with(|| {
                if root.hidden.is_none() && j == 0 {
                    root.snapshot.clone()
                } else {
                    root.sample_or_shuffle(seed ^ (j as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15))
                }
            })
            .clone()
    };
    let budget = cfg.budget * samples as u64;
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
    let mut expired = false;
    halving(plans.len(), samples, budget, |i, j| {
        #[cfg(not(target_arch = "wasm32"))]
        if expired || deadline.is_some_and(|dl| std::time::Instant::now() >= dl) {
            expired = true;
            return None;
        }
        #[cfg(target_arch = "wasm32")]
        let _ = expired;
        let g = world(j);
        match root.play_on_until(g, &plans[i], per, stop, deadline) {
            Ok(o) => Some((eval::value_with(&o.game, seat, base, cfg), o.nodes)),
            // When hide=1, never fall back to the unredeterminized real snapshot; retry one fresh sample instead.
            Err(_) if root.hidden.is_some() => {
                let retry =
                    root.sample(seed ^ ((i as u64 + 1).wrapping_mul(0x517c_c1b7_2722_0a95)) ^ ((j as u64 + 1) << 21));
                root.play_on(retry, &plans[i], per, stop)
                    .ok()
                    .map(|o| (eval::value_with(&o.game, seat, base, cfg), o.nodes))
            }
            // a sample the copy can't replay to the question: the real game instead
            Err(_) => {
                #[cfg(not(target_arch = "wasm32"))]
                if deadline.is_some_and(|dl| std::time::Instant::now() >= dl) {
                    expired = true;
                    return None;
                }
                root.play_on_until(root.snapshot.clone(), &plans[i], per, stop, deadline)
                    .ok()
                    .map(|o| (eval::value_with(&o.game, seat, base, cfg), o.nodes))
            }
        }
    })
}

/// Sequential halving over `k` candidates with about `samples` playouts each on average: every round gives the
/// candidates still in the same number of new samples (sample j is the same copy for all, so they're compared on the
/// same games), then keeps the better half by mean value. `play(i, j)` plays candidate i on sample j: its value and
/// nodes, or `None` when it can't be played (the candidate is out). Stops early once `budget` nodes are spent.
/// Returns the best candidate (the most sampled, then the best mean, then the first: the quick answer) and the nodes
/// spent.
pub fn halving(
    k: usize,
    samples: usize,
    budget: u64,
    mut play: impl FnMut(usize, usize) -> Option<(f64, u64)>,
) -> (usize, u64) {
    let mut sum = vec![0f64; k];
    let mut count = vec![0usize; k];
    let mut out = vec![false; k];
    let mut alive: Vec<usize> = (0..k).collect();
    let rounds = (usize::BITS - (k.max(2) - 1).leading_zeros()) as usize;
    let total = samples * k;
    let mut nodes = 0u64;
    let mut next = 0usize;
    'rounds: for _ in 0..rounds {
        let n = (total / (rounds * alive.len())).max(1);
        for j in next..next + n {
            for &i in &alive {
                if out[i] {
                    continue;
                }
                match play(i, j) {
                    Some((v, used)) => {
                        sum[i] += v;
                        count[i] += 1;
                        nodes += used.max(1);
                    }
                    None => out[i] = true,
                }
                if nodes >= budget {
                    break 'rounds;
                }
            }
        }
        next += n;
        alive.retain(|i| !out[*i] && count[*i] > 0);
        if alive.len() <= 1 {
            break;
        }
        let mean = |i: usize| sum[i] / count[i] as f64;
        alive.sort_by(|a, b| mean(*b).total_cmp(&mean(*a)).then(a.cmp(b)));
        alive.truncate(alive.len().div_ceil(2));
        alive.sort();
    }
    let best = (0..k)
        .filter(|i| !out[*i] && count[*i] > 0)
        .max_by(|a, b| {
            let (ma, mb) = (sum[*a] / count[*a] as f64, sum[*b] / count[*b] as f64);
            count[*a].cmp(&count[*b]).then(ma.total_cmp(&mb)).then(b.cmp(a))
        })
        .unwrap_or(0);
    (best, nodes)
}

impl Table {
    /// A random number for `blunder`, the same sequence for the same game
    fn roll(&mut self) -> u64 {
        let mut z = self.answers.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xB1_0DE5;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Searches whole attacks or blocks (`combat::plans`) and keeps the best plan's later answers to give next
    fn plan_combat(&mut self, game: &Game, seat: Seat, q: &Query, quick: &Answer, cfg: &Config) -> Option<Answer> {
        let plans = crate::combat::plans(game, q, quick)?;
        if plans.len() < 2 {
            return None;
        }
        let root = Root {
            snapshot: self.snapshot.clone()?,
            since: self.since.clone(),
            hidden: cfg.hide.then(|| self.hidden[seat].clone()),
            playout: cfg.playout,
            rollout: cfg.rollout.as_ref().map(|p| crate::net::of(&Some(p.clone()))),
            seat,
            playbook: crate::playbook::resolve(cfg.playbook.as_deref()),
        };
        let start = Timer::start();
        let stop = game.turn + 1 + cfg.extra_turns;
        let per = (cfg.budget / plans.len() as u64).clamp(50, cfg.playout_cap);
        let (best, nodes) = sampled(&root, game, seat, cfg, &plans, per, stop);
        self.stats.push(DecisionStat {
            game: 0,
            seat,
            turn: game.turn,
            kind: kind(q),
            nanos: start.elapsed_nanos(),
            nodes,
            options: plans.len(),
            permanents: game.battlefield.len(),
        });
        let mut plan: std::collections::VecDeque<Answer> = plans[best].iter().cloned().collect();
        let first = plan.pop_front()?;
        self.plan[seat] = plan;
        Some(first)
    }
}

impl Decider for Table {
    fn answer(&mut self, game: &Game, seat: Seat, q: &Query) -> Answer {
        self.answers += 1;
        self.observe(game);
        #[cfg(not(target_arch = "wasm32"))]
        let timed_out = self.deadline.is_some_and(|dl| std::time::Instant::now() >= dl);
        #[cfg(target_arch = "wasm32")]
        let timed_out = false;
        if self.answers > self.max_answers || timed_out {
            self.stop = true;
            return Answer::Stop;
        }
        let a = self.decide(game, seat, q);
        let options = candidates(game, seat, q, &a, usize::MAX);
        let a = self.repeats.guard(seat, q, a, &options);
        if std::env::var_os("PLAYMAT_AI_DEBUG").is_some() {
            let name = match &a {
                Answer::Obj(id) | Answer::Ability(id, _) => {
                    format!(" ({} in {:?})", game.obj(*id).def.name, game.obj(*id).zone)
                }
                _ => String::new(),
            };
            eprintln!("turn {} {:?} seat {seat} {:?} -> {:?}{name}", game.turn, game.step, q, a);
        }
        self.since.push(a.clone());
        a
    }

    fn stopped(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.stop || self.deadline.is_some_and(|dl| std::time::Instant::now() >= dl)
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.stop
        }
    }
}

impl Table {
    /// The AI's quick answer for `seat` without running search (used when the live thinking cap expires).
    pub fn answer_quick(&mut self, game: &Game, seat: Seat, q: &Query) -> Answer {
        self.answers += 1;
        self.observe(game);
        if matches!(q, Query::Priority { .. }) {
            self.snapshot = Some(playout_copy(game));
            self.since.clear();
        }
        let filtered;
        let q = match q {
            Query::Priority { playable } => {
                let pol = &mut self.policy[seat];
                filtered = Query::Priority { playable: pol.playable(game, seat, playable) };
                &filtered
            }
            _ => q,
        };
        let quick = match q {
            Query::Priority { playable } => self.policy[seat].priority(game, seat, playable),
            _ => self.policy[seat].answer(game, seat, q),
        };
        let options = candidates(game, seat, q, &quick, usize::MAX);
        let a = self.repeats.guard(seat, q, quick, &options);
        if matches!(q, Query::Priority { .. }) {
            self.policy[seat].played(&a);
        }
        self.since.push(a.clone());
        a
    }
}

fn kind(q: &Query) -> &'static str {
    match q {
        Query::Priority { .. } => "priority",
        Query::Target { .. } => "target",
        Query::Attackers { .. } => "attack",
        Query::Blockers { .. } => "block",
        Query::BlockTarget { .. } => "block target",
        Query::Cards { .. } => "cards",
        Query::ChooseMode { .. } => "mode",
        Query::ChooseAbility { .. } => "ability",
        Query::YesNo { .. } => "yes/no",
        Query::Amount { .. } => "x",
        _ => "other",
    }
}

/// The answers worth trying, the quick one first.
pub fn candidates(game: &Game, seat: Seat, q: &Query, quick: &Answer, width: usize) -> Vec<Answer> {
    let mut out = vec![quick.clone()];
    let mut add = |a: Answer| {
        if !out.contains(&a) {
            out.push(a);
        }
    };
    match q {
        Query::Priority { playable } => {
            add(Answer::Bool(false));
            // Deduplicate identical clean cards in hand/graveyard/exile and clean identical permanents (e.g. Treasures)
            let mut seen_off: Vec<(&str, Zone)> = Vec::new();
            let mut seen_perm: Vec<(&str, Seat, bool, bool, bool, bool, u8)> = Vec::new();
            // Add commanders and other off-battlefield castables first, then permanents with non-mana activated
            // abilities (e.g. Krenko), then plain permanents so wide boards never truncate key plays.
            let mut ordered: Vec<(u8, playmat_engine::state::ObjId)> = playable
                .iter()
                .copied()
                .filter_map(|id| {
                    let o = game.obj(id);
                    let any_player_act = o.zone == Zone::Battlefield
                        && o.def
                            .abilities
                            .iter()
                            .any(|a| a.may_activate().is_some_and(|m| m.eq_ignore_ascii_case("ANY")));
                    if o.controller != seat && o.owner != seat && !any_player_act {
                        return None;
                    }
                    if o.zone == Zone::Battlefield && o.def.abilities.iter().all(|a| a.mana().is_some()) {
                        return None;
                    }
                    let tier = match o.zone {
                        Zone::Command => 0,
                        Zone::Hand | Zone::Graveyard | Zone::Exile => 1,
                        Zone::Battlefield => {
                            let has_act = o.def.abilities.iter().any(|a| a.activated().is_some() && a.mana().is_none());
                            if has_act {
                                2
                            } else {
                                3
                            }
                        }
                        _ => 4,
                    };
                    Some((tier, id))
                })
                .collect();
            ordered.sort_by_key(|(tier, _)| *tier);
            for (_, id) in ordered {
                let o = game.obj(id);
                if o.zone == Zone::Battlefield {
                    let clean_perm = o.counters.is_empty()
                        && o.damage == 0
                        && o.attached_to.is_none()
                        && !game.battlefield.iter().any(|x| game.attached(*x) == Some(id))
                        && !game.boosts.iter().any(|b| b.target == id && b.zcc == o.zcc);
                    if clean_perm {
                        let pkey = (
                            o.name(),
                            o.controller,
                            o.tapped,
                            o.sick && game.has_type(id, playmat_engine::card::CardType::Creature),
                            o.attacking.is_some(),
                            !o.blocking.is_empty(),
                            o.loyalty_used,
                        );
                        if seen_perm.contains(&pkey) {
                            continue;
                        }
                        seen_perm.push(pkey);
                    }
                } else if matches!(o.zone, Zone::Hand | Zone::Graveyard | Zone::Exile)
                    && o.counters.is_empty()
                    && !o.on_adventure
                    && !o.play_free
                    && o.play_cost.is_none()
                {
                    let key = (o.name(), o.zone);
                    if seen_off.contains(&key) {
                        continue;
                    }
                    seen_off.push(key);
                }
                add(Answer::Obj(id));
            }
        }
        Query::Target { players, objs, required } => {
            if !required && (crate::policy::is_proliferating(game) || *quick == Answer::Bool(false)) {
                add(Answer::Bool(false));
            }
            for p in players {
                add(Answer::Player(*p));
            }
            for o in objs {
                add(Answer::Obj(*o));
            }
            // done only with nothing to pick: Java's dialogs re-ask (or cancel the cast) where this engine
            // would take a done, so with options the AI always picks
            let _ = required;
            if players.is_empty() && objs.is_empty() {
                add(Answer::Bool(false));
            }
        }
        Query::Attackers { creatures } => {
            add(Answer::Bool(true));
            add(Answer::Text("special".into()));
            for c in creatures {
                add(Answer::Obj(*c));
            }
        }
        Query::Blockers { creatures } => {
            add(Answer::Bool(true));
            for c in creatures {
                add(Answer::Obj(*c));
            }
        }
        Query::BlockTarget { attackers } => {
            for a in attackers {
                add(Answer::Obj(*a));
            }
        }
        Query::Cards { objs, required } => {
            for o in objs {
                add(Answer::Obj(*o));
            }
            if !required {
                add(Answer::Bool(false));
            }
        }
        Query::ChooseMode { modes } => {
            for m in modes {
                add(Answer::Mode(*m));
            }
        }
        Query::ChooseAbility { source, abilities } => {
            drop(add);
            let paying = game.unpaid.is_some() || game.mana_paid.is_some();
            let def = &game.obj(*source).def;
            let has_non_mana =
                !paying && abilities.iter().any(|i| def.abilities.get(*i).is_some_and(|a| a.mana().is_none()));
            if has_non_mana {
                if let Some(Answer::Ability(src, qi)) = out.first() {
                    if src == source && def.abilities.get(*qi).is_some_and(|a| a.mana().is_some()) {
                        out.clear();
                    }
                }
            }
            for i in abilities {
                if has_non_mana && def.abilities.get(*i).is_some_and(|a| a.mana().is_some()) {
                    continue;
                }
                let a = Answer::Ability(*source, *i);
                if !out.contains(&a) {
                    out.push(a);
                }
            }
        }
        Query::YesNo { message } if !message.contains("mana pool") && !crate::policy::declines(message) => {
            let (tl, fl) = crate::policy::yes_no_lethal_sides(game, seat, message);
            if !tl || fl {
                add(Answer::Bool(true));
            }
            if !fl || tl {
                add(Answer::Bool(false));
            }
        }
        Query::Amount { min, max } => {
            let eff_max = if *max > *min + 64 {
                (*min + crate::policy::max_x_amount(game, seat).max(0) + 1).min(*max)
            } else {
                *max
            };
            if eff_max >= *min {
                let span = (eff_max - *min) as usize;
                if span >= width.max(2) {
                    for x in (*min..=eff_max).rev().take(width.max(2) - 1) {
                        add(Answer::Int(x));
                    }
                    add(Answer::Int(*min));
                } else {
                    for x in (*min..=eff_max).rev() {
                        add(Answer::Int(x));
                    }
                }
            }
        }
        _ => {}
    }
    out.truncate(width.max(1));
    out
}

/// The game a search plays out from: without the game log and the events, which only the real game keeps
fn playout_copy(game: &Game) -> Game {
    let mut g = game.clone();
    g.events = None;
    g.log = None;
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playouts_respect_time_ms_and_support_four_player_games() {
        let db = playmat_engine::cards();
        let mut game = Game::new(4, 42);
        let forest = db.get("Forest").expect("Forest");
        let bears = db.get("Grizzly Bears").expect("Grizzly Bears");
        for seat in 0..4 {
            for _ in 0..20 {
                let id = game.create_obj(forest.clone(), seat, Zone::Library);
                game.player_mut(seat).library.push(id);
            }
            for _ in 0..20 {
                let id = game.create_obj(bears.clone(), seat, Zone::Library);
                game.player_mut(seat).library.push(id);
            }
            let h = game.create_obj(forest.clone(), seat, Zone::Hand);
            game.player_mut(seat).hand.push(h);
            let b = game.create_obj(bears.clone(), seat, Zone::Battlefield);
            std::sync::Arc::make_mut(&mut game.battlefield).push(b);
        }
        game.turn = 1;
        game.active = Some(0);
        game.priority = Some(0);
        game.step = Some(playmat_engine::state::Step::PrecombatMain);
        let cfg = Config {
            budget: 100_000,
            width: 12,
            extra_turns: 1,
            playout_cap: 10_000,
            time_ms: 50,
            ..Config::default()
        };
        let mut table = Table::new(vec![Some(cfg.clone()), Some(cfg.clone()), Some(cfg.clone()), Some(cfg)]);
        let playable = vec![game.player(0).hand[0], game.battlefield[0]];
        let q = Query::Priority { playable };
        let start = std::time::Instant::now();
        let ans = table.decide(&game, 0, &q);
        assert!(q.accepts(&ans));
        assert!(start.elapsed().as_millis() < 500, "decide exceeded time_ms cap: {:?}", start.elapsed());

        // Seat 3 (index >= 2) must also play out cleanly without panicking or colliding with seat 1's Policy slot.
        game.active = Some(3);
        game.priority = Some(3);
        let q3 = Query::Priority { playable: vec![game.player(3).hand[0]] };
        let ans3 = table.decide(&game, 3, &q3);
        assert!(q3.accepts(&ans3));
    }

    #[test]
    fn turn_deadline_forces_quick_fallback_without_searching() {
        let db = playmat_engine::cards();
        let deck = crate::duel::Deck::parse("d", "20 Mountain\n20 Lightning Bolt\n20 Goblin Guide");
        let mut game = crate::duel::new_duel(&db, [&deck, &deck], 7, 0).unwrap();
        game.turn = 1;
        game.active = Some(0);
        game.priority = Some(0);
        game.step = Some(playmat_engine::state::Step::PrecombatMain);
        let cfg = Config { budget: 20_000, width: 12, extra_turns: 1, time_ms: 0, ..Config::default() };
        let mut table = Table::new(vec![Some(cfg), None]);
        table.turn_deadline = Some(std::time::Instant::now());
        let q = Query::Priority { playable: game.player(0).hand.clone() };
        let start = std::time::Instant::now();
        let ans = table.decide(&game, 0, &q);
        assert!(q.accepts(&ans));
        assert!(start.elapsed().as_millis() < 250, "expired turn_deadline must return quick immediately");
    }

    #[test]
    fn commander_and_activated_permanent_survive_wide_board_truncation() {
        let db = playmat_engine::cards();
        let mut game = Game::new(4, 9);
        let goblin = db.get("Grizzly Bears").expect("Grizzly Bears");
        let krenko = db.get("Krenko, Mob Boss").expect("Krenko, Mob Boss");
        let mut playable = Vec::new();
        for i in 0..16 {
            let id = game.create_obj(goblin.clone(), 0, Zone::Battlefield);
            game.obj_mut(id).damage = i % 2; // prevent clean_perm dedup from hiding the truncation test
            if i % 2 == 0 {
                game.obj_mut(id).counters.push(("+1/+1".into(), i + 1));
            }
            std::sync::Arc::make_mut(&mut game.battlefield).push(id);
            playable.push(id);
        }
        let krenko_bf = game.create_obj(krenko.clone(), 0, Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).push(krenko_bf);
        playable.push(krenko_bf);
        let cmdr = game.create_obj(krenko, 0, Zone::Command);
        playable.push(cmdr);
        let q = Query::Priority { playable };
        let cands = candidates(&game, 0, &q, &Answer::Bool(false), 6);
        assert!(cands.contains(&Answer::Obj(cmdr)), "command zone commander must be prioritized in candidates");
        assert!(cands.contains(&Answer::Obj(krenko_bf)), "activated ability permanent must beat plain creatures");
    }

    #[test]
    fn decide_preserves_combat_plan_across_attack_defender_target_query() {
        let db = playmat_engine::cards();
        let mut game = Game::new(4, 5);
        let bear = db.get("Grizzly Bears").expect("Grizzly Bears");
        let a = game.create_obj(bear.clone(), 0, Zone::Battlefield);
        let b = game.create_obj(bear, 0, Zone::Battlefield);
        std::sync::Arc::make_mut(&mut game.battlefield).extend([a, b]);
        game.turn = 2;
        game.active = Some(0);
        game.priority = Some(0);
        game.step = Some(playmat_engine::state::Step::DeclareAttackers);
        let cfg = Config { budget: 1000, width: 8, time_ms: 0, ..Config::default() };
        let mut table = Table::new(vec![Some(cfg.clone()), Some(cfg.clone()), Some(cfg.clone()), Some(cfg)]);
        table.plan[0].push_back(Answer::Obj(b));
        table.plan[0].push_back(Answer::Bool(true));
        let target_q = Query::Target { players: vec![1, 2, 3], objs: vec![], required: true };
        let ans = table.decide(&game, 0, &target_q);
        assert!(target_q.accepts(&ans));
        assert_eq!(
            table.plan[0].front(),
            Some(&Answer::Obj(b)),
            "attack defender Target query must not wipe the queued attack plan"
        );
    }
}
