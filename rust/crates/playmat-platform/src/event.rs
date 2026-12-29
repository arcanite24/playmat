//! Draft and Tournament orchestration engine (`EventApi` 12 RPCs, Stage 2C).
//!
//! Handles Booster Draft, Cube Draft, Chaos Draft, Rich Man Draft, Sealed Deck,
//! Swiss pairings (with OMW%/GW%/OGW% tiebreakers and odd-player byes),
//! Single Elimination brackets, `CONSTRUCT` deck submission with auto-build fallback,
//! and client callback payloads (`START_DRAFT`, `DRAFT_*`, `START_TOURNAMENT`, `TOURNAMENT_*`, `CONSTRUCT`).

use crate::catalog::Catalog;
use crate::limited::{
    auto_build_limited_deck, bot_pick_index, generate_booster, generate_cube_packs, limited_pool_to_deck_view,
    BoosterSetInfo, LimitedCard, SeededRng,
};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INVALID_PARAMS, NOT_AUTHORIZED};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// All 12 `EventApi` RPC methods handled natively by Rust.
pub const METHODS: [&str; 12] = [
    "roomCreateTournament",
    "roomJoinTournament",
    "roomWatchTournament",
    "tournamentStart",
    "tournamentJoin",
    "tournamentQuit",
    "tournamentFindById",
    "draftJoin",
    "draftQuit",
    "sendDraftCardPick",
    "sendDraftCardMark",
    "draftSetBoosterLoaded",
];

/// A push callback destined for a specific user (or broadcast when `user` is `None`).
#[derive(Clone, Debug)]
pub struct EventCallback {
    pub user: Option<String>,
    pub method: String,
    pub object_id: String,
    pub data: Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DraftKind {
    Booster,
    Cube,
    Chaos,
    RichMan,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TournamentFormat {
    Sealed,
    Draft(DraftKind),
    Constructed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PairingSystem {
    Swiss,
    SingleElimination,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TournamentState {
    Waiting,
    Drafting,
    Constructing,
    Dueling,
    Finished,
}

#[derive(Clone, Debug)]
pub struct DraftSeat {
    pub player_id: String,
    pub name: String,
    pub human: bool,
    pub bot_replaced: bool,
    pub picked: Vec<LimitedCard>,
    pub marked: Option<String>,
    pub booster_loaded: bool,
    /// Current booster pack waiting for this seat's pick in the current pick step
    pub current_pack: Option<Vec<LimitedCard>>,
    /// Remaining packs queued for rounds 2, 3, ...
    pub unopened_packs: Vec<Vec<LimitedCard>>,
    pub picked_this_step: bool,
}

#[derive(Clone, Debug)]
pub struct DraftSession {
    pub draft_id: String,
    pub tournament_id: String,
    pub kind: DraftKind,
    pub sets: Vec<String>,
    pub seats: Vec<DraftSeat>,
    pub booster_num: usize,
    pub pick_num: usize,
    pub total_boosters: usize,
    pub pick_timeout_secs: u32,
    pub finished: bool,
    pub seed: u64,
}

impl DraftSession {
    /// Pass direction: Left (+1) on odd packs (1, 3), Right (-1) on even packs (2)
    pub fn pass_direction(&self) -> isize {
        if self.booster_num % 2 == 1 {
            1
        } else {
            -1
        }
    }

    pub fn seat_of_user(&self, user: &str) -> Option<usize> {
        self.seats.iter().position(|s| s.human && !s.bot_replaced && s.name.eq_ignore_ascii_case(user))
    }

    /// Starts the current booster (moves next unopened pack into `current_pack` and runs bot picks).
    pub fn open_next_booster(&mut self, pool_for_rich_man: Option<&[LimitedCard]>) {
        self.booster_num += 1;
        self.pick_num = 1;
        let mut any_pack = false;
        for seat in &mut self.seats {
            seat.picked_this_step = false;
            seat.marked = None;
            seat.booster_loaded = !seat.human || seat.bot_replaced;
            if let Some(pack) = seat.unopened_packs.first().cloned() {
                seat.unopened_packs.remove(0);
                seat.current_pack = Some(pack);
                any_pack = true;
            } else {
                seat.current_pack = None;
            }
        }
        if !any_pack {
            self.finished = true;
            return;
        }
        self.advance_bots(pool_for_rich_man);
    }

    /// Runs automated bot picks for all AI or bot-replaced seats that have not picked in this step.
    pub fn advance_bots(&mut self, pool_for_rich_man: Option<&[LimitedCard]>) {
        loop {
            for seat in &mut self.seats {
                if seat.picked_this_step || (seat.human && !seat.bot_replaced) {
                    continue;
                }
                if let Some(pack) = seat.current_pack.as_mut() {
                    if !pack.is_empty() {
                        let idx = bot_pick_index(pack, &seat.picked);
                        let card = pack.remove(idx);
                        seat.picked.push(card);
                    }
                    seat.picked_this_step = true;
                }
            }
            if !self.seats.iter().all(|s| s.picked_this_step || s.current_pack.is_none()) {
                break;
            }
            // All seats have picked: rotate packs or open next booster
            if self.kind == DraftKind::RichMan {
                // Rich Man Draft: discard remaining pack; generate a fresh pack for each seat until 36 picks
                let max_picks = 36;
                if self.seats.first().map_or(0, |s| s.picked.len()) >= max_picks {
                    self.finished = true;
                    break;
                }
                let mut rng = SeededRng::new(self.seed.wrapping_add((self.pick_num as u64) * 31));
                let info = BoosterSetInfo::default();
                for seat in &mut self.seats {
                    seat.picked_this_step = false;
                    seat.marked = None;
                    if let Some(pool) = pool_for_rich_man {
                        seat.current_pack = Some(generate_booster(&info, pool, &mut rng));
                    } else {
                        seat.current_pack = None;
                    }
                }
                self.pick_num += 1;
                if self.seats.iter().all(|s| s.current_pack.as_ref().is_none_or(Vec::is_empty)) {
                    self.finished = true;
                    break;
                }
            } else {
                let remaining_any = self.seats.iter().any(|s| s.current_pack.as_ref().is_some_and(|p| !p.is_empty()));
                if remaining_any {
                    let n = self.seats.len();
                    let dir = self.pass_direction();
                    let old_packs: Vec<Option<Vec<LimitedCard>>> =
                        self.seats.iter_mut().map(|s| s.current_pack.take()).collect();
                    for (i, pack) in old_packs.into_iter().enumerate() {
                        let next_i = ((i as isize + dir).rem_euclid(n as isize)) as usize;
                        self.seats[next_i].current_pack = pack;
                        self.seats[next_i].picked_this_step = false;
                        self.seats[next_i].marked = None;
                        self.seats[next_i].booster_loaded =
                            !self.seats[next_i].human || self.seats[next_i].bot_replaced;
                    }
                    self.pick_num += 1;
                } else if self.booster_num < self.total_boosters {
                    self.open_next_booster(pool_for_rich_man);
                    return;
                } else {
                    self.finished = true;
                    break;
                }
            }
        }
    }

    /// Processes a human pick for `card_id` and advances the draft state.
    pub fn pick(
        &mut self,
        seat_idx: usize,
        card_id: &str,
        pool_for_rich_man: Option<&[LimitedCard]>,
    ) -> Result<Value, String> {
        if self.finished {
            return Err("Draft is already finished".into());
        }
        let seat = self.seats.get_mut(seat_idx).ok_or("Invalid seat")?;
        if seat.picked_this_step {
            return Err("Already picked in this step".into());
        }
        let pack = seat.current_pack.as_mut().ok_or("No booster available")?;
        let pos = pack
            .iter()
            .position(|c| c.id == card_id)
            .or_else(|| seat.marked.as_deref().and_then(|m| pack.iter().position(|c| c.id == m)))
            .ok_or("Card not in current booster")?;
        let card = pack.remove(pos);
        seat.picked.push(card);
        seat.picked_this_step = true;
        seat.marked = None;
        self.advance_bots(pool_for_rich_man);
        Ok(self.pick_view(seat_idx))
    }

    pub fn pick_view(&self, seat_idx: usize) -> Value {
        let seat = &self.seats[seat_idx];
        let booster: HashMap<String, Value> =
            seat.current_pack.as_deref().unwrap_or(&[]).iter().map(|c| (c.id.clone(), c.view_json())).collect();
        let picks: HashMap<String, Value> = seat.picked.iter().map(|c| (c.id.clone(), c.view_json())).collect();
        json!({
            "booster": booster,
            "picks": picks,
            "timeout": self.pick_timeout_secs,
            "boosterNum": self.booster_num,
            "cardNum": self.pick_num,
            "picksNumber": 1,
            "finished": self.finished,
        })
    }

    pub fn draft_view(&self) -> Value {
        json!({
            "sets": self.sets,
            "boosterNum": self.booster_num,
            "cardNum": self.pick_num,
            "players": self.seats.iter().map(|s| json!({
                "name": s.name,
                "isHuman": s.human && !s.bot_replaced,
                "picked": s.picked_this_step,
            })).collect::<Vec<_>>(),
        })
    }
}

#[derive(Clone, Debug)]
pub struct TournamentPlayer {
    pub player_id: String,
    pub name: String,
    pub human: bool,
    pub skill: i32,
    pub eliminated: bool,
    pub quit: bool,
    pub pool: Vec<LimitedCard>,
    pub deck_submitted: bool,
    pub main_deck: Vec<LimitedCard>,
    pub sideboard: Vec<LimitedCard>,
    pub constructed_deck: Option<Value>,
    pub match_points: i32,
    pub match_wins: i32,
    pub match_losses: i32,
    pub match_draws: i32,
    pub game_wins: i32,
    pub game_losses: i32,
    pub opponents_faced: Vec<String>,
    pub had_bye: bool,
}

impl TournamentPlayer {
    pub fn match_win_pct(&self) -> f64 {
        let played = (self.match_wins + self.match_losses + self.match_draws) as f64;
        if played == 0.0 {
            return 0.33;
        }
        (self.match_points as f64 / (played * 3.0)).max(0.33)
    }

    pub fn game_win_pct(&self) -> f64 {
        let played = (self.game_wins + self.game_losses) as f64;
        if played == 0.0 {
            return 0.33;
        }
        (self.game_wins as f64 / played).max(0.33)
    }
}

#[derive(Clone, Debug)]
pub struct TournamentPairing {
    pub match_id: String,
    pub player1: String,
    pub player2: Option<String>,
    pub winner: Option<String>,
    pub p1_wins: i32,
    pub p2_wins: i32,
    pub finished: bool,
}

#[derive(Clone, Debug)]
pub struct TournamentRound {
    pub round_num: usize,
    pub pairings: Vec<TournamentPairing>,
}

#[derive(Clone, Debug)]
pub struct TournamentSession {
    pub tournament_id: String,
    pub table_id: String,
    pub room_id: String,
    pub name: String,
    pub owner: String,
    pub tournament_type: String,
    pub format: TournamentFormat,
    pub pairing_system: PairingSystem,
    pub sets: Vec<String>,
    pub cube_name: Option<String>,
    pub max_players: usize,
    pub total_rounds: usize,
    pub wins_needed: usize,
    pub construct_secs: u32,
    pub password: String,
    pub state: TournamentState,
    pub players: Vec<TournamentPlayer>,
    pub watchers: HashSet<String>,
    pub draft_id: Option<String>,
    pub rounds: Vec<TournamentRound>,
    pub created_ms: u64,
    pub seed: u64,
}

impl TournamentSession {
    /// Computes Swiss standings sorted by match points, OMW%, GW%, OGW%.
    pub fn standings(&self) -> Vec<(usize, f64, f64, f64)> {
        let by_id: HashMap<&str, &TournamentPlayer> = self.players.iter().map(|p| (p.player_id.as_str(), p)).collect();
        let mut rows: Vec<(usize, f64, f64, f64)> = self
            .players
            .iter()
            .enumerate()
            .map(|(idx, p)| {
                let omw = if p.opponents_faced.is_empty() {
                    0.33
                } else {
                    let sum: f64 = p
                        .opponents_faced
                        .iter()
                        .filter_map(|oid| by_id.get(oid.as_str()))
                        .map(|o| o.match_win_pct())
                        .sum();
                    sum / p.opponents_faced.len() as f64
                };
                let gw = p.game_win_pct();
                let ogw = if p.opponents_faced.is_empty() {
                    0.33
                } else {
                    let sum: f64 = p
                        .opponents_faced
                        .iter()
                        .filter_map(|oid| by_id.get(oid.as_str()))
                        .map(|o| o.game_win_pct())
                        .sum();
                    sum / p.opponents_faced.len() as f64
                };
                (idx, omw, gw, ogw)
            })
            .collect();
        rows.sort_by(|a, b| {
            let pa = &self.players[a.0];
            let pb = &self.players[b.0];
            pb.match_points
                .cmp(&pa.match_points)
                .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal))
        });
        rows
    }

    /// Generates pairings for the next round (Swiss or Single Elimination).
    pub fn pair_next_round(&mut self) -> Option<&TournamentRound> {
        let next_num = self.rounds.len() + 1;
        if self.pairing_system == PairingSystem::Swiss && next_num > self.total_rounds {
            self.state = TournamentState::Finished;
            return None;
        }
        let mut active: Vec<usize> = self
            .standings()
            .into_iter()
            .map(|(i, _, _, _)| i)
            .filter(|&i| !self.players[i].eliminated && !self.players[i].quit)
            .collect();
        if active.len() <= 1 {
            self.state = TournamentState::Finished;
            return None;
        }
        let mut rng = SeededRng::new(self.seed.wrapping_add(next_num as u64 * 997));
        if next_num == 1 {
            rng.shuffle(&mut active);
        }

        let mut pairings = Vec::new();
        // Odd player count: assign a bye to lowest-ranked player who hasn't had one
        if active.len() % 2 == 1 {
            let bye_pos = active.iter().rposition(|&i| !self.players[i].had_bye).unwrap_or(active.len() - 1);
            let bye_idx = active.remove(bye_pos);
            let p = &mut self.players[bye_idx];
            p.had_bye = true;
            p.match_points += 3;
            p.match_wins += 1;
            p.game_wins += self.wins_needed as i32;
            pairings.push(TournamentPairing {
                match_id: rng.next_uuid(),
                player1: p.player_id.clone(),
                player2: None,
                winner: Some(p.player_id.clone()),
                p1_wins: self.wins_needed as i32,
                p2_wins: 0,
                finished: true,
            });
        }

        let mut paired: HashSet<usize> = HashSet::new();
        for i in 0..active.len() {
            let a = active[i];
            if paired.contains(&a) {
                continue;
            }
            // Prefer an opponent `a` has not faced yet
            let b_opt = active[(i + 1)..]
                .iter()
                .copied()
                .find(|&cand| {
                    !paired.contains(&cand) && !self.players[a].opponents_faced.contains(&self.players[cand].player_id)
                })
                .or_else(|| active[(i + 1)..].iter().copied().find(|cand| !paired.contains(cand)));
            if let Some(b) = b_opt {
                paired.insert(a);
                paired.insert(b);
                let p1_id = self.players[a].player_id.clone();
                let p2_id = self.players[b].player_id.clone();
                self.players[a].opponents_faced.push(p2_id.clone());
                self.players[b].opponents_faced.push(p1_id.clone());
                pairings.push(TournamentPairing {
                    match_id: rng.next_uuid(),
                    player1: p1_id,
                    player2: Some(p2_id),
                    winner: None,
                    p1_wins: 0,
                    p2_wins: 0,
                    finished: false,
                });
            }
        }

        self.rounds.push(TournamentRound { round_num: next_num, pairings });
        self.state = TournamentState::Dueling;
        self.rounds.last()
    }

    /// Records the result of a tournament match and advances to the next round when all pairings finish.
    pub fn record_match_result(&mut self, match_id: &str, winner_id: Option<&str>, p1_wins: i32, p2_wins: i32) -> bool {
        let Some(round) = self.rounds.last_mut() else { return false };
        let Some(pair) = round.pairings.iter_mut().find(|p| p.match_id == match_id && !p.finished) else {
            return false;
        };
        let Some(p2_id_ref) = pair.player2.as_deref() else {
            return false;
        };
        if let Some(w) = winner_id {
            if w != pair.player1 && w != p2_id_ref {
                return false;
            }
        }
        pair.p1_wins = p1_wins;
        pair.p2_wins = p2_wins;
        pair.winner = winner_id.map(String::from);
        pair.finished = true;
        let p1_id = pair.player1.clone();
        let p2_id = pair.player2.clone();
        let elim = self.pairing_system == PairingSystem::SingleElimination;

        if let Some(p1) = self.players.iter_mut().find(|p| p.player_id == p1_id) {
            p1.game_wins += p1_wins;
            p1.game_losses += p2_wins;
            match winner_id {
                Some(w) if w == p1_id => {
                    p1.match_wins += 1;
                    p1.match_points += 3;
                }
                Some(_) => {
                    p1.match_losses += 1;
                    if elim {
                        p1.eliminated = true;
                    }
                }
                None => {
                    p1.match_draws += 1;
                    p1.match_points += 1;
                }
            }
        }
        if let Some(p2_id) = p2_id {
            if let Some(p2) = self.players.iter_mut().find(|p| p.player_id == p2_id) {
                p2.game_wins += p2_wins;
                p2.game_losses += p1_wins;
                match winner_id {
                    Some(w) if w == p2_id => {
                        p2.match_wins += 1;
                        p2.match_points += 3;
                    }
                    Some(_) => {
                        p2.match_losses += 1;
                        if elim {
                            p2.eliminated = true;
                        }
                    }
                    None => {
                        p2.match_draws += 1;
                        p2.match_points += 1;
                    }
                }
            }
        }

        if self.rounds.last().is_some_and(|r| r.pairings.iter().all(|p| p.finished)) {
            self.pair_next_round();
        }
        true
    }

    pub fn pairing_callbacks(&self) -> Vec<EventCallback> {
        let Some(round) = self.rounds.last() else {
            return Vec::new();
        };
        let limited = matches!(self.format, TournamentFormat::Sealed | TournamentFormat::Draft(_));
        let default_set = self.sets.first().cloned().unwrap_or_else(|| "FDN".into());
        let mut out = Vec::new();
        for pair in &round.pairings {
            if pair.finished {
                continue;
            }
            let Some(p2_id) = pair.player2.as_deref() else { continue };
            let Some(p1) = self.players.iter().find(|p| p.player_id == pair.player1) else { continue };
            let Some(p2) = self.players.iter().find(|p| p.player_id == p2_id) else { continue };
            let deck_for = |p: &TournamentPlayer, seat_salt: u64| -> Value {
                if !p.main_deck.is_empty() {
                    return json!({
                        "name": format!("{} Deck", p.name),
                        "cards": p.main_deck.iter().map(LimitedCard::deck_entry_json).collect::<Vec<_>>(),
                        "sideboard": p.sideboard.iter().map(LimitedCard::deck_entry_json).collect::<Vec<_>>(),
                    });
                }
                if let Some(d) = p
                    .constructed_deck
                    .as_ref()
                    .filter(|v| v.get("cards").and_then(Value::as_array).is_some_and(|a| !a.is_empty()))
                {
                    return d.clone();
                }
                if !p.pool.is_empty() {
                    let mut rng = SeededRng::new(self.seed ^ seat_salt);
                    let built = auto_build_limited_deck(&p.pool, &default_set, &mut rng);
                    return json!({
                        "name": format!("{} Limited", p.name),
                        "cards": built.main.iter().map(LimitedCard::deck_entry_json).collect::<Vec<_>>(),
                        "sideboard": built.sideboard.iter().map(LimitedCard::deck_entry_json).collect::<Vec<_>>(),
                    });
                }
                default_tournament_deck(limited, seat_salt.is_multiple_of(2))
            };
            out.push(EventCallback {
                user: None,
                method: "TOURNAMENT_PAIRING".into(),
                object_id: self.tournament_id.clone(),
                data: json!({
                    "tournamentId": self.tournament_id,
                    "tableId": self.table_id,
                    "tournamentName": self.name,
                    "round": round.round_num,
                    "matchId": pair.match_id,
                    "winsNeeded": self.wins_needed,
                    "limited": limited,
                    "player1": {
                        "playerId": p1.player_id,
                        "name": p1.name,
                        "human": p1.human,
                        "skill": p1.skill,
                        "deck": deck_for(p1, 0x1111),
                    },
                    "player2": {
                        "playerId": p2.player_id,
                        "name": p2.name,
                        "human": p2.human,
                        "skill": p2.skill,
                        "deck": deck_for(p2, 0x2222),
                    },
                }),
            });
        }
        out
    }

    pub fn table_view(&self) -> Value {
        json!({
            "tableId": self.table_id,
            "tournamentId": self.tournament_id,
            "tableName": self.name,
            "controllerName": self.owner,
            "gameType": self.tournament_type,
            "deckType": match self.format {
                TournamentFormat::Sealed => "Limited",
                TournamentFormat::Draft(_) => "Limited",
                TournamentFormat::Constructed => "Constructed",
            },
            "createTime": self.created_ms,
            "tableState": match self.state {
                TournamentState::Waiting => "WAITING",
                TournamentState::Drafting => "DRAFTING",
                TournamentState::Constructing => "CONSTRUCTING",
                TournamentState::Dueling => "DUELING",
                TournamentState::Finished => "FINISHED",
            },
            "isTournament": true,
            "seatsInfo": format!("{}/{}", self.players.len(), self.max_players),
            "controllerString": self.players.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", "),
            "passworded": !self.password.is_empty(),
        })
    }

    pub fn tournament_view(&self) -> Value {
        let names: HashMap<&str, &str> = self.players.iter().map(|p| (p.player_id.as_str(), p.name.as_str())).collect();
        let standings = self.standings();
        let players_json: Vec<Value> = standings
            .iter()
            .map(|&(idx, omw, gw, ogw)| {
                let p = &self.players[idx];
                json!({
                    "name": p.name,
                    "points": p.match_points,
                    "state": if p.quit { "Quit" } else if p.eliminated { "Eliminated" } else { "Active" },
                    "results": format!("{}-{}-{}", p.match_wins, p.match_losses, p.match_draws),
                    "omw": (omw * 100.0).round() as i32,
                    "gw": (gw * 100.0).round() as i32,
                    "ogw": (ogw * 100.0).round() as i32,
                    "quit": p.quit,
                })
            })
            .collect();
        let rounds_json: Vec<Value> = self
            .rounds
            .iter()
            .map(|r| {
                json!({
                    "round": r.round_num,
                    "games": r.pairings.iter().map(|p| json!({
                        "matchId": p.match_id,
                        "players": match &p.player2 {
                            Some(p2) => format!("{} vs. {}", names.get(p.player1.as_str()).unwrap_or(&""), names.get(p2.as_str()).unwrap_or(&"")),
                            None => format!("{} (Bye)", names.get(p.player1.as_str()).unwrap_or(&"")),
                        },
                        "state": if p.finished { "Finished" } else { "Dueling" },
                        "result": if p.finished { format!("{}-{}", p.p1_wins, p.p2_wins) } else { String::new() },
                    })).collect::<Vec<_>>(),
                })
            })
            .collect();
        json!({
            "tournamentId": self.tournament_id,
            "tournamentName": self.name,
            "tournamentType": self.tournament_type,
            "tournamentState": format!("{:?}", self.state),
            "startTime": self.created_ms,
            "players": players_json,
            "rounds": rounds_json,
            "watchingAllowed": true,
        })
    }
}

/// Process-wide manager for all active Rust-hosted Drafts and Tournaments.
#[derive(Default)]
pub struct EventManager {
    state: Mutex<EventState>,
}

const MAX_TOURNAMENT_SETS: usize = 12;
const MAX_FINISHED_TOURNAMENTS: usize = 100;

fn prune_finished_tournaments(st: &mut EventState) {
    let mut finished: Vec<(String, u64)> = st
        .tournaments
        .iter()
        .filter(|(_, t)| t.state == TournamentState::Finished)
        .map(|(id, t)| (id.clone(), t.created_ms))
        .collect();
    if finished.len() <= MAX_FINISHED_TOURNAMENTS {
        return;
    }
    finished.sort_by_key(|(_, created)| *created);
    let to_remove = finished.len() - MAX_FINISHED_TOURNAMENTS;
    for (tid, _) in finished.into_iter().take(to_remove) {
        if let Some(removed) = st.tournaments.remove(&tid) {
            st.by_table.remove(&removed.table_id);
            if let Some(did) = removed.draft_id {
                st.drafts.remove(&did);
            }
        }
    }
    st.drafts.retain(|_, d| !d.finished || st.tournaments.contains_key(&d.tournament_id));
}

#[derive(Default)]
struct EventState {
    tournaments: HashMap<String, TournamentSession>,
    by_table: HashMap<String, String>,
    drafts: HashMap<String, DraftSession>,
    callbacks: Vec<EventCallback>,
    launched_pairings: HashMap<(String, String), String>,
    seq: u64,
}

impl EventManager {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn handles(&self, method: &str) -> bool {
        METHODS.contains(&method)
    }

    /// Drains queued callbacks (e.g. `START_DRAFT`, `DRAFT_PICK`, `START_TOURNAMENT`, `CONSTRUCT`,
    /// `TOURNAMENT_PAIRING`) for the gateway hub.
    pub fn drain_callbacks(&self) -> Vec<EventCallback> {
        std::mem::take(&mut self.state.lock().unwrap().callbacks)
    }

    /// Marks a tournament pairing as launched by the server on `table_id`.
    pub fn register_launched_pairing(&self, tournament_id: &str, match_id: &str, table_id: &str) {
        if tournament_id.is_empty() || match_id.is_empty() || table_id.is_empty() {
            return;
        }
        self.state
            .lock()
            .unwrap()
            .launched_pairings
            .insert((tournament_id.to_string(), match_id.to_string()), table_id.to_string());
    }

    /// Returns true if `(tournament_id, match_id)` is still an active unfinished pairing.
    pub fn is_pairing_open(&self, tournament_id: &str, match_id: &str) -> bool {
        let st = self.state.lock().unwrap();
        let Some(t) = st.tournaments.get(tournament_id) else {
            return false;
        };
        t.rounds
            .last()
            .is_some_and(|r| r.pairings.iter().any(|p| p.match_id == match_id && !p.finished && p.player2.is_some()))
    }

    /// Returns `TableView`-shaped summaries for all active tournaments (for `roomGetAllTables`).
    pub fn list_tables(&self) -> Value {
        let st = self.state.lock().unwrap();
        let list: Vec<Value> = st
            .tournaments
            .values()
            .map(|t| {
                let state_str = match t.state {
                    TournamentState::Waiting => "WAITING",
                    TournamentState::Drafting => "DRAFTING",
                    TournamentState::Constructing => "CONSTRUCTING",
                    TournamentState::Dueling => "DUELING",
                    TournamentState::Finished => "FINISHED",
                };
                let seats_info = format!("{}/{}", t.players.len(), t.max_players);
                let table_state_text = if t.state == TournamentState::Waiting {
                    format!("{state_str} ({seats_info})")
                } else {
                    state_str.to_string()
                };
                let mut controller_name = t.owner.clone();
                for p in &t.players {
                    if !p.name.eq_ignore_ascii_case(&t.owner) {
                        controller_name.push_str(", ");
                        controller_name.push_str(&p.name);
                    }
                }
                let seats: Vec<Value> = (0..t.max_players)
                    .map(|i| match t.players.get(i) {
                        Some(p) => json!({
                            "seatNumber": i,
                            "playerName": p.name,
                            "playerType": if p.human { "HUMAN" } else { "COMPUTER_DRAFT_BOT" },
                            "flagName": "world",
                            "history": "",
                            "generalRating": 1500,
                            "constructedRating": 1500,
                            "limitedRating": 1500,
                        }),
                        None => json!({
                            "seatNumber": i,
                            "playerName": "",
                            "playerType": "HUMAN",
                            "flagName": "",
                            "history": "",
                            "generalRating": 0,
                            "constructedRating": 0,
                            "limitedRating": 0,
                        }),
                    })
                    .collect();
                let limited = matches!(t.format, TournamentFormat::Sealed | TournamentFormat::Draft(_));
                json!({
                    "tableId": t.table_id,
                    "tournamentId": t.tournament_id,
                    "roomId": t.room_id,
                    "tableName": t.name,
                    "controllerName": controller_name,
                    "gameType": t.tournament_type,
                    "deckType": if limited { "Limited" } else { "Constructed" },
                    "tableState": state_str,
                    "tableStateText": table_state_text,
                    "passworded": !t.password.is_empty(),
                    "seats": seats,
                    "seatsInfo": seats_info,
                    "seatsCount": t.max_players,
                    "filledSeats": t.players.len(),
                    "games": [],
                    "createTime": t.created_ms,
                    "isTournament": true,
                    "spectatorsAllowed": true,
                    "limited": limited,
                    "rated": false,
                    "quitRatio": 0,
                    "minimumRating": 0,
                    "skillLevel": "CASUAL",
                    "additionalInfoShort": "",
                    "additionalInfoFull": "",
                })
            })
            .collect();
        Value::Array(list)
    }

    pub fn tournament_chat_id(&self, id: &str) -> Option<String> {
        let st = self.state.lock().unwrap();
        let tid = st.by_table.get(id).cloned().or_else(|| st.tournaments.contains_key(id).then(|| id.to_string()))?;
        Some(format!("tourney-chat-{tid}"))
    }

    /// Checks whether `user` may join `chat_id` if it belongs to a tournament.
    /// Returns `None` when `chat_id` does not correspond to a tournament chat room.
    pub fn can_join_tournament_chat(&self, chat_id: &str, user: &str) -> Option<bool> {
        let tid = chat_id.strip_prefix("tourney-chat-")?;
        let st = self.state.lock().unwrap();
        let t = st.tournaments.get(tid)?;
        let member = t.owner.eq_ignore_ascii_case(user)
            || t.players.iter().any(|p| p.name.eq_ignore_ascii_case(user))
            || t.watchers.iter().any(|w| w.eq_ignore_ascii_case(user));
        Some(member || t.password.is_empty())
    }

    /// Submits a constructed Limited deck for `user` in a tournament (`deckSubmit` / `submitDeck`).
    pub fn submit_limited_deck(
        &self,
        table_id: &str,
        user: &str,
        main_names: &[String],
        sideboard_names: &[String],
    ) -> Result<bool, String> {
        let mut st = self.state.lock().unwrap();
        let tid = st
            .by_table
            .get(table_id)
            .cloned()
            .or_else(|| st.tournaments.contains_key(table_id).then(|| table_id.to_string()));
        let Some(tid) = tid else { return Ok(false) };
        let Some(t) = st.tournaments.get_mut(&tid) else { return Ok(false) };
        if t.state != TournamentState::Constructing {
            return Ok(false);
        }
        let Some(player) = t.players.iter_mut().find(|p| p.name.eq_ignore_ascii_case(user)) else {
            return Err("Player not in tournament".into());
        };
        if main_names.len() < 40 {
            return Err("Limited deck must have at least 40 cards".into());
        }
        if main_names.len().saturating_add(sideboard_names.len()) > 250 {
            return Err("Submitted deck exceeds maximum size (250 cards)".into());
        }
        let mut remaining = player.pool.clone();
        let mut take_cards = |names: &[String]| -> Vec<LimitedCard> {
            let mut out = Vec::new();
            for n in names {
                if let Some(pos) = remaining.iter().position(|c| c.name.eq_ignore_ascii_case(n)) {
                    out.push(remaining.remove(pos));
                } else if crate::limited::is_basic_land_name(n) {
                    out.push(LimitedCard {
                        id: format!("basic-{}-{}", n, out.len()),
                        name: n.clone(),
                        set_code: t.sets.first().cloned().unwrap_or_else(|| "FDN".into()),
                        card_number: "1".into(),
                        rarity: "LAND".into(),
                        mana_value: 0,
                        colors: 0,
                        is_land: true,
                        is_creature: false,
                    });
                }
            }
            out
        };
        let main_cards = take_cards(main_names);
        if main_cards.len() < 40 {
            return Err("Limited deck must have at least 40 valid cards from your pool".into());
        }
        player.main_deck = main_cards;
        player.sideboard = take_cards(sideboard_names);
        player.sideboard.extend(remaining);
        player.deck_submitted = true;
        if t.players.iter().all(|p| p.deck_submitted || !p.human || p.quit) {
            let paired = t.pair_next_round().is_some();
            let pairing_cbs = if paired { t.pairing_callbacks() } else { Vec::new() };
            let view = t.tournament_view();
            let tid_c = t.tournament_id.clone();
            st.callbacks.push(EventCallback {
                user: None,
                method: "TOURNAMENT_UPDATE".into(),
                object_id: tid_c,
                data: view,
            });
            st.callbacks.extend(pairing_cbs);
        }
        Ok(true)
    }

    /// Records the final result of a tournament pairing match and emits `TOURNAMENT_UPDATE`.
    pub fn record_match_result(
        &self,
        tournament_id: Option<&str>,
        match_id: &str,
        winner: Option<&str>,
        p1_wins: i32,
        p2_wins: i32,
    ) -> bool {
        if match_id.is_empty() {
            return false;
        }
        let mut st = self.state.lock().unwrap();
        let tid = match tournament_id.filter(|s| !s.is_empty()) {
            Some(tid) => {
                st.by_table.get(tid).cloned().or_else(|| st.tournaments.contains_key(tid).then(|| tid.to_string()))
            }
            None => st
                .tournaments
                .iter()
                .find(|(_, t)| {
                    t.rounds.last().is_some_and(|r| r.pairings.iter().any(|p| p.match_id == match_id && !p.finished))
                })
                .map(|(k, _)| k.clone()),
        };
        let Some(tid) = tid else { return false };
        if !st.launched_pairings.contains_key(&(tid.clone(), match_id.to_string())) {
            return false;
        }
        let Some(t) = st.tournaments.get_mut(&tid) else { return false };
        let Some(pair) =
            t.rounds.last().and_then(|r| r.pairings.iter().find(|p| p.match_id == match_id && !p.finished))
        else {
            return false;
        };
        let Some(p2_id) = pair.player2.as_deref() else {
            return false;
        };
        let p1_id = pair.player1.as_str();
        let winner_id = match winner.filter(|w| !w.is_empty()) {
            Some(w) => {
                let Some(resolved) = t
                    .players
                    .iter()
                    .find(|p| p.player_id == w || p.name.eq_ignore_ascii_case(w))
                    .map(|p| p.player_id.clone())
                else {
                    return false;
                };
                if resolved != p1_id && resolved != p2_id {
                    return false;
                }
                Some(resolved)
            }
            None => None,
        };
        let prev_rounds = t.rounds.len();
        if !t.record_match_result(match_id, winner_id.as_deref(), p1_wins, p2_wins) {
            return false;
        }
        let next_round_cbs = if t.rounds.len() > prev_rounds { t.pairing_callbacks() } else { Vec::new() };
        let finished_now = t.state == TournamentState::Finished;
        let view = t.tournament_view();
        let tid_c = t.tournament_id.clone();
        st.launched_pairings.remove(&(tid.clone(), match_id.to_string()));
        st.callbacks.push(EventCallback {
            user: None,
            method: "TOURNAMENT_UPDATE".into(),
            object_id: tid_c.clone(),
            data: view.clone(),
        });
        st.callbacks.extend(next_round_cbs);
        if finished_now {
            st.callbacks.push(EventCallback {
                user: None,
                method: "TOURNAMENT_OVER".into(),
                object_id: tid_c,
                data: view,
            });
            prune_finished_tournaments(&mut st);
        }
        true
    }

    /// Records a tournament pairing match result using per-seat `(player_name, wins)` scores.
    pub fn record_match_result_by_names(
        &self,
        tournament_id: Option<&str>,
        match_id: &str,
        winner: Option<&str>,
        seat_wins: &[(String, i32)],
    ) -> bool {
        if match_id.is_empty() {
            return false;
        }
        let (p1_wins, p2_wins) = {
            let st = self.state.lock().unwrap();
            let tid = match tournament_id.filter(|s| !s.is_empty()) {
                Some(tid) => {
                    st.by_table.get(tid).cloned().or_else(|| st.tournaments.contains_key(tid).then(|| tid.to_string()))
                }
                None => st
                    .tournaments
                    .iter()
                    .find(|(_, t)| {
                        t.rounds
                            .last()
                            .is_some_and(|r| r.pairings.iter().any(|p| p.match_id == match_id && !p.finished))
                    })
                    .map(|(k, _)| k.clone()),
            };
            let Some(tid) = tid else { return false };
            let Some(t) = st.tournaments.get(&tid) else { return false };
            let Some(pair) =
                t.rounds.last().and_then(|r| r.pairings.iter().find(|p| p.match_id == match_id && !p.finished))
            else {
                return false;
            };
            let wins_for_id = |pid: &str| -> i32 {
                t.players
                    .iter()
                    .find(|p| p.player_id == pid)
                    .and_then(|p| {
                        seat_wins.iter().find(|(name, _)| name.eq_ignore_ascii_case(&p.name)).map(|(_, w)| *w)
                    })
                    .unwrap_or(0)
            };
            let p1w = wins_for_id(&pair.player1);
            let p2w = pair.player2.as_deref().map(wins_for_id).unwrap_or(0);
            (p1w, p2w)
        };
        self.record_match_result(tournament_id, match_id, winner, p1_wins, p2_wins)
    }

    pub async fn call(&self, caller: &Caller, request: &Request, catalog: Option<&Catalog>) -> Outcome {
        let p = |i: usize| request.params.get(i).cloned().unwrap_or(Value::Null);
        let str_p = |i: usize| request.params.get(i).and_then(Value::as_str).unwrap_or("").to_string();
        match request.method.as_str() {
            "roomCreateTournament" => {
                let Some(owner) = caller.user.clone() else {
                    return Outcome::error(INVALID_PARAMS, "Login required");
                };
                let room_id = str_p(1);
                let opts = p(2);
                let view = self.create_tournament(&owner, &room_id, &opts);
                Outcome::Result(view)
            }
            "roomJoinTournament" => {
                let Some(user) = caller.user.clone() else {
                    return Outcome::error(NOT_AUTHORIZED, "Login required");
                };
                let table_id = str_p(2);
                let player_type = str_p(4);
                let is_human = player_type.trim().is_empty() || player_type.trim().eq_ignore_ascii_case("HUMAN");
                let name = if is_human {
                    user.clone()
                } else {
                    let raw = str_p(3);
                    if raw.trim().is_empty() {
                        "Bot".to_string()
                    } else {
                        raw.trim().to_string()
                    }
                };
                let skill = p(5).as_i64().unwrap_or(5) as i32;
                let deck = request.params.get(6).filter(|v| v.is_object()).cloned();
                let password = str_p(7);
                match self.join_tournament_with_deck_as(
                    Some(&user),
                    &table_id,
                    &name,
                    &player_type,
                    skill,
                    &password,
                    deck,
                ) {
                    Ok(ok) => Outcome::Result(json!(ok)),
                    Err(e) => Outcome::error(INVALID_PARAMS, e),
                }
            }
            "roomWatchTournament" => {
                let Some(user) = caller.user.clone() else {
                    return Outcome::error(NOT_AUTHORIZED, "Login required");
                };
                let table_id = str_p(1);
                let password = str_p(2);
                match self.watch_tournament_as(&table_id, &user, caller.admin, &password) {
                    Ok(ok) => Outcome::Result(json!(ok)),
                    Err(e) => Outcome::error(NOT_AUTHORIZED, e),
                }
            }
            "tournamentStart" => {
                let Some(user) = caller.user.clone() else {
                    return Outcome::error(INVALID_PARAMS, "Login required");
                };
                let table_id = str_p(2);
                match self.start_tournament(&table_id, &user, catalog).await {
                    Ok(ok) => Outcome::Result(json!(ok)),
                    Err(e) => Outcome::error(INVALID_PARAMS, e),
                }
            }
            "tournamentJoin" => {
                let Some(user) = caller.user.clone() else {
                    return Outcome::error(INVALID_PARAMS, "Login required");
                };
                let tid = str_p(0);
                self.tournament_join(&tid, &user);
                Outcome::Result(json!(true))
            }
            "tournamentQuit" => {
                let Some(user) = caller.user.clone() else {
                    return Outcome::error(INVALID_PARAMS, "Login required");
                };
                let tid = str_p(0);
                self.tournament_quit(&tid, &user);
                Outcome::Result(json!(true))
            }
            "tournamentFindById" => {
                let tid = str_p(0);
                let st = self.state.lock().unwrap();
                let view = st.tournaments.get(&tid).map(TournamentSession::tournament_view).unwrap_or(Value::Null);
                Outcome::Result(view)
            }
            "draftJoin" => {
                let Some(user) = caller.user.clone() else {
                    return Outcome::error(INVALID_PARAMS, "Login required");
                };
                let did = str_p(0);
                self.draft_join(&did, &user);
                Outcome::Result(json!(true))
            }
            "draftQuit" => {
                let Some(user) = caller.user.clone() else {
                    return Outcome::error(INVALID_PARAMS, "Login required");
                };
                let did = str_p(0);
                self.draft_quit(&did, &user);
                Outcome::Result(json!(true))
            }
            "sendDraftCardPick" => {
                let Some(user) = caller.user.clone() else {
                    return Outcome::error(INVALID_PARAMS, "Login required");
                };
                let did = str_p(0);
                let card_id = str_p(2);
                match self.draft_pick(&did, &user, &card_id) {
                    Ok(v) => Outcome::Result(v),
                    Err(e) => Outcome::error(INVALID_PARAMS, e),
                }
            }
            "sendDraftCardMark" => {
                let Some(user) = caller.user.clone() else {
                    return Outcome::error(INVALID_PARAMS, "Login required");
                };
                let did = str_p(0);
                let card_id = request.params.get(2).and_then(Value::as_str).map(String::from);
                self.draft_mark(&did, &user, card_id);
                Outcome::Result(json!(true))
            }
            "draftSetBoosterLoaded" => {
                let Some(user) = caller.user.clone() else {
                    return Outcome::error(INVALID_PARAMS, "Login required");
                };
                let did = str_p(0);
                self.draft_booster_loaded(&did, &user);
                Outcome::Result(json!(true))
            }
            _ => Outcome::Declined,
        }
    }

    pub fn create_tournament(&self, owner: &str, room_id: &str, opts: &Value) -> Value {
        let mut st = self.state.lock().unwrap();
        st.seq += 1;
        let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let seed = now_ms ^ (st.seq.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut rng = SeededRng::new(seed);
        let tournament_id = rng.next_uuid();
        let table_id = rng.next_uuid();
        let tournament_type = opts["tournamentType"].as_str().unwrap_or("Booster Draft Swiss").to_string();
        let lower = tournament_type.to_ascii_lowercase();
        let format = if lower.contains("sealed") {
            TournamentFormat::Sealed
        } else if lower.contains("cube") {
            TournamentFormat::Draft(DraftKind::Cube)
        } else if lower.contains("chaos") {
            TournamentFormat::Draft(DraftKind::Chaos)
        } else if lower.contains("rich man") {
            TournamentFormat::Draft(DraftKind::RichMan)
        } else if lower.contains("draft") {
            TournamentFormat::Draft(DraftKind::Booster)
        } else {
            TournamentFormat::Constructed
        };
        let pairing_system =
            if lower.contains("elimination") { PairingSystem::SingleElimination } else { PairingSystem::Swiss };
        let mut sets: Vec<String> = opts["setCodes"]
            .as_array()
            .or_else(|| opts["boosters"].as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
            .filter(|v: &Vec<String>| !v.is_empty())
            .unwrap_or_else(|| vec!["FDN".into(), "FDN".into(), "FDN".into()]);
        sets.truncate(MAX_TOURNAMENT_SETS);
        let max_players =
            opts["numberSeats"].as_u64().or_else(|| opts["seats"].as_u64()).unwrap_or(8).clamp(2, 64) as usize;
        let total_rounds = opts["numberRounds"].as_u64().unwrap_or(3).clamp(1, 10) as usize;
        let wins_needed = opts["winsNeeded"].as_u64().unwrap_or(2).clamp(1, 5) as usize;
        let construct_secs = opts["constructionTime"].as_u64().unwrap_or(600) as u32;
        let name = opts["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&tournament_type).to_string();
        let cube_name = opts["draftCubeName"].as_str().filter(|s| !s.is_empty()).map(String::from);
        let password = opts["password"].as_str().unwrap_or("").to_string();

        let session = TournamentSession {
            tournament_id: tournament_id.clone(),
            table_id: table_id.clone(),
            room_id: room_id.to_string(),
            name,
            owner: owner.to_string(),
            tournament_type,
            format,
            pairing_system,
            sets,
            cube_name,
            max_players,
            total_rounds,
            wins_needed,
            construct_secs,
            password,
            state: TournamentState::Waiting,
            players: Vec::new(),
            watchers: HashSet::new(),
            draft_id: None,
            rounds: Vec::new(),
            created_ms: now_ms,
            seed,
        };
        let view = session.table_view();
        st.by_table.insert(table_id, tournament_id.clone());
        st.tournaments.insert(tournament_id, session);
        prune_finished_tournaments(&mut st);
        view
    }

    pub fn join_tournament(
        &self,
        table_id: &str,
        name: &str,
        player_type: &str,
        skill: i32,
        password: &str,
    ) -> Result<bool, String> {
        self.join_tournament_with_deck(table_id, name, player_type, skill, password, None)
    }

    pub fn join_tournament_with_deck(
        &self,
        table_id: &str,
        name: &str,
        player_type: &str,
        skill: i32,
        password: &str,
        deck: Option<Value>,
    ) -> Result<bool, String> {
        self.join_tournament_with_deck_as(None, table_id, name, player_type, skill, password, deck)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn join_tournament_with_deck_as(
        &self,
        caller: Option<&str>,
        table_id: &str,
        name: &str,
        player_type: &str,
        skill: i32,
        password: &str,
        deck: Option<Value>,
    ) -> Result<bool, String> {
        let mut st = self.state.lock().unwrap();
        let tid = st
            .by_table
            .get(table_id)
            .cloned()
            .or_else(|| st.tournaments.contains_key(table_id).then(|| table_id.to_string()))
            .ok_or("Tournament table not found")?;
        let t = st.tournaments.get_mut(&tid).ok_or("Tournament not found")?;
        if t.state != TournamentState::Waiting {
            return Err("Tournament has already started".into());
        }
        if t.players.len() >= t.max_players {
            return Err("Tournament is full".into());
        }
        if !t.password.is_empty() && t.password != password && !caller.is_some_and(|c| t.owner.eq_ignore_ascii_case(c))
        {
            return Err("Wrong tournament password".into());
        }
        let human = player_type.trim().is_empty() || player_type.trim().eq_ignore_ascii_case("HUMAN");
        if !human {
            if let Some(c) = caller {
                if !t.owner.eq_ignore_ascii_case(c) {
                    return Err("Only the tournament owner can add AI players".into());
                }
            }
        }
        if human && t.players.iter().any(|p| p.human && p.name.eq_ignore_ascii_case(name)) {
            return Err("Player is already in this tournament".into());
        }
        let mut rng = SeededRng::new(t.seed.wrapping_add(t.players.len() as u64 + 17));
        t.players.push(TournamentPlayer {
            player_id: rng.next_uuid(),
            name: name.to_string(),
            human,
            skill,
            eliminated: false,
            quit: false,
            pool: Vec::new(),
            deck_submitted: false,
            main_deck: Vec::new(),
            sideboard: Vec::new(),
            constructed_deck: deck,
            match_points: 0,
            match_wins: 0,
            match_losses: 0,
            match_draws: 0,
            game_wins: 0,
            game_losses: 0,
            opponents_faced: Vec::new(),
            had_bye: false,
        });
        Ok(true)
    }

    pub fn watch_tournament(&self, table_id: &str, user: &str) -> bool {
        self.watch_tournament_as(table_id, user, false, "").unwrap_or(false)
    }

    pub fn watch_tournament_as(
        &self,
        table_id: &str,
        user: &str,
        is_admin: bool,
        password: &str,
    ) -> Result<bool, String> {
        let mut st = self.state.lock().unwrap();
        let tid = st
            .by_table
            .get(table_id)
            .cloned()
            .or_else(|| st.tournaments.contains_key(table_id).then(|| table_id.to_string()));
        let Some(tid) = tid else { return Ok(false) };
        let Some(t) = st.tournaments.get_mut(&tid) else { return Ok(false) };
        if !t.password.is_empty() && !is_admin {
            let is_member =
                t.owner.eq_ignore_ascii_case(user) || t.players.iter().any(|p| p.name.eq_ignore_ascii_case(user));
            if !is_member && t.password != password {
                return Err("Wrong tournament password".into());
            }
        }
        t.watchers.insert(user.to_string());
        Ok(true)
    }

    pub async fn start_tournament(
        &self,
        table_id: &str,
        user: &str,
        catalog: Option<&Catalog>,
    ) -> Result<bool, String> {
        // Snapshot the sets/cube needed so we don't hold the mutex across async catalog queries
        let (tid, format, sets, cube_name, num_players, seed) = {
            let st = self.state.lock().unwrap();
            let tid = st
                .by_table
                .get(table_id)
                .cloned()
                .or_else(|| st.tournaments.contains_key(table_id).then(|| table_id.to_string()))
                .ok_or("Tournament not found")?;
            let t = st.tournaments.get(&tid).ok_or("Tournament not found")?;
            if !t.owner.eq_ignore_ascii_case(user) {
                return Err("Only the tournament owner can start it".into());
            }
            if t.state != TournamentState::Waiting {
                return Err("Tournament has already started".into());
            }
            if t.players.len() < 2 {
                return Err("Need at least 2 players to start".into());
            }
            (tid, t.format, t.sets.clone(), t.cube_name.clone(), t.players.len(), t.seed)
        };

        // Load card pools asynchronously from Catalog if available
        let mut pools_by_set: HashMap<String, (BoosterSetInfo, Vec<LimitedCard>)> = HashMap::new();
        if let Some(cat) = catalog {
            for code in &sets {
                if !pools_by_set.contains_key(code) {
                    if let Ok((info, cards)) = cat.booster_pool(code).await {
                        pools_by_set.insert(code.clone(), (info, cards));
                    }
                }
            }
        }
        let cube_pool: Vec<LimitedCard> = if let (Some(cat), Some(cname)) = (catalog, &cube_name) {
            cat.cube_pool(cname).await.unwrap_or_default()
        } else {
            Vec::new()
        };

        let mut st = self.state.lock().unwrap();
        let mut rng = SeededRng::new(seed ^ 0xD4AF_7123);
        let mut pending_callbacks = Vec::new();
        let mut new_draft: Option<DraftSession> = None;

        {
            let t = st.tournaments.get_mut(&tid).ok_or("Tournament not found")?;
            if t.state != TournamentState::Waiting {
                return Err("Tournament has already started".into());
            }
            match format {
                TournamentFormat::Draft(kind) => {
                    let draft_id = rng.next_uuid();
                    let packs_per_seat = sets.len().max(3);
                    let seat_packs: Vec<Vec<Vec<LimitedCard>>> = if kind == DraftKind::Cube && !cube_pool.is_empty() {
                        generate_cube_packs(&cube_pool, num_players, packs_per_seat, 15, &mut rng)
                    } else {
                        (0..num_players)
                            .map(|_| {
                                (0..packs_per_seat)
                                    .map(|p_idx| {
                                        let code = &sets[p_idx % sets.len()];
                                        if let Some((info, pool)) = pools_by_set.get(code) {
                                            generate_booster(info, pool, &mut rng)
                                        } else {
                                            Vec::new()
                                        }
                                    })
                                    .collect()
                            })
                            .collect()
                    };
                    let seats: Vec<DraftSeat> = t
                        .players
                        .iter()
                        .zip(seat_packs)
                        .map(|(p, packs)| DraftSeat {
                            player_id: p.player_id.clone(),
                            name: p.name.clone(),
                            human: p.human,
                            bot_replaced: false,
                            picked: Vec::new(),
                            marked: None,
                            booster_loaded: !p.human,
                            current_pack: None,
                            unopened_packs: packs,
                            picked_this_step: false,
                        })
                        .collect();
                    let mut draft = DraftSession {
                        draft_id: draft_id.clone(),
                        tournament_id: t.tournament_id.clone(),
                        kind,
                        sets: sets.clone(),
                        seats,
                        booster_num: 0,
                        pick_num: 0,
                        total_boosters: packs_per_seat,
                        pick_timeout_secs: 75,
                        finished: false,
                        seed: rng.next_u64(),
                    };
                    draft.open_next_booster(None);
                    t.draft_id = Some(draft_id.clone());
                    t.state = TournamentState::Drafting;
                    for p in &t.players {
                        if p.human {
                            pending_callbacks.push(EventCallback {
                                user: Some(p.name.clone()),
                                method: "START_TOURNAMENT".into(),
                                object_id: t.tournament_id.clone(),
                                data: json!({"tableId": t.table_id, "tournamentId": t.tournament_id}),
                            });
                            pending_callbacks.push(EventCallback {
                                user: Some(p.name.clone()),
                                method: "START_DRAFT".into(),
                                object_id: draft_id.clone(),
                                data: json!({"tableId": t.table_id, "draftId": draft_id}),
                            });
                        }
                    }
                    new_draft = Some(draft);
                }
                TournamentFormat::Sealed => {
                    let pack_count = sets.len().max(6);
                    let default_set = sets.first().cloned().unwrap_or_else(|| "FDN".into());
                    for p in &mut t.players {
                        let mut pool = Vec::new();
                        for idx in 0..pack_count {
                            let code = &sets[idx % sets.len()];
                            if let Some((info, cards)) = pools_by_set.get(code) {
                                pool.extend(generate_booster(info, cards, &mut rng));
                            }
                        }
                        if !p.human {
                            let built = auto_build_limited_deck(&pool, &default_set, &mut rng);
                            p.main_deck = built.main;
                            p.sideboard = built.sideboard;
                            p.deck_submitted = true;
                        }
                        p.pool = pool;
                    }
                    t.state = TournamentState::Constructing;
                    for p in &t.players {
                        if p.human {
                            pending_callbacks.push(EventCallback {
                                user: Some(p.name.clone()),
                                method: "START_TOURNAMENT".into(),
                                object_id: t.tournament_id.clone(),
                                data: json!({"tableId": t.table_id, "tournamentId": t.tournament_id}),
                            });
                            pending_callbacks.push(EventCallback {
                                user: Some(p.name.clone()),
                                method: "CONSTRUCT".into(),
                                object_id: t.table_id.clone(),
                                data: json!({
                                    "currentTableId": t.table_id,
                                    "tableId": t.table_id,
                                    "time": t.construct_secs,
                                    "timeout": t.construct_secs,
                                    "deck": limited_pool_to_deck_view(&p.pool),
                                }),
                            });
                        }
                    }
                    if t.players.iter().all(|p| p.deck_submitted) && t.pair_next_round().is_some() {
                        pending_callbacks.extend(t.pairing_callbacks());
                    }
                }
                TournamentFormat::Constructed => {
                    for p in &mut t.players {
                        p.deck_submitted = true;
                    }
                    let paired = t.pair_next_round().is_some();
                    for p in &t.players {
                        if p.human {
                            pending_callbacks.push(EventCallback {
                                user: Some(p.name.clone()),
                                method: "START_TOURNAMENT".into(),
                                object_id: t.tournament_id.clone(),
                                data: json!({"tableId": t.table_id, "tournamentId": t.tournament_id}),
                            });
                        }
                    }
                    if paired {
                        pending_callbacks.extend(t.pairing_callbacks());
                    }
                }
            }
        }
        if let Some(d) = new_draft {
            st.drafts.insert(d.draft_id.clone(), d);
        }
        st.callbacks.extend(pending_callbacks);
        Ok(true)
    }

    fn tournament_join(&self, tid: &str, user: &str) {
        let mut st = self.state.lock().unwrap();
        if let Some(t) = st.tournaments.get(tid) {
            let view = t.tournament_view();
            st.callbacks.push(EventCallback {
                user: Some(user.to_string()),
                method: "TOURNAMENT_INIT".into(),
                object_id: tid.to_string(),
                data: view,
            });
        }
    }

    fn tournament_quit(&self, tid: &str, user: &str) {
        let mut st = self.state.lock().unwrap();
        if let Some(t) = st.tournaments.get_mut(tid) {
            if let Some(p) = t.players.iter_mut().find(|p| p.name.eq_ignore_ascii_case(user)) {
                p.quit = true;
                p.eliminated = true;
            }
            let view = t.tournament_view();
            st.callbacks.push(EventCallback {
                user: None,
                method: "TOURNAMENT_UPDATE".into(),
                object_id: tid.to_string(),
                data: view,
            });
        }
    }

    fn draft_join(&self, did: &str, user: &str) {
        let mut st = self.state.lock().unwrap();
        if let Some(d) = st.drafts.get(did) {
            let view = d.draft_view();
            let pick = d.seat_of_user(user).map(|idx| d.pick_view(idx));
            st.callbacks.push(EventCallback {
                user: Some(user.to_string()),
                method: "DRAFT_INIT".into(),
                object_id: did.to_string(),
                data: view,
            });
            if let Some(pv) = pick {
                st.callbacks.push(EventCallback {
                    user: Some(user.to_string()),
                    method: "DRAFT_PICK".into(),
                    object_id: did.to_string(),
                    data: pv,
                });
            }
        }
    }

    fn draft_quit(&self, did: &str, user: &str) {
        let mut st = self.state.lock().unwrap();
        let mut finished_info = None;
        if let Some(d) = st.drafts.get_mut(did) {
            if let Some(idx) = d.seat_of_user(user) {
                d.seats[idx].bot_replaced = true;
                d.advance_bots(None);
                if d.finished {
                    finished_info = Some((d.tournament_id.clone(), d.seats.clone(), d.sets.clone(), d.seed));
                }
            }
        }
        if let Some((tid, seats, sets, seed)) = finished_info {
            Self::finish_draft_into_construct(&mut st, did, &tid, &seats, &sets, seed);
        }
    }

    fn draft_pick(&self, did: &str, user: &str, card_id: &str) -> Result<Value, String> {
        let mut st = self.state.lock().unwrap();
        let mut finished_info = None;
        let result = {
            let d = st.drafts.get_mut(did).ok_or("Draft not found")?;
            let idx = d.seat_of_user(user).ok_or("Player not in draft")?;
            let pv = d.pick(idx, card_id, None)?;
            if d.finished {
                finished_info = Some((d.tournament_id.clone(), d.seats.clone(), d.sets.clone(), d.seed));
            }
            pv
        };
        if let Some((tid, seats, sets, seed)) = finished_info {
            Self::finish_draft_into_construct(&mut st, did, &tid, &seats, &sets, seed);
        } else if let Some(d) = st.drafts.get(did) {
            let dv = d.draft_view();
            let mut cbs = Vec::new();
            for (idx, s) in d.seats.iter().enumerate() {
                if s.human && !s.bot_replaced {
                    cbs.push(EventCallback {
                        user: Some(s.name.clone()),
                        method: "DRAFT_UPDATE".into(),
                        object_id: did.to_string(),
                        data: dv.clone(),
                    });
                    if !s.picked_this_step {
                        cbs.push(EventCallback {
                            user: Some(s.name.clone()),
                            method: "DRAFT_PICK".into(),
                            object_id: did.to_string(),
                            data: d.pick_view(idx),
                        });
                    }
                }
            }
            st.callbacks.extend(cbs);
        }
        Ok(result)
    }

    fn draft_mark(&self, did: &str, user: &str, card_id: Option<String>) {
        let mut st = self.state.lock().unwrap();
        if let Some(d) = st.drafts.get_mut(did) {
            if let Some(idx) = d.seat_of_user(user) {
                d.seats[idx].marked = card_id;
            }
        }
    }

    fn draft_booster_loaded(&self, did: &str, user: &str) {
        let mut st = self.state.lock().unwrap();
        if let Some(d) = st.drafts.get_mut(did) {
            if let Some(idx) = d.seat_of_user(user) {
                d.seats[idx].booster_loaded = true;
            }
        }
    }

    fn finish_draft_into_construct(
        st: &mut EventState,
        did: &str,
        tid: &str,
        seats: &[DraftSeat],
        sets: &[String],
        seed: u64,
    ) {
        st.callbacks.push(EventCallback {
            user: None,
            method: "DRAFT_OVER".into(),
            object_id: did.to_string(),
            data: json!({"draftId": did}),
        });
        let Some(t) = st.tournaments.get_mut(tid) else { return };
        let default_set = sets.first().cloned().unwrap_or_else(|| "FDN".into());
        let mut rng = SeededRng::new(seed ^ 0xC045_7890);
        for (p, s) in t.players.iter_mut().zip(seats.iter()) {
            p.pool = s.picked.clone();
            if !p.human || s.bot_replaced {
                let built = auto_build_limited_deck(&p.pool, &default_set, &mut rng);
                p.main_deck = built.main;
                p.sideboard = built.sideboard;
                p.deck_submitted = true;
            }
        }
        t.state = TournamentState::Constructing;
        let table_id = t.table_id.clone();
        let construct_secs = t.construct_secs;
        let mut cbs = Vec::new();
        for p in &t.players {
            if p.human && !p.deck_submitted {
                cbs.push(EventCallback {
                    user: Some(p.name.clone()),
                    method: "CONSTRUCT".into(),
                    object_id: table_id.clone(),
                    data: json!({
                        "currentTableId": table_id,
                        "tableId": table_id,
                        "time": construct_secs,
                        "timeout": construct_secs,
                        "deck": limited_pool_to_deck_view(&p.pool),
                    }),
                });
            }
        }
        if t.players.iter().all(|p| p.deck_submitted) && t.pair_next_round().is_some() {
            cbs.extend(t.pairing_callbacks());
        }
        st.callbacks.extend(cbs);
    }
}

fn default_tournament_deck(limited: bool, red: bool) -> Value {
    if limited {
        if red {
            json!({
                "name": "Limited Red",
                "cards": [
                    {"cardName": "Mountain", "amount": 17},
                    {"cardName": "Raging Goblin", "amount": 8},
                    {"cardName": "Goblin Piker", "amount": 8},
                    {"cardName": "Lightning Bolt", "amount": 7},
                ],
                "sideboard": [],
            })
        } else {
            json!({
                "name": "Limited Green",
                "cards": [
                    {"cardName": "Forest", "amount": 17},
                    {"cardName": "Llanowar Elves", "amount": 8},
                    {"cardName": "Grizzly Bears", "amount": 8},
                    {"cardName": "Giant Growth", "amount": 7},
                ],
                "sideboard": [],
            })
        }
    } else if red {
        json!({
            "name": "Constructed Red",
            "cards": [
                {"cardName": "Mountain", "amount": 24},
                {"cardName": "Raging Goblin", "amount": 12},
                {"cardName": "Goblin Piker", "amount": 12},
                {"cardName": "Lightning Bolt", "amount": 12},
            ],
            "sideboard": [],
        })
    } else {
        json!({
            "name": "Constructed Green",
            "cards": [
                {"cardName": "Forest", "amount": 24},
                {"cardName": "Llanowar Elves", "amount": 12},
                {"cardName": "Grizzly Bears", "amount": 12},
                {"cardName": "Giant Growth", "amount": 12},
            ],
            "sideboard": [],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_packs(seats: usize, packs: usize, size: usize) -> Vec<Vec<Vec<LimitedCard>>> {
        let mut rng = SeededRng::new(12345);
        (0..seats)
            .map(|s| {
                (0..packs)
                    .map(|p| {
                        (0..size)
                            .map(|c| LimitedCard {
                                id: rng.next_uuid(),
                                name: format!("Card-{s}-{p}-{c}"),
                                set_code: "TST".into(),
                                card_number: format!("{c}"),
                                rarity: if c == 0 { "RARE" } else { "COMMON" }.into(),
                                mana_value: (c % 4 + 1) as i32,
                                colors: 1u8 << (c % 5),
                                is_land: false,
                                is_creature: true,
                            })
                            .collect()
                    })
                    .collect()
            })
            .collect()
    }

    #[test]
    fn eight_player_draft_runs_three_packs_lrl_and_bot_replacement() {
        let packs = test_packs(8, 3, 15);
        let seats: Vec<DraftSeat> = (0..8)
            .map(|i| DraftSeat {
                player_id: format!("p{i}"),
                name: format!("Player{i}"),
                human: i == 0,
                bot_replaced: false,
                picked: Vec::new(),
                marked: None,
                booster_loaded: i != 0,
                current_pack: None,
                unopened_packs: packs[i].clone(),
                picked_this_step: false,
            })
            .collect();
        let mut draft = DraftSession {
            draft_id: "d1".into(),
            tournament_id: "t1".into(),
            kind: DraftKind::Booster,
            sets: vec!["TST".into(); 3],
            seats,
            booster_num: 0,
            pick_num: 0,
            total_boosters: 3,
            pick_timeout_secs: 60,
            finished: false,
            seed: 7,
        };
        draft.open_next_booster(None);
        assert_eq!(draft.booster_num, 1);
        assert_eq!(draft.pass_direction(), 1);
        // Human makes 45 picks across 3 packs
        for _ in 0..45 {
            let cid = draft.seats[0].current_pack.as_ref().unwrap()[0].id.clone();
            let _ = draft.pick(0, &cid, None).unwrap();
        }
        assert!(draft.finished);
        for s in &draft.seats {
            assert_eq!(s.picked.len(), 45);
        }
    }

    #[test]
    fn swiss_and_single_elimination_tournaments_pair_and_score() {
        let mgr = EventManager::new();
        let tv = mgr.create_tournament(
            "Alice",
            "room-1",
            &json!({"tournamentType": "Constructed Swiss", "numberSeats": 4, "numberRounds": 2}),
        );
        let listed = mgr.list_tables();
        let listed_row = &listed.as_array().unwrap()[0];
        assert_eq!(listed_row["tableName"], tv["tableName"]);
        assert_eq!(listed_row["isTournament"], true);
        assert_eq!(listed_row["passworded"], false);
        assert_eq!(listed_row["tableState"], "WAITING");
        assert_eq!(listed_row["seatsInfo"], "0/4");
        assert_eq!(listed_row["spectatorsAllowed"], true);
        let table_id = tv["tableId"].as_str().unwrap().to_string();
        let tid = tv["tournamentId"].as_str().unwrap().to_string();
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            mgr.join_tournament(&table_id, name, "HUMAN", 5, "").unwrap();
        }
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(mgr.start_tournament(&table_id, "Alice", None)).unwrap();
        {
            let mut st = mgr.state.lock().unwrap();
            let t = st.tournaments.get_mut(&tid).unwrap();
            assert_eq!(t.state, TournamentState::Dueling);
            assert_eq!(t.rounds.len(), 1);
            assert_eq!(t.rounds[0].pairings.len(), 2);
            let m1 = t.rounds[0].pairings[0].match_id.clone();
            let p1 = t.rounds[0].pairings[0].player1.clone();
            let m2 = t.rounds[0].pairings[1].match_id.clone();
            let p2 = t.rounds[0].pairings[1].player1.clone();
            assert!(t.record_match_result(&m1, Some(&p1), 2, 0));
            assert!(t.record_match_result(&m2, Some(&p2), 2, 1));
            // Round 2 should pair the two 1-0 winners against each other
            assert_eq!(t.rounds.len(), 2);
            let r2 = &t.rounds[1].pairings;
            assert_eq!(r2.len(), 2);
            assert!(r2.iter().any(|p| (p.player1 == p1 && p.player2.as_deref() == Some(p2.as_str()))
                || (p.player1 == p2 && p.player2.as_deref() == Some(p1.as_str()))));
        }
    }

    #[tokio::test]
    async fn security_record_match_result_requires_launched_pairing_and_valid_winner() {
        let mgr = EventManager::new();
        let tv = mgr.create_tournament(
            "Alice",
            "room-1",
            &json!({"tournamentType": "Constructed Swiss", "numberSeats": 4, "numberRounds": 2}),
        );
        let table_id = tv["tableId"].as_str().unwrap().to_string();
        let tid = tv["tournamentId"].as_str().unwrap().to_string();
        for name in ["Alice", "Bob", "Carol", "Dave"] {
            mgr.join_tournament(&table_id, name, "HUMAN", 5, "").unwrap();
        }
        mgr.start_tournament(&table_id, "Alice", None).await.unwrap();

        let (m1, p1, outsider) = {
            let st = mgr.state.lock().unwrap();
            let t = st.tournaments.get(&tid).unwrap();
            let pair = &t.rounds[0].pairings[0];
            let p2 = pair.player2.as_deref().unwrap();
            let outsider =
                t.players.iter().find(|p| p.player_id != pair.player1 && p.player_id != p2).unwrap().player_id.clone();
            (pair.match_id.clone(), pair.player1.clone(), outsider)
        };

        // Unlaunched pairing rejected
        assert!(!mgr.record_match_result(Some(&tid), &m1, Some(&p1), 2, 0));

        // Once server marks pairing launched, outsider and unknown winners are still rejected
        mgr.register_launched_pairing(&tid, &m1, "server-table-1");
        assert!(!mgr.record_match_result(Some(&tid), &m1, Some(&outsider), 2, 0));
        assert!(!mgr.record_match_result(Some(&tid), &m1, Some("NoSuchPlayer"), 2, 0));

        // Valid pairing player accepted, then replay rejected
        assert!(mgr.record_match_result(Some(&tid), &m1, Some(&p1), 2, 0));
        assert!(!mgr.record_match_result(Some(&tid), &m1, Some(&p1), 2, 0));
    }

    #[tokio::test]
    async fn security_join_tournament_and_start_enforce_owner_name_duplicates_and_waiting() {
        let mgr = EventManager::new();
        let tv = mgr.create_tournament(
            "Alice",
            "room-1",
            &json!({"tournamentType": "Constructed Swiss", "numberSeats": 4, "password": "tpass"}),
        );
        let table_id = tv["tableId"].as_str().unwrap().to_string();
        let tid = tv["tournamentId"].as_str().unwrap().to_string();
        let bob = Caller { user: Some("Bob".into()), connection: 2, ..Caller::default() };
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };

        // Non-owner cannot add AI seat (with or without password)
        assert!(matches!(
            mgr.call(
                &bob,
                &Request {
                    id: Some(json!(1)),
                    method: "roomJoinTournament".into(),
                    params: vec![
                        json!("s2"),
                        json!("room-1"),
                        json!(table_id),
                        json!("Bot"),
                        json!("COMPUTER_MAD"),
                        json!(5),
                        json!(null),
                        json!("tpass")
                    ],
                },
                None,
            )
            .await,
            Outcome::Error { .. }
        ));
        assert!(matches!(
            mgr.call(
                &bob,
                &Request {
                    id: Some(json!(2)),
                    method: "roomJoinTournament".into(),
                    params: vec![
                        json!("s2"),
                        json!("room-1"),
                        json!(table_id),
                        json!("Bot"),
                        json!("COMPUTER_MAD"),
                        json!(5),
                        json!(null),
                        json!("")
                    ],
                },
                None,
            )
            .await,
            Outcome::Error { .. }
        ));

        // Human name spoof forced to caller ("Bob")
        assert_eq!(
            mgr.call(
                &bob,
                &Request {
                    id: Some(json!(3)),
                    method: "roomJoinTournament".into(),
                    params: vec![
                        json!("s2"),
                        json!("room-1"),
                        json!(table_id),
                        json!("Alice"),
                        json!("HUMAN"),
                        json!(5),
                        json!(null),
                        json!("tpass")
                    ],
                },
                None,
            )
            .await,
            Outcome::Result(json!(true))
        );
        // Duplicate human rejected
        assert!(matches!(
            mgr.call(
                &bob,
                &Request {
                    id: Some(json!(4)),
                    method: "roomJoinTournament".into(),
                    params: vec![
                        json!("s2"),
                        json!("room-1"),
                        json!(table_id),
                        json!("Bob"),
                        json!("HUMAN"),
                        json!(5),
                        json!(null),
                        json!("tpass")
                    ],
                },
                None,
            )
            .await,
            Outcome::Error { .. }
        ));

        // Owner can join and add AI without supplying password again
        assert_eq!(
            mgr.call(
                &alice,
                &Request {
                    id: Some(json!(5)),
                    method: "roomJoinTournament".into(),
                    params: vec![
                        json!("s1"),
                        json!("room-1"),
                        json!(table_id),
                        json!("Alice"),
                        json!("HUMAN"),
                        json!(5)
                    ],
                },
                None,
            )
            .await,
            Outcome::Result(json!(true))
        );
        {
            let st = mgr.state.lock().unwrap();
            let t = st.tournaments.get(&tid).unwrap();
            let names: Vec<&str> = t.players.iter().map(|p| p.name.as_str()).collect();
            assert_eq!(names, vec!["Bob", "Alice"]);
        }

        // First start succeeds; second start fails because state != Waiting
        assert!(mgr.start_tournament(&table_id, "Alice", None).await.is_ok());
        assert!(mgr.start_tournament(&table_id, "Alice", None).await.is_err());

        // Chat policy check on passworded tournament
        let tchat = mgr.tournament_chat_id(&tid).unwrap();
        assert_eq!(mgr.can_join_tournament_chat(&tchat, "Alice"), Some(true));
        assert_eq!(mgr.can_join_tournament_chat(&tchat, "Bob"), Some(true));
        assert_eq!(mgr.can_join_tournament_chat(&tchat, "Stranger"), Some(false));
        assert_eq!(mgr.can_join_tournament_chat("tourney-chat-unknown", "Alice"), None);
    }

    #[test]
    fn pass2_watch_password_limited_deck_bounds_sets_cap_and_prune() {
        let mgr = EventManager::new();
        let many_sets: Vec<Value> = (0..25).map(|i| json!(format!("S{i:02}"))).collect();
        let tv = mgr.create_tournament(
            "Alice",
            "room-1",
            &json!({
                "tournamentType": "Sealed Swiss",
                "numberSeats": 2,
                "password": "tpass",
                "setCodes": many_sets,
            }),
        );
        let table_id = tv["tableId"].as_str().unwrap().to_string();
        let tid = tv["tournamentId"].as_str().unwrap().to_string();
        {
            let st = mgr.state.lock().unwrap();
            assert_eq!(st.tournaments.get(&tid).unwrap().sets.len(), MAX_TOURNAMENT_SETS);
        }

        let bob = Caller { user: Some("Bob".into()), connection: 2, ..Caller::default() };
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };
        let rt = tokio::runtime::Runtime::new().unwrap();

        // #16: passworded tournament watch rejects non-member without password, allows with password or owner
        assert!(matches!(
            rt.block_on(mgr.call(
                &bob,
                &Request {
                    id: Some(json!(1)),
                    method: "roomWatchTournament".into(),
                    params: vec![json!("s2"), json!(table_id)],
                },
                None,
            )),
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert_eq!(
            rt.block_on(mgr.call(
                &bob,
                &Request {
                    id: Some(json!(2)),
                    method: "roomWatchTournament".into(),
                    params: vec![json!("s2"), json!(table_id), json!("tpass")],
                },
                None,
            )),
            Outcome::Result(json!(true))
        );
        assert_eq!(
            rt.block_on(mgr.call(
                &alice,
                &Request {
                    id: Some(json!(3)),
                    method: "roomWatchTournament".into(),
                    params: vec![json!("s1"), json!(table_id)],
                },
                None,
            )),
            Outcome::Result(json!(true))
        );

        // #17: submit_limited_deck enforces >= 40 valid cards and <= 250 total cards
        mgr.join_tournament(&table_id, "Alice", "HUMAN", 5, "tpass").unwrap();
        mgr.join_tournament(&table_id, "Bot", "COMPUTER_MAD", 5, "tpass").unwrap();
        rt.block_on(mgr.start_tournament(&table_id, "Alice", None)).unwrap();
        let short_deck: Vec<String> = vec!["Mountain".into(); 39];
        assert!(mgr.submit_limited_deck(&table_id, "Alice", &short_deck, &[]).is_err());
        let oversized_deck: Vec<String> = vec!["Mountain".into(); 251];
        assert!(mgr.submit_limited_deck(&table_id, "Alice", &oversized_deck, &[]).is_err());
        let valid_deck: Vec<String> = vec!["Mountain".into(); 40];
        assert!(mgr.submit_limited_deck(&table_id, "Alice", &valid_deck, &[]).unwrap());

        // #22c: finished tournaments are pruned past MAX_FINISHED_TOURNAMENTS (100)
        for i in 0..105 {
            let v = mgr.create_tournament("Alice", "room-1", &json!({"name": format!("Old {i}")}));
            let old_tid = v["tournamentId"].as_str().unwrap().to_string();
            let mut st = mgr.state.lock().unwrap();
            if let Some(t) = st.tournaments.get_mut(&old_tid) {
                t.state = TournamentState::Finished;
                t.created_ms = i as u64;
            }
        }
        let _ = mgr.create_tournament("Alice", "room-1", &json!({"name": "Trigger prune"}));
        let finished_count =
            mgr.state.lock().unwrap().tournaments.values().filter(|t| t.state == TournamentState::Finished).count();
        assert!(finished_count <= MAX_FINISHED_TOURNAMENTS);
    }
}
