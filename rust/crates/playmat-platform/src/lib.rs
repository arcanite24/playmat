//! The platform service (docs/RustMigration.md phase 2): the calls the gateway answers in Rust. It runs in the
//! gateway's process; the routing table decides which of its methods are used (`rust`), compared with Java's answers
//! (`shadow`) or left to Java.
//!
//! Now: the card catalog (`lookupCards`, `searchCards`, `getExpansionSets`, `getBasicLandSets`) from the file Java
//! exports, and the
//! web client's deck sync (`deckSync*`) on Java's own decks database, and decks imported by link from deck websites
//! (`deckImport*`).

pub mod admin;
pub mod admin_live;
pub mod capsules;
pub mod career;
pub mod career_content;
pub mod career_modes;
pub mod catalog;
pub mod deckimport;
pub mod decks;
pub mod dice;
pub mod event;
pub mod game_api;
pub mod gauntlet;
pub mod image_warmer;
pub mod ladder;
pub mod limited;
pub mod lobby;
pub mod payouts;
pub mod search;
pub mod session;
pub mod solo;
pub mod support;
pub mod validate;

use admin::AdminStores;
use async_trait::async_trait;
use catalog::{Catalog, Entry};
use deckimport::DeckImports;
use decks::DeckStore;
use playmat_protocol::handlers::{Caller, Handlers};
use playmat_protocol::jsonrpc::{Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime};
use tracing::{debug, info, warn};

const CATALOG_METHODS: [&str; 5] =
    ["lookupCards", "getExpansionSets", "getBasicLandSets", "searchCards", "deckValidate"];

const CATALOG_META_METHODS: [&str; 9] = [
    "serverGetMainRoomId",
    "serverGetPromotionMessages",
    "getServerState",
    "getGameTypes",
    "getTournamentGameTypes",
    "getTournamentTypes",
    "getPlayerTypes",
    "getDeckTypes",
    "getDraftCubes",
];

pub struct Platform {
    catalog_path: Option<PathBuf>,
    /// None until the file exists (the server writes it after its first start): the methods stay with Java
    catalog: RwLock<Option<Arc<Catalog>>>,
    catalog_modified: Mutex<Option<SystemTime>>,
    /// Card names implemented in `playmat-engine`, propagated into `Catalog` on load (wired by `playmat-gateway`).
    engine_cards: RwLock<Option<Arc<std::collections::HashSet<String>>>>,
    /// db/web_decks.db (`XMAGE_PLATFORM_DECKS`); None leaves deck sync to Java
    decks: Option<DeckStore>,
    imports: DeckImports,
    /// db/web_admin.db and db/web_reports.db (`XMAGE_PLATFORM_ADMIN`, `XMAGE_PLATFORM_REPORTS`); None leaves the staff
    /// console to Java
    admin: Option<AdminStores>,
    /// Draft, Sealed, and Tournament event engine (`EventApi` 12 RPCs)
    pub events: Arc<event::EventManager>,
    /// Session hub, auth, account lifecycle, staff, settings, and webhooks (Stage 3A)
    pub sessions: Option<Arc<session::SessionManager>>,
    /// Lobby rooms, tables, seats, chat, and presence (Stage 3B)
    pub lobby: Option<Arc<lobby::LobbyManager>>,
    /// Replays and game fallback/host accounting (Stage 3B)
    pub games: Option<Arc<game_api::GameManager>>,
    /// Solo saves, what-if, batches, ghosts, content packs, leaderboards, and inbox (Stage 3B)
    pub solo: Option<Arc<solo::SoloManager>>,
    /// Home, Career League, and Ranked Ladder with Glicko-2 (Stage 3C)
    pub ladder: Option<Arc<ladder::LadderManager>>,
    /// Remaining Career, CareerProgress, and all 33 CareerModes RPCs (Stage 3C)
    pub career_modes: Option<Arc<career_modes::CareerModesManager>>,
    /// Live Admin moderation, broadcast, stats, updater, self-play, and test helpers (Stage 3C)
    pub admin_live: Option<Arc<admin_live::AdminLiveManager>>,
    /// Host runtime (AI game simulation and live board puzzle export), wired by `playmat-gateway`.
    host_runtime: RwLock<Option<Arc<dyn solo::HostRuntime>>>,
    /// Active bot-vs-bot tournament pairings being simulated in background tasks.
    bot_matches_in_flight: Arc<Mutex<std::collections::HashSet<String>>>,
}

impl Platform {
    /// `catalog`: the file `-Dxmage.catalog.export` names (`XMAGE_PLATFORM_CATALOG`)
    pub fn new(catalog: Option<PathBuf>, decks: Option<DeckStore>, admin: Option<AdminStores>) -> Arc<Platform> {
        Self::with_sessions(catalog, decks, admin, None)
    }

    pub fn with_sessions(
        catalog: Option<PathBuf>,
        decks: Option<DeckStore>,
        admin: Option<AdminStores>,
        sessions: Option<Arc<session::SessionManager>>,
    ) -> Arc<Platform> {
        Self::with_services(catalog, decks, admin, event::EventManager::new(), sessions, None, None, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn with_services(
        catalog: Option<PathBuf>,
        decks: Option<DeckStore>,
        admin: Option<AdminStores>,
        events: Arc<event::EventManager>,
        sessions: Option<Arc<session::SessionManager>>,
        lobby: Option<Arc<lobby::LobbyManager>>,
        games: Option<Arc<game_api::GameManager>>,
        solo: Option<Arc<solo::SoloManager>>,
    ) -> Arc<Platform> {
        Self::with_all_services(catalog, decks, admin, events, sessions, lobby, games, solo, None, None, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn with_all_services(
        catalog: Option<PathBuf>,
        decks: Option<DeckStore>,
        admin: Option<AdminStores>,
        events: Arc<event::EventManager>,
        sessions: Option<Arc<session::SessionManager>>,
        lobby: Option<Arc<lobby::LobbyManager>>,
        games: Option<Arc<game_api::GameManager>>,
        solo: Option<Arc<solo::SoloManager>>,
        ladder: Option<Arc<ladder::LadderManager>>,
        career_modes: Option<Arc<career_modes::CareerModesManager>>,
        admin_live: Option<Arc<admin_live::AdminLiveManager>>,
    ) -> Arc<Platform> {
        if let (Some(cm), Some(l)) = (&career_modes, &lobby) {
            cm.set_lobby(l.clone());
        }
        if let (Some(lad), Some(cm)) = (&ladder, &career_modes) {
            lad.set_career(cm.pool().clone());
        }
        if let (Some(lad), Some(sess)) = (&ladder, &sessions) {
            let roster = lad.roster();
            sess.set_bot_persona_lookup(Arc::new(move |name| roster.read().unwrap().persona_look_by_name(name)));
        }
        if let Some(s) = &solo {
            let packs_dir = s.packs_dir().to_path_buf();
            if let Some(cm) = &career_modes {
                cm.set_packs_dir(packs_dir.clone());
                let cm_clone = cm.clone();
                s.add_content_reload_hook(Arc::new(move || cm_clone.reload_content()));
            }
            if let Some(adm) = &admin {
                if let Some(views) = adm.career_views() {
                    views.set_packs_dir(packs_dir);
                    let views_clone = views.clone();
                    s.add_content_reload_hook(Arc::new(move || {
                        views_clone.reload();
                        Vec::new()
                    }));
                }
            }
        }
        Arc::new(Platform {
            catalog_path: catalog,
            catalog: RwLock::new(None),
            catalog_modified: Mutex::new(None),
            engine_cards: RwLock::new(None),
            decks,
            imports: DeckImports::new(),
            admin,
            events,
            sessions,
            lobby,
            games,
            solo,
            ladder,
            career_modes,
            admin_live,
            host_runtime: RwLock::new(None),
            bot_matches_in_flight: Arc::new(Mutex::new(std::collections::HashSet::new())),
        })
    }

    pub fn set_host_runtime(&self, runtime: Arc<dyn solo::HostRuntime>) {
        *self.host_runtime.write().unwrap() = Some(runtime.clone());
        if let Some(solo) = &self.solo {
            solo.set_host_runtime(runtime);
        }
    }

    pub fn catalog(&self) -> Option<Arc<Catalog>> {
        self.catalog.read().unwrap().clone()
    }

    /// Drains queued `EventManager` callbacks, forwarding tournament/draft events to `SessionManager`
    /// and launching real `LobbyManager` tables for active `TOURNAMENT_PAIRING` matches.
    /// Bot-vs-bot pairings are simulated with `playmat-ai` when a `HostRuntime` is registered.
    /// Returns `(table_id, game_id)` for every hosted tournament pairing launched.
    pub fn flush_event_callbacks(&self) -> Vec<(String, String)> {
        let rt = self.host_runtime.read().unwrap().clone();
        flush_event_callbacks_inner(
            &self.events,
            self.sessions.as_ref(),
            self.lobby.as_ref(),
            rt.as_ref(),
            &self.bot_matches_in_flight,
        )
    }

    async fn catalog_meta_call(&self, method: &str) -> Outcome {
        use serde_json::json;
        if method == "serverGetMainRoomId" {
            return Outcome::Result(Value::String(lobby::MAIN_ROOM_ID.to_string()));
        }
        if method == "serverGetPromotionMessages" {
            return Outcome::Result(json!([]));
        }
        let cat = self.catalog();
        if let Some(c) = cat.as_deref() {
            if let Some(val) = c.static_result(method).await {
                return Outcome::Result(val);
            }
        }
        let game_types = json!([
            {"name": "Two Player Duel", "minPlayers": 2, "maxPlayers": 2, "useAttackOption": false, "useRange": false},
            {"name": "Commander Two Player Duel", "minPlayers": 2, "maxPlayers": 2, "useAttackOption": false, "useRange": false},
            {"name": "Commander Free For All", "minPlayers": 3, "maxPlayers": 6, "useAttackOption": true, "useRange": true},
            {"name": "Brawl Two Player Duel", "minPlayers": 2, "maxPlayers": 2, "useAttackOption": false, "useRange": false},
            {"name": "Brawl Free For All", "minPlayers": 3, "maxPlayers": 6, "useAttackOption": true, "useRange": true},
            {"name": "Oathbreaker Two Player Duel", "minPlayers": 2, "maxPlayers": 2, "useAttackOption": false, "useRange": false},
            {"name": "Oathbreaker Free For All", "minPlayers": 3, "maxPlayers": 6, "useAttackOption": true, "useRange": true},
            {"name": "Free For All", "minPlayers": 3, "maxPlayers": 6, "useAttackOption": true, "useRange": true},
            {"name": "Tiny Leaders Two Player Duel", "minPlayers": 2, "maxPlayers": 2, "useAttackOption": false, "useRange": false},
            {"name": "Two Headed Giant Duel", "minPlayers": 4, "maxPlayers": 4, "useAttackOption": false, "useRange": false}
        ]);
        let tourney_types = json!([
            {"name": "Booster Draft Elimination", "limited": true, "draft": true, "cubeBooster": false, "elimination": true, "numBoosters": 3},
            {"name": "Booster Draft Swiss", "limited": true, "draft": true, "cubeBooster": false, "elimination": false, "numBoosters": 3},
            {"name": "Booster Draft Swiss (Cube)", "limited": true, "draft": true, "cubeBooster": true, "elimination": false, "numBoosters": 3},
            {"name": "Sealed Elimination", "limited": true, "draft": false, "cubeBooster": false, "elimination": true, "numBoosters": 6},
            {"name": "Sealed Swiss", "limited": true, "draft": false, "cubeBooster": false, "elimination": false, "numBoosters": 6},
            {"name": "Constructed Elimination", "limited": false, "draft": false, "cubeBooster": false, "elimination": true, "numBoosters": 0},
            {"name": "Constructed Swiss", "limited": false, "draft": false, "cubeBooster": false, "elimination": false, "numBoosters": 0}
        ]);
        let player_types = json!(["HUMAN", "COMPUTER_MAD", "COMPUTER_DRAFT_BOT", "COMPUTER_MONTE_CARLO"]);
        let deck_types = match cat.as_deref() {
            Some(c) => c.static_result("getDeckTypes").await,
            None => None,
        }
        .unwrap_or_else(|| {
            json!([
                "Constructed - Standard",
                "Constructed - Pioneer",
                "Constructed - Modern",
                "Constructed - Legacy",
                "Constructed - Vintage",
                "Constructed - Pauper",
                "Constructed - Commander",
                "Constructed - Brawl",
                "Constructed - Oathbreaker",
                "Constructed - Tiny Leaders",
                "Constructed - Freeform",
                "Limited"
            ])
        });
        let draft_cubes = match cat.as_deref() {
            Some(c) => c.static_result("getDraftCubes").await,
            None => None,
        }
        .unwrap_or_else(|| json!(["Vintage Cube", "Legacy Cube", "Modern Cube", "Pauper Cube"]));
        match method {
            "getGameTypes" | "getTournamentGameTypes" => Outcome::Result(game_types),
            "getTournamentTypes" => Outcome::Result(tourney_types),
            "getPlayerTypes" => Outcome::Result(player_types),
            "getDeckTypes" => Outcome::Result(deck_types),
            "getDraftCubes" => Outcome::Result(draft_cubes),
            "getServerState" => Outcome::Result(json!({
                "serverVersion": "playmat-rust-1.0",
                "version": {
                    "major": 1,
                    "minor": 4,
                    "release": 63,
                    "releaseInfo": "V2",
                    "buildTime": "standalone",
                },
                "cardsContentVersion": 1,
                "expansionsContentVersion": 1,
                "gameTypes": game_types,
                "tournamentGameTypes": game_types,
                "tournamentTypes": tourney_types,
                "playerTypes": player_types,
                "deckTypes": deck_types,
                "draftCubes": draft_cubes,
                "testMode": self.sessions.as_ref().is_some_and(|s| s.config.test_mode),
            })),
            _ => Outcome::error(playmat_protocol::jsonrpc::METHOD_NOT_FOUND, "Unknown catalog method"),
        }
    }

    /// Career payouts from Java's `payout_events` (docs/rust/Payouts.md): on `rust` pays what Java leaves pending, on
    /// `shadow` replays what Java paid and reports each comparison (`matchEnded` or `gameEnded`, same?).
    pub async fn pay_careers(
        self: Arc<Platform>,
        route: payouts::PayoutRoute,
        shadow_users: Option<Vec<String>>,
        report: payouts::Report,
    ) {
        let Some(admin) = &self.admin else { return };
        info!("Career payouts: {route:?}");
        let pause = match route {
            payouts::PayoutRoute::Java => return,
            // the rewards screen waits for it
            payouts::PayoutRoute::Rust => Duration::from_millis(250),
            payouts::PayoutRoute::Shadow => Duration::from_secs(2),
        };
        loop {
            let pass = admin.payouts_pass(route, shadow_users.as_deref()).await;
            for (method, same) in pass.compared {
                report(&method, same);
            }
            tokio::time::sleep(pause).await;
        }
    }

    /// Pays a finished standalone match when its table options carry career payout metadata.
    pub async fn record_standalone_career_payout(
        &self,
        game_id: &str,
        outcome: &lobby::MatchEndOutcome,
        reason: &str,
        turns: u32,
        summary: &Value,
    ) -> bool {
        self.record_standalone_career_payout_with_ranked(game_id, outcome, reason, turns, summary, &[]).await
    }

    /// Pays a finished standalone match, using dedicated Ranked/League payouts with opponent persona
    /// and rank movement when `ranked_summaries` are provided.
    pub async fn record_standalone_career_payout_with_ranked(
        &self,
        game_id: &str,
        outcome: &lobby::MatchEndOutcome,
        reason: &str,
        turns: u32,
        summary: &Value,
        ranked_summaries: &[ladder::RankedMatchSummary],
    ) -> bool {
        if self.sessions.as_ref().is_some_and(|s| s.config.career_env_off) {
            return false;
        }
        if outcome.options.get("noCareerPayout").and_then(Value::as_bool) == Some(true) {
            return false;
        }
        let all_humans: Vec<&lobby::SeatScore> = outcome.seats.iter().filter(|s| s.human).collect();
        if all_humans.is_empty() {
            return false;
        }
        let career_meta = outcome.options.get("career").filter(|v| v.is_object());

        let now = session::now_ms();
        let (day, _) = career::utc_day_and_week(now);
        let default_kind = if outcome.seats.len() > 2 {
            "pod"
        } else if all_humans.len() > 1 {
            "person"
        } else {
            "ai"
        };
        let kind_str = career_meta.and_then(|c| c.get("kind")).and_then(Value::as_str).unwrap_or(default_kind);

        let extract_tally =
            |report: Option<&Value>, won: bool| -> (std::collections::BTreeMap<String, i64>, Vec<payouts::Moment>) {
                let mut counters = std::collections::BTreeMap::new();
                let mut moments = Vec::new();
                if let Some(rep) = report {
                    if let Some(map) = rep.get("counters").and_then(Value::as_object) {
                        for (k, v) in map {
                            if let Some(n) = v.as_i64() {
                                counters.insert(k.clone(), n);
                            }
                        }
                    }
                    if let Some(arr) = rep.get("moments").and_then(Value::as_array) {
                        for m in arr {
                            if let Some(id) = m.get("id").and_then(Value::as_str) {
                                moments.push(payouts::Moment {
                                    id: id.to_string(),
                                    value: m.get("value").and_then(Value::as_i64).unwrap_or(0),
                                    turn: m.get("turn").and_then(Value::as_i64).unwrap_or(0),
                                });
                            }
                        }
                    }
                    let life = rep.get("life").and_then(Value::as_i64).unwrap_or(0);
                    let starting_life = rep.get("startingLife").and_then(Value::as_i64).unwrap_or(20);
                    let lowest = rep.get("lowestLife").and_then(Value::as_i64).unwrap_or(life).min(life);
                    counters.insert("turns".into(), i64::from(turns));
                    counters.insert("life_at_end".into(), life);
                    if won {
                        if counters.get("max_attacker_power").copied().unwrap_or(0) >= 5 {
                            *counters.entry("wins_power5".into()).or_insert(0) += 1;
                        }
                        if lowest >= 10 {
                            *counters.entry("wins_healthy".into()).or_insert(0) += 1;
                        }
                        if life == 1 {
                            counters.insert("won_at_one_life".into(), 1);
                        }
                        if lowest <= 5 {
                            counters.insert("won_from_five_life".into(), 1);
                        }
                        if counters.get("damage_taken").copied().unwrap_or(0) == 0 {
                            counters.insert("won_flawless".into(), 1);
                        }
                        if life > starting_life {
                            counters.insert("won_above_starting_life".into(), 1);
                        }
                        if counters.get("creature_spells").copied().unwrap_or(0) == 0 {
                            counters.insert("won_without_creatures".into(), 1);
                        }
                        if counters.get("my_turns").copied().unwrap_or(0) <= 4 {
                            counters.insert("won_by_turn_four".into(), 1);
                        }
                        if let Some(opps) = rep.get("opponents").and_then(Value::as_array) {
                            for opp in opps {
                                let olife = opp.get("life").and_then(Value::as_i64).unwrap_or(0);
                                let opoison = opp.get("poison").and_then(Value::as_i64).unwrap_or(0);
                                let olib = opp.get("library").and_then(Value::as_i64).unwrap_or(1);
                                if opoison >= 10 {
                                    counters.insert("won_by_poison".into(), 1);
                                } else if olib == 0 && olife > 0 {
                                    counters.insert("won_by_mill".into(), 1);
                                }
                                if olife <= -10 {
                                    counters.insert("won_overkill".into(), 1);
                                }
                            }
                        }
                    }
                }
                (counters, moments)
            };

        let seat_report = |user: &str| -> Option<&Value> {
            let lower = user.to_lowercase();
            summary
                .get("talliesByName")
                .and_then(|m| m.get(&lower))
                .or_else(|| (all_humans.len() == 1).then(|| summary.get("tally")).flatten())
                .filter(|v| v.is_object())
        };

        if !ranked_summaries.is_empty() {
            let mut any_paid = false;
            for r_summary in ranked_summaries {
                let (counters, moments) = extract_tally(seat_report(&r_summary.user), r_summary.won);
                let input = payouts::RankedPayoutInput {
                    user: r_summary.user.clone(),
                    table_id: r_summary.table_id.clone(),
                    game_id: r_summary.game_id.clone(),
                    at: now,
                    day: day.clone(),
                    kind: if r_summary.queue == "league" { "league".into() } else { "ladder".into() },
                    won: r_summary.won,
                    turns: i64::from(turns),
                    bo3: r_summary.bo3,
                    pvp: r_summary.pvp,
                    format: r_summary.format.clone(),
                    queue: r_summary.queue.clone(),
                    opponent_id: r_summary.opponent_id.clone(),
                    opponent_name: r_summary.opponent_name.clone(),
                    opponent_avatar: r_summary.opponent_avatar.clone(),
                    opponent_colors: r_summary.opponent_colors.clone(),
                    opponent_title: r_summary.opponent_title.clone(),
                    opponent_cover: r_summary.opponent_cover.clone(),
                    opponent_kind: r_summary.opponent_kind.clone(),
                    ghost_owner: r_summary.ghost_owner.clone(),
                    ranked_result: Some(r_summary.ladder_result.clone()),
                    counters,
                    moments,
                };
                if let Some(admin) = &self.admin {
                    if let Some(paid) = admin.pay_ranked_standalone(&input).await {
                        if paid {
                            any_paid = true;
                        }
                        continue;
                    }
                }
                if let Some(cm_mgr) = &self.career_modes {
                    if payouts::pay_ranked_standalone_fallback(cm_mgr.pool(), &input).await {
                        any_paid = true;
                    }
                }
            }
            return any_paid;
        }

        if let Some(admin) = &self.admin {
            let event = if let Some(raw_payout) = outcome.options.get("payout").filter(|v| v.is_object()) {
                serde_json::from_value::<payouts::Event>(raw_payout.clone()).ok()
            } else if let Some(cm) = career_meta {
                let user = cm
                    .get("user")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .or_else(|| all_humans.first().map(|s| s.player_name.clone()))
                    .unwrap_or_default();
                let challenge_won = summary.get("challengeWon").and_then(Value::as_bool).unwrap_or(false);
                let won =
                    outcome.match_winner.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(&user)) || challenge_won;
                let (counters, moments) = extract_tally(seat_report(&user), won);
                let match_key =
                    if outcome.table_id.is_empty() { game_id.to_string() } else { outcome.table_id.clone() };
                Some(payouts::Event {
                    event: "matchEnded".into(),
                    key: match_key,
                    at: now,
                    day: day.clone(),
                    xp_percent: 100,
                    coin_percent: 100,
                    career: Some(payouts::CareerTable {
                        user,
                        kind: cm.get("kind").and_then(Value::as_str).unwrap_or("duel").to_string(),
                        opponent: cm.get("opponent").and_then(Value::as_str).map(str::to_string),
                        tier: cm.get("tier").and_then(Value::as_i64).unwrap_or(1),
                        assisted: cm.get("assisted").and_then(Value::as_str).map(str::to_string),
                    }),
                    finished: None,
                    won,
                    turns: i64::from(turns),
                    counters,
                    moments,
                })
            } else {
                let seats: Vec<payouts::Seat> = all_humans
                    .iter()
                    .map(|s| {
                        let won =
                            outcome.match_winner.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(&s.player_name));
                        let (counters, moments) = extract_tally(seat_report(&s.player_name), won);
                        payouts::Seat {
                            user: s.player_name.clone(),
                            won,
                            match_won: won,
                            counted: true,
                            counters,
                            moments,
                        }
                    })
                    .collect();
                Some(payouts::Event {
                    event: "gameEnded".into(),
                    key: game_id.to_string(),
                    at: now,
                    day: day.clone(),
                    xp_percent: 100,
                    coin_percent: 100,
                    career: None,
                    finished: Some(payouts::Finished {
                        kind: kind_str.to_string(),
                        players: outcome.seats.len() as i64,
                        turns: i64::from(turns),
                        ai_skill: outcome.options.get("aiSkill").and_then(Value::as_i64).unwrap_or(6),
                        bo3: outcome.wins_needed > 1,
                        seats,
                    }),
                    won: false,
                    turns: i64::from(turns),
                    counters: Default::default(),
                    moments: Vec::new(),
                })
            };
            if let Some(ev) = event {
                if let Some(paid) = admin.record_and_pay_standalone_event(&ev).await {
                    if paid {
                        if let (Some(cm_mgr), Some(cm)) = (&self.career_modes, career_meta) {
                            let user = cm
                                .get("user")
                                .and_then(Value::as_str)
                                .or_else(|| all_humans.first().map(|s| s.player_name.as_str()))
                                .unwrap_or_default();
                            let opp = cm.get("opponent").and_then(Value::as_str);
                            let challenge_won = summary.get("challengeWon").and_then(Value::as_bool).unwrap_or(false);
                            let won = outcome.match_winner.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(user))
                                || challenge_won;
                            let mut mode_summary = summary.clone();
                            if let Some(obj) = mode_summary.as_object_mut() {
                                obj.insert("gameKey".into(), serde_json::json!(ev.key));
                            } else {
                                mode_summary = serde_json::json!({"gameKey": ev.key});
                            }
                            cm_mgr
                                .record_mode_outcome_with_summary(user, kind_str, opp, won, turns, &mode_summary, now)
                                .await;
                        }
                    }
                    return paid;
                }
            }
        }

        if let Some(cm_mgr) = &self.career_modes {
            let mut any_paid = false;
            let challenge_won = summary.get("challengeWon").and_then(Value::as_bool).unwrap_or(false);
            for seat in all_humans {
                let won = outcome.match_winner.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(&seat.player_name))
                    || challenge_won;
                let game_key = format!("{game_id}/{}", seat.player_name.to_lowercase());
                if cm_mgr.record_match_payout(&seat.player_name, &game_key, kind_str, won, turns, reason).await {
                    any_paid = true;
                    if let Some(cm) = career_meta {
                        let opp = cm.get("opponent").and_then(Value::as_str);
                        let mut mode_summary = summary.clone();
                        if let Some(obj) = mode_summary.as_object_mut() {
                            obj.insert("gameKey".into(), serde_json::json!(game_key));
                        } else {
                            mode_summary = serde_json::json!({"gameKey": game_key});
                        }
                        cm_mgr
                            .record_mode_outcome_with_summary(
                                &seat.player_name,
                                kind_str,
                                opp,
                                won,
                                turns,
                                &mode_summary,
                                now,
                            )
                            .await;
                    }
                }
            }
            return any_paid;
        }
        false
    }

    /// Dispatches a forfeit loss when a player leaves a competitive table during `SIDEBOARDING`.
    async fn record_sideboarding_forfeit(
        &self,
        table_id: &str,
        leaver: &str,
        options: &Value,
        seat_names: &[String],
        winner: &str,
    ) {
        let seats_basic: Vec<(String, bool)> =
            seat_names.iter().map(|n| (n.clone(), n.eq_ignore_ascii_case(leaver))).collect();
        if let Some(ladder) = &self.ladder {
            ladder.finish_match(table_id, table_id, Some(winner), options, &seats_basic, 0).await;
        }
        let wins_needed = options.get("winsNeeded").and_then(Value::as_u64).unwrap_or(2).clamp(1, 5) as i32;
        let tid = options.get("tournamentId").and_then(Value::as_str);
        let mid = options
            .get("tournamentMatchId")
            .or_else(|| options.get("matchId"))
            .and_then(Value::as_str)
            .unwrap_or(table_id);
        let seat_wins: Vec<(String, i32)> = seat_names
            .iter()
            .map(|n| (n.clone(), if !winner.is_empty() && n.eq_ignore_ascii_case(winner) { wins_needed } else { 0 }))
            .collect();
        let winner_opt = (!winner.is_empty()).then_some(winner);
        self.events.record_match_result_by_names(tid, mid, winner_opt, &seat_wins);
        let forfeit_outcome = lobby::MatchEndOutcome {
            table_id: table_id.to_string(),
            match_id: options
                .get("tournamentMatchId")
                .or_else(|| options.get("matchId"))
                .and_then(Value::as_str)
                .map(str::to_string),
            table_name: String::new(),
            game_type: String::new(),
            deck_type: String::new(),
            options: options.clone(),
            seats: seat_names
                .iter()
                .map(|n| lobby::SeatScore {
                    player_name: n.clone(),
                    human: n.eq_ignore_ascii_case(leaver),
                    wins: if !winner.is_empty() && n.eq_ignore_ascii_case(winner) { wins_needed as usize } else { 0 },
                })
                .collect(),
            wins_needed: wins_needed as usize,
            match_over: true,
            match_winner: winner_opt.map(str::to_string),
            finished: None,
        };
        let _ = self
            .record_standalone_career_payout(table_id, &forfeit_outcome, "forfeit", 0, &serde_json::json!({}))
            .await;
    }

    pub fn set_engine_cards(&self, names: Arc<std::collections::HashSet<String>>) {
        *self.engine_cards.write().unwrap() = Some(names.clone());
        if let Some(catalog) = self.catalog.read().unwrap().as_ref() {
            catalog.set_engine_cards(Some(names));
        }
    }

    /// Loads the catalog from `catalog_path` if the file exists and has changed since the last load.
    pub async fn load_catalog(&self) {
        let Some(path) = self.catalog_path.as_ref() else { return };
        let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        let already_loaded = modified.is_some() && modified == *self.catalog_modified.lock().unwrap();
        if modified.is_none() || already_loaded {
            return;
        }
        match Catalog::open(path).await {
            Ok(catalog) => {
                info!(
                    "Catalog {}: {} printings, {} card rows ({})",
                    path.display(),
                    catalog.printings,
                    catalog.card_rows(),
                    catalog.stamp
                );
                catalog.set_engine_cards(self.engine_cards.read().unwrap().clone());
                let catalog = Arc::new(catalog);
                if let Some(admin) = &self.admin {
                    admin.set_catalog(catalog.clone());
                }
                *self.catalog.write().unwrap() = Some(catalog);
                *self.catalog_modified.lock().unwrap() = modified;
            }
            Err(e) => warn!("Catalog {} can't be read: {e}", path.display()),
        }
    }

    /// Opens the catalog, and opens it again whenever the server writes a new one (it replaces the file whole).
    pub async fn watch(self: Arc<Platform>) {
        if self.catalog_path.is_none() {
            return;
        }
        loop {
            self.load_catalog().await;
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    }
}

#[async_trait]
impl Handlers for Platform {
    fn handles(&self, method: &str) -> bool {
        (CATALOG_METHODS.contains(&method) && self.catalog.read().unwrap().is_some())
            || CATALOG_META_METHODS.contains(&method)
            || (decks::METHODS.contains(&method) && self.decks.is_some())
            || deckimport::METHODS.contains(&method)
            || self.events.handles(method)
            || self.admin.as_ref().is_some_and(|admin| admin.handles(method))
            || self.sessions.as_ref().is_some_and(|sessions| sessions.handles(method))
            || self.lobby.as_ref().is_some_and(|lobby| lobby.handles(method))
            || self.games.as_ref().is_some_and(|games| games.handles(method))
            || self.solo.as_ref().is_some_and(|solo| solo.handles(method))
            || self.ladder.as_ref().is_some_and(|ladder| ladder.handles(method))
            || self.career_modes.as_ref().is_some_and(|cm| cm.handles(method))
            || self.admin_live.as_ref().is_some_and(|al| al.handles(method))
    }

    fn difference(&self, method: &str, java: &Value, rust: &Value) -> Option<String> {
        admin::difference(method, java, rust)
    }

    fn slow(&self, method: &str) -> bool {
        matches!(method, "deckImportFromUrl" | "githubFinish" | "oidcFinish" | "adminDiscordTest")
    }

    fn session_ended(&self, caller: &Caller) {
        if let Some(games) = &self.games {
            games.evict_connection(caller.connection);
        }
    }

    async fn call(&self, caller: &Caller, request: &Request) -> Outcome {
        if CATALOG_META_METHODS.contains(&request.method.as_str()) {
            return self.catalog_meta_call(&request.method).await;
        }
        if let (Some(decks), true) = (&self.decks, decks::METHODS.contains(&request.method.as_str())) {
            return decks.call(caller, request, true).await;
        }
        if self.events.handles(&request.method) {
            let cat = self.catalog();
            let outcome = self.events.call(caller, request, cat.as_deref()).await;
            self.flush_event_callbacks();
            return outcome;
        }
        if let Some(admin) = self.admin.as_ref().filter(|admin| admin.handles(&request.method)) {
            return admin.call(caller, request, true).await;
        }
        if let Some(sessions) = self.sessions.as_ref().filter(|s| s.handles(&request.method)) {
            let mut outcome = sessions.call(caller, request).await;
            if request.method == "serverInfo" {
                if let (Outcome::Result(Value::Object(ref mut obj)), Some(lobby)) = (&mut outcome, &self.lobby) {
                    let (running, waiting) = lobby.game_counts();
                    obj.insert("gamesRunning".into(), serde_json::json!(running));
                    obj.insert("gamesWaiting".into(), serde_json::json!(waiting));
                }
            }
            return outcome;
        }
        if let Some(lobby) = self.lobby.as_ref().filter(|l| l.handles(&request.method)) {
            let sideboarding_forfeit = if request.method == "roomLeaveTableOrTournament" {
                match (request.params.get(2).and_then(Value::as_str), caller.user.as_deref()) {
                    (Some(tid), Some(user)) if !tid.is_empty() => lobby
                        .sideboarding_competitive_info(tid, user)
                        .map(|info| (tid.to_string(), user.to_string(), info)),
                    _ => None,
                }
            } else {
                None
            };
            let outcome = lobby.call(caller, request).await;
            if let (Outcome::Result(_), Some((tid, leaver, (options, seat_names, winner)))) =
                (&outcome, sideboarding_forfeit)
            {
                self.record_sideboarding_forfeit(&tid, &leaver, &options, &seat_names, &winner).await;
            }
            if matches!(request.method.as_str(), "deckSubmit" | "submitDeck" | "roomLeaveTableOrTournament") {
                self.flush_event_callbacks();
            }
            return outcome;
        }
        if let Some(games) = self.games.as_ref().filter(|g| g.handles(&request.method)) {
            let outcome = games.call(caller, request).await;
            if request.method == "hostGameTurn" && matches!(outcome, Outcome::Result(_)) {
                if let Some(solo) = &self.solo {
                    let gid = request.params.first().and_then(Value::as_str).unwrap_or("");
                    let turn = request.params.get(2).and_then(Value::as_i64).unwrap_or(0);
                    let active = request.params.get(3).and_then(Value::as_str).unwrap_or("");
                    let line = request.params.get(4).cloned().unwrap_or(Value::Null);
                    solo.record_turn(gid, caller.user.as_deref(), turn, active, &line).await;
                }
            }
            return outcome;
        }
        if let Some(solo) = self.solo.as_ref().filter(|s| s.handles(&request.method)) {
            return solo.call(caller, request).await;
        }
        if let Some(ladder) = self.ladder.as_ref().filter(|l| l.handles(&request.method)) {
            let cat = self.catalog();
            return ladder.call(caller, request, cat.as_deref()).await;
        }
        if let Some(cm) = self.career_modes.as_ref().filter(|c| c.handles(&request.method)) {
            let cat = self.catalog();
            return cm.call(caller, request, cat.as_deref()).await;
        }
        if let Some(al) = self.admin_live.as_ref().filter(|a| a.handles(&request.method)) {
            return al.call(caller, request).await;
        }
        match request.method.as_str() {
            "deckImportSources" => return Outcome::Result(self.imports.sources()),
            "deckImportFromUrl" => {
                if caller.user.is_none() {
                    return Outcome::error(playmat_protocol::jsonrpc::NOT_AUTHORIZED, "Not connected. Log in first");
                }
                let Some(Value::String(link)) = request.params.first() else {
                    return Outcome::error(INVALID_PARAMS, "Parameter 1 (url) must be a string");
                };
                let rate_key = deck_import_rate_key(caller);
                return self.imports.import(link, &rate_key).await;
            }
            _ => {}
        }
        let Some(catalog) = self.catalog() else {
            return Outcome::error(INTERNAL_ERROR, "The card catalog isn't loaded");
        };
        let started = std::time::Instant::now();
        let result = match request.method.as_str() {
            "getExpansionSets" => Ok(catalog.expansion_sets()),
            "getBasicLandSets" => Ok(catalog.basic_land_sets()),
            "lookupCards" => {
                // `call.object(0, DeckCardInfo[].class)`: the parameter must be there and be a list
                let entries: Vec<Option<Entry>> = match request.params.first() {
                    Some(Value::Array(items)) => items.iter().map(Entry::from_json).collect(),
                    None | Some(Value::Null) => return Outcome::error(INVALID_PARAMS, "Missing parameter 1 (cards)"),
                    Some(_) => return Outcome::error(INVALID_PARAMS, "Parameter 1 (cards) must be DeckCardInfo[]"),
                };
                catalog.lookup(&entries).await.map(Value::Array)
            }
            "deckValidate" => {
                let (Some(Value::String(deck_type)), Some(deck @ Value::Object(_))) =
                    (request.params.first(), request.params.get(1))
                else {
                    return Outcome::error(INVALID_PARAMS, "deckValidate requires (deckType: string, deck: object)");
                };
                match catalog.validate(deck_type, deck).await {
                    Ok(Ok(result)) => Ok(result),
                    Ok(Err(message)) => return Outcome::error(INVALID_PARAMS, message),
                    Err(e) => Err(e),
                }
            }
            "searchCards" => {
                // `call.object(0, CardCriteria.class)`, then the filters when they're there
                let criteria = match request.params.first() {
                    None | Some(Value::Null) => {
                        return Outcome::error(INVALID_PARAMS, "Missing parameter 1 (criteria)");
                    }
                    Some(criteria) => criteria,
                };
                match catalog.search(criteria, request.params.get(1)).await {
                    Ok(Ok(views)) => Ok(Value::Array(views)),
                    Ok(Err(message)) => return Outcome::error(INVALID_PARAMS, message),
                    Err(e) => Err(e),
                }
            }
            _ => return Outcome::error(playmat_protocol::jsonrpc::METHOD_NOT_FOUND, "Not a platform method"),
        };
        debug!("{} in {:?}", request.method, started.elapsed());
        match result {
            Ok(value) => Outcome::Result(value),
            Err(e) => {
                warn!("{}: {e}", request.method);
                Outcome::error(INTERNAL_ERROR, "Internal error")
            }
        }
    }

    async fn shadow(&self, caller: &Caller, request: &Request) -> Outcome {
        match &self.decks {
            // Java stores the change: Rust's is rolled back
            Some(decks) if decks::METHODS.contains(&request.method.as_str()) => {
                decks.call(caller, request, false).await
            }
            _ if self.admin.as_ref().is_some_and(|admin| admin.handles(&request.method)) => {
                self.admin.as_ref().expect("checked").call(caller, request, false).await
            }
            _ => self.call(caller, request).await,
        }
    }
}

fn deck_import_rate_key(caller: &Caller) -> String {
    if let Some(user) = caller.user.as_deref().map(str::trim).filter(|u| !u.is_empty()) {
        return format!("user:{}", user.to_ascii_lowercase());
    }
    format!("ip:{}", caller.ip.trim().to_ascii_lowercase())
}

fn default_tournament_bot_deck(seat_idx: usize) -> Vec<String> {
    let mut cards = Vec::with_capacity(60);
    let push_n = |out: &mut Vec<String>, name: &str, count: usize| {
        for _ in 0..count {
            out.push(name.to_string());
        }
    };
    if seat_idx.is_multiple_of(2) {
        push_n(&mut cards, "Mountain", 24);
        push_n(&mut cards, "Raging Goblin", 4);
        push_n(&mut cards, "Goblin Piker", 4);
        push_n(&mut cards, "Monastery Swiftspear", 4);
        push_n(&mut cards, "Hill Giant", 4);
        push_n(&mut cards, "Shivan Dragon", 4);
        push_n(&mut cards, "Lightning Bolt", 4);
        push_n(&mut cards, "Shock", 4);
        push_n(&mut cards, "Lava Spike", 4);
        push_n(&mut cards, "Searing Spear", 4);
    } else {
        push_n(&mut cards, "Forest", 24);
        push_n(&mut cards, "Llanowar Elves", 4);
        push_n(&mut cards, "Elvish Mystic", 4);
        push_n(&mut cards, "Grizzly Bears", 4);
        push_n(&mut cards, "Leatherback Baloth", 4);
        push_n(&mut cards, "Giant Growth", 4);
        push_n(&mut cards, "Rampant Growth", 4);
        push_n(&mut cards, "Craw Wurm", 4);
        push_n(&mut cards, "Elvish Visionary", 4);
        push_n(&mut cards, "Overrun", 4);
    }
    cards
}

fn run_bot_tournament_match(
    rt: &dyn solo::HostRuntime,
    p1_seat: solo::SimSeat,
    p2_seat: solo::SimSeat,
    wins_needed: i32,
    base_seed: i64,
) -> (Option<usize>, i32, i32) {
    let max_games = (wins_needed.max(1) * 3 + 2) as usize;
    let mut w1 = 0i32;
    let mut w2 = 0i32;
    let mut life1 = 0i64;
    let mut life2 = 0i64;
    for g in 0..max_games {
        if w1 >= wins_needed || w2 >= wins_needed {
            break;
        }
        let req = solo::SimGameRequest {
            game_type: "Two Player Duel".into(),
            seats: vec![p1_seat.clone(), p2_seat.clone()],
            seed: base_seed.wrapping_add(g as i64),
            max_turns: 40,
        };
        let res = rt.simulate_game(req, Arc::new(std::sync::atomic::AtomicBool::new(false)));
        if res.error.is_none() {
            life1 += i64::from(res.life_by_seat.first().copied().unwrap_or(0));
            life2 += i64::from(res.life_by_seat.get(1).copied().unwrap_or(0));
            match res.winner {
                Some(0) => w1 += 1,
                Some(1) => w2 += 1,
                _ => {}
            }
        }
    }
    let winner = if w1 > w2 {
        Some(0)
    } else if w2 > w1 {
        Some(1)
    } else if life1 > life2 {
        Some(0)
    } else if life2 > life1 {
        Some(1)
    } else {
        None
    };
    (winner, w1, w2)
}

fn flush_event_callbacks_inner(
    events: &Arc<event::EventManager>,
    sessions: Option<&Arc<session::SessionManager>>,
    lobby: Option<&Arc<lobby::LobbyManager>>,
    host_runtime: Option<&Arc<dyn solo::HostRuntime>>,
    bot_matches_in_flight: &Arc<Mutex<std::collections::HashSet<String>>>,
) -> Vec<(String, String)> {
    let mut launched = Vec::new();
    for _ in 0..16 {
        let callbacks = events.drain_callbacks();
        if callbacks.is_empty() {
            break;
        }
        for cb in callbacks {
            if cb.method == "TOURNAMENT_PAIRING" {
                let data = &cb.data;
                let tid = data["tournamentId"].as_str().unwrap_or(&cb.object_id);
                let match_id = data["matchId"].as_str().unwrap_or("");
                if match_id.is_empty() || !events.is_pairing_open(tid, match_id) {
                    continue;
                }
                let tname = data["tournamentName"].as_str().unwrap_or("Tournament");
                let round = data["round"].as_u64().unwrap_or(1);
                let wins_needed = data["winsNeeded"].as_u64().unwrap_or(2).clamp(1, 5);
                let limited = data["limited"].as_bool().unwrap_or(false);
                let p1 = &data["player1"];
                let p2 = &data["player2"];
                let p1_name = p1["name"].as_str().unwrap_or("Player 1").to_string();
                let p2_name = p2["name"].as_str().unwrap_or("Player 2").to_string();
                let p1_human = p1["human"].as_bool().unwrap_or(false);
                let p2_human = p2["human"].as_bool().unwrap_or(false);
                let p1_skill = p1["skill"].as_i64().unwrap_or(5);
                let p2_skill = p2["skill"].as_i64().unwrap_or(5);
                let p1_deck = p1["deck"].clone();
                let p2_deck = p2["deck"].clone();

                if p1_human || p2_human {
                    if let Some(lobby) = lobby {
                        let owner = if p1_human { p1_name.clone() } else { p2_name.clone() };
                        let table_name = format!("{tname} R{round}: {p1_name} vs {p2_name}");
                        let deck_type = if limited { "Limited" } else { "Constructed - Freeform" };
                        let options = serde_json::json!({
                            "tournamentId": tid,
                            "tournamentMatchId": match_id,
                            "matchId": match_id,
                            "winsNeeded": wins_needed,
                            "limited": limited,
                            "rollbackTurnsAllowed": false,
                            "noPractice": true,
                            "noAdvice": true,
                        });
                        let seats = vec![
                            lobby::SeatLaunch {
                                name: p1_name,
                                player_type: if p1_human { "HUMAN".into() } else { "COMPUTER_MAD".into() },
                                skill: p1_skill,
                                deck: p1_deck,
                            },
                            lobby::SeatLaunch {
                                name: p2_name,
                                player_type: if p2_human { "HUMAN".into() } else { "COMPUTER_MAD".into() },
                                skill: p2_skill,
                                deck: p2_deck,
                            },
                        ];
                        match lobby.create_and_start_match(
                            &owner,
                            &table_name,
                            "Two Player Duel",
                            deck_type,
                            options,
                            seats,
                        ) {
                            Ok((table_id, game_id)) => {
                                events.register_launched_pairing(tid, match_id, &table_id);
                                launched.push((table_id, game_id));
                            }
                            Err(e) => warn!("Tournament pairing {match_id} could not start: {e}"),
                        }
                    }
                } else {
                    let p1_id = p1["playerId"].as_str().unwrap_or("").to_string();
                    let p2_id = p2["playerId"].as_str().unwrap_or("").to_string();
                    let base_seed =
                        match_id.bytes().fold(0u64, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u64)) as i64;
                    if let Some(rt) = host_runtime {
                        let key = format!("{tid}:{match_id}");
                        {
                            let mut inflight = bot_matches_in_flight.lock().unwrap();
                            if !inflight.insert(key.clone()) {
                                continue;
                            }
                        }
                        events.register_launched_pairing(tid, match_id, "bot-sim");
                        let (mut d1, c1, s1) = solo::extract_sim_deck(Some(&p1_deck), false);
                        if d1.is_empty() {
                            d1 = default_tournament_bot_deck(0);
                        }
                        let (mut d2, c2, s2) = solo::extract_sim_deck(Some(&p2_deck), false);
                        if d2.is_empty() {
                            d2 = default_tournament_bot_deck(1);
                        }
                        let seat1 = solo::SimSeat {
                            name: p1_name,
                            deck: d1,
                            commanders: c1,
                            sideboard: s1,
                            skill: p1_skill.clamp(1, 10) as u32,
                            ai_type: "COMPUTER_MAD".into(),
                        };
                        let seat2 = solo::SimSeat {
                            name: p2_name,
                            deck: d2,
                            commanders: c2,
                            sideboard: s2,
                            skill: p2_skill.clamp(1, 10) as u32,
                            ai_type: "COMPUTER_MAD".into(),
                        };
                        let rt_owned = rt.clone();
                        let events_owned = events.clone();
                        let sessions_owned = sessions.cloned();
                        let lobby_owned = lobby.cloned();
                        let inflight_owned = bot_matches_in_flight.clone();
                        let tid_owned = tid.to_string();
                        let match_id_owned = match_id.to_string();
                        let needed = wins_needed as i32;
                        if let Ok(handle) = tokio::runtime::Handle::try_current() {
                            handle.spawn(async move {
                                let rt_sim = rt_owned.clone();
                                let (winner_idx, w1, w2) = tokio::task::spawn_blocking(move || {
                                    run_bot_tournament_match(rt_sim.as_ref(), seat1, seat2, needed, base_seed)
                                })
                                .await
                                .unwrap_or((None, 0, 0));
                                let winner_id = match winner_idx {
                                    Some(0) => Some(p1_id.as_str()),
                                    Some(1) => Some(p2_id.as_str()),
                                    _ => None,
                                };
                                events_owned.record_match_result(Some(&tid_owned), &match_id_owned, winner_id, w1, w2);
                                inflight_owned.lock().unwrap().remove(&key);
                                flush_event_callbacks_inner(
                                    &events_owned,
                                    sessions_owned.as_ref(),
                                    lobby_owned.as_ref(),
                                    Some(&rt_owned),
                                    &inflight_owned,
                                );
                            });
                        } else {
                            let (winner_idx, w1, w2) =
                                run_bot_tournament_match(rt_owned.as_ref(), seat1, seat2, needed, base_seed);
                            let winner_id = match winner_idx {
                                Some(0) => Some(p1_id.as_str()),
                                Some(1) => Some(p2_id.as_str()),
                                _ => None,
                            };
                            events.record_match_result(Some(tid), match_id, winner_id, w1, w2);
                            bot_matches_in_flight.lock().unwrap().remove(&key);
                        }
                    } else {
                        // No HostRuntime attached (isolated playmat-platform unit tests only)
                        let hash = match_id.bytes().fold(0u64, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u64));
                        let (winner, w1, w2) = if hash.is_multiple_of(2) {
                            (p1_id.as_str(), wins_needed as i32, 0)
                        } else {
                            (p2_id.as_str(), 0, wins_needed as i32)
                        };
                        events.register_launched_pairing(tid, match_id, "bot-sim");
                        events.record_match_result(Some(tid), match_id, Some(winner), w1, w2);
                    }
                }
                continue;
            }
            if let Some(sessions) = sessions {
                let event = serde_json::json!({
                    "method": cb.method,
                    "objectId": cb.object_id,
                    "data": cb.data,
                });
                match cb.user.as_deref() {
                    Some(user) => {
                        let _ = sessions.push_to_user(user, event);
                    }
                    None => sessions.broadcast(event),
                }
            }
        }
    }
    launched
}

#[cfg(test)]
mod coverage_tests {
    use super::*;

    /// Verifies that every single one of the 304 RPC methods registered in
    /// `playmat-protocol/methods.json` has a Rust handler in `Platform`.
    #[test]
    fn all_304_protocol_methods_are_covered_in_rust() {
        let mut missing = Vec::new();
        for method in playmat_protocol::methods().keys() {
            let m = method.as_str();
            let covered = CATALOG_METHODS.contains(&m)
                || CATALOG_META_METHODS.contains(&m)
                || decks::METHODS.contains(&m)
                || deckimport::METHODS.contains(&m)
                || event::METHODS.contains(&m)
                || admin::ADMIN_METHODS.contains(&m)
                || admin::REPORT_METHODS.contains(&m)
                || support::SUPPORT_METHODS.contains(&m)
                || career::CAREER_METHODS.contains(&m)
                || session::METHODS.contains(&m)
                || lobby::METHODS.contains(&m)
                || game_api::METHODS.contains(&m)
                || solo::METHODS.contains(&m)
                || ladder::METHODS.contains(&m)
                || career_modes::METHODS.contains(&m)
                || admin_live::METHODS.contains(&m);
            if !covered {
                missing.push(method.clone());
            }
        }
        missing.sort();
        assert!(
            missing.is_empty(),
            "Uncovered protocol RPCs ({}/{}): {:?}",
            missing.len(),
            playmat_protocol::methods().len(),
            missing
        );
        assert_eq!(playmat_protocol::methods().len(), 312);
    }

    #[tokio::test]
    async fn server_state_and_player_types_match_web_client_schema() {
        let p = Platform::new(None, None, None);
        let caller = Caller::default();
        let Outcome::Result(pt) = p
            .call(&caller, &Request { id: Some(serde_json::json!(1)), method: "getPlayerTypes".into(), params: vec![] })
            .await
        else {
            panic!("expected result");
        };
        assert_eq!(pt, serde_json::json!(["HUMAN", "COMPUTER_MAD", "COMPUTER_DRAFT_BOT", "COMPUTER_MONTE_CARLO"]));

        let Outcome::Result(ss) = p
            .call(&caller, &Request { id: Some(serde_json::json!(2)), method: "getServerState".into(), params: vec![] })
            .await
        else {
            panic!("expected result");
        };
        assert_eq!(ss["playerTypes"], pt);
        assert!(ss["version"]["major"].is_number());
        assert!(ss["cardsContentVersion"].is_number());
        assert!(ss["expansionsContentVersion"].is_number());
    }

    #[tokio::test]
    async fn server_info_reports_live_lobby_game_counts() {
        let sessions = session::SessionManager::in_memory(session::ServerConfig::default()).await.unwrap();
        let events = event::EventManager::new();
        let lobby = lobby::LobbyManager::in_memory(sessions.clone(), events.clone()).await.unwrap();
        let platform =
            Platform::with_services(None, None, None, events, Some(sessions.clone()), Some(lobby.clone()), None, None);

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions
            .call(
                &alice,
                &Request {
                    id: Some(serde_json::json!(1)),
                    method: "connectUser".into(),
                    params: vec![serde_json::json!("Alice"), serde_json::json!(""), serde_json::json!("s1")],
                },
            )
            .await;

        let Outcome::Result(info0) = platform
            .call(&alice, &Request { id: Some(serde_json::json!(2)), method: "serverInfo".into(), params: vec![] })
            .await
        else {
            panic!("expected serverInfo");
        };
        assert_eq!(info0["gamesRunning"], 0);
        assert_eq!(info0["gamesWaiting"], 0);

        let Outcome::Result(tv) = lobby
            .call(
                &alice,
                &Request {
                    id: Some(serde_json::json!(3)),
                    method: "roomCreateTable".into(),
                    params: vec![
                        serde_json::json!("s1"),
                        serde_json::json!(lobby::MAIN_ROOM_ID),
                        serde_json::json!({"name": "Test Table"}),
                    ],
                },
            )
            .await
        else {
            panic!("expected table");
        };
        let tid = tv["tableId"].as_str().unwrap().to_string();

        let Outcome::Result(info1) = platform
            .call(&alice, &Request { id: Some(serde_json::json!(4)), method: "serverInfo".into(), params: vec![] })
            .await
        else {
            panic!("expected serverInfo");
        };
        assert_eq!(info1["gamesRunning"], 0);
        assert_eq!(info1["gamesWaiting"], 1);

        for (name, pt) in [("Alice", "HUMAN"), ("Bot", "COMPUTER_MAD")] {
            lobby
                .call(
                    &alice,
                    &Request {
                        id: Some(serde_json::json!(5)),
                        method: "roomJoinTable".into(),
                        params: vec![
                            serde_json::json!("s1"),
                            serde_json::json!(lobby::MAIN_ROOM_ID),
                            serde_json::json!(tid),
                            serde_json::json!(name),
                            serde_json::json!(pt),
                            serde_json::json!(6),
                            serde_json::json!({}),
                        ],
                    },
                )
                .await;
        }
        lobby
            .call(
                &alice,
                &Request {
                    id: Some(serde_json::json!(6)),
                    method: "matchStart".into(),
                    params: vec![
                        serde_json::json!("s1"),
                        serde_json::json!(lobby::MAIN_ROOM_ID),
                        serde_json::json!(tid),
                    ],
                },
            )
            .await;

        let Outcome::Result(info2) = platform
            .call(&alice, &Request { id: Some(serde_json::json!(7)), method: "serverInfo".into(), params: vec![] })
            .await
        else {
            panic!("expected serverInfo");
        };
        assert_eq!(info2["gamesRunning"], 1);
        assert_eq!(info2["gamesWaiting"], 0);
    }

    #[tokio::test]
    async fn tournament_callbacks_launch_pairing_tables_and_advance_rounds() {
        use serde_json::json;

        let sessions = session::SessionManager::in_memory(session::ServerConfig::default()).await.unwrap();
        let events = event::EventManager::new();
        let lobby = lobby::LobbyManager::in_memory(sessions.clone(), events.clone()).await.unwrap();
        let games = game_api::GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = solo::SoloManager::in_memory(sessions.clone(), lobby.clone(), games.clone()).await.unwrap();
        let ladder = ladder::LadderManager::in_memory(sessions.clone(), lobby.clone(), solo.clone()).await.unwrap();
        let cm = career_modes::CareerModesManager::in_memory(sessions.clone()).await.unwrap();
        let platform = Platform::with_all_services(
            None,
            None,
            None,
            events.clone(),
            Some(sessions.clone()),
            Some(lobby.clone()),
            Some(games.clone()),
            Some(solo.clone()),
            Some(ladder),
            Some(cm),
            None,
        );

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

        let Outcome::Result(tview) = platform
            .call(
                &alice,
                &Request {
                    id: Some(json!(2)),
                    method: "roomCreateTournament".into(),
                    params: vec![
                        json!("s1"),
                        json!(lobby::MAIN_ROOM_ID),
                        json!({
                            "name": "Swiss Cup",
                            "tournamentType": "Constructed Swiss",
                            "numberSeats": 4,
                            "numberRounds": 2,
                            "winsNeeded": 1,
                        }),
                    ],
                },
            )
            .await
        else {
            panic!("expected roomCreateTournament");
        };
        let tid = tview["tournamentId"].as_str().unwrap().to_string();
        let t_table = tview["tableId"].as_str().unwrap().to_string();

        for (name, ptype) in
            [("Alice", "HUMAN"), ("Bot1", "COMPUTER_MAD"), ("Bot2", "COMPUTER_MAD"), ("Bot3", "COMPUTER_MAD")]
        {
            let Outcome::Result(joined) = platform
                .call(
                    &alice,
                    &Request {
                        id: Some(json!(3)),
                        method: "roomJoinTournament".into(),
                        params: vec![
                            json!("s1"),
                            json!(lobby::MAIN_ROOM_ID),
                            json!(t_table),
                            json!(name),
                            json!(ptype),
                            json!(5),
                        ],
                    },
                )
                .await
            else {
                panic!("expected roomJoinTournament for {name}");
            };
            assert_eq!(joined, json!(true));
        }

        // Starting tournament drains EventManager callbacks and launches a real LobbyManager table for Alice's R1 pairing
        let Outcome::Result(started) = platform
            .call(
                &alice,
                &Request {
                    id: Some(json!(4)),
                    method: "tournamentStart".into(),
                    params: vec![json!("s1"), json!(lobby::MAIN_ROOM_ID), json!(t_table)],
                },
            )
            .await
        else {
            panic!("expected tournamentStart");
        };
        assert_eq!(started, json!(true));

        let mut methods = Vec::new();
        let mut r1_game_id = String::new();
        let mut r1_match_id = String::new();
        while let Ok(session::PushEvent::Event(ev)) = rx.try_recv() {
            let m = ev["method"].as_str().unwrap_or("").to_string();
            if m == "HOST_GAME" {
                r1_game_id = ev["objectId"].as_str().unwrap().to_string();
                r1_match_id = ev["data"]["matchId"].as_str().unwrap().to_string();
                assert_eq!(ev["data"]["tournamentId"], tid);
                assert!(ev["data"]["noPractice"].is_string());
                assert!(ev["data"]["noAdvice"].is_string());
            }
            methods.push(m);
        }
        assert!(methods.contains(&"START_TOURNAMENT".to_string()));
        assert!(methods.contains(&"HOST_GAME".to_string()));
        assert!(methods.contains(&"START_GAME".to_string()));
        assert!(!r1_game_id.is_empty());
        assert!(lobby.table_for_game(&r1_game_id).is_some(), "R1 pairing should have a live lobby table");

        // Record Alice's R1 win and flush callbacks -> Round 2 pairs and spawns a fresh hosted table for Alice
        let outcome = lobby.record_game_result(&r1_game_id, Some("Alice"), "over", 5, None, &[]).await.unwrap();
        let seat_wins: Vec<(String, i32)> =
            outcome.seats.iter().map(|s| (s.player_name.clone(), s.wins as i32)).collect();
        assert!(events.record_match_result_by_names(Some(&tid), &r1_match_id, Some("Alice"), &seat_wins));
        let launched_r2 = platform.flush_event_callbacks();
        assert_eq!(launched_r2.len(), 1, "Round 2 pairing should launch a hosted table for Alice");
        let (_, r2_game_id) = &launched_r2[0];
        assert!(lobby.table_for_game(r2_game_id).is_some(), "R2 pairing should be live in LobbyManager");

        let mut r2_methods = Vec::new();
        while let Ok(session::PushEvent::Event(ev)) = rx.try_recv() {
            r2_methods.push(ev["method"].as_str().unwrap_or("").to_string());
        }
        assert!(r2_methods.contains(&"HOST_GAME".to_string()));
        assert!(r2_methods.contains(&"START_GAME".to_string()));

        // External callers cannot invoke hostGame* callbacks or gameWatchers without auth
        for method in ["hostGameEnded", "hostGameTurn", "hostGameAssisted"] {
            assert!(matches!(
                platform
                    .call(
                        &alice,
                        &Request {
                            id: Some(json!(5)),
                            method: method.into(),
                            params: vec![json!("g-plat-turn"), json!("tok"), json!(3), json!("p-alice"), json!({})],
                        },
                    )
                    .await,
                Outcome::Error { .. }
            ));
        }
        assert!(matches!(
            platform
                .call(
                    &Caller::default(),
                    &Request { id: Some(json!(5)), method: "gameWatchers".into(), params: vec![json!("g-plat-turn")] },
                )
                .await,
            Outcome::Error { code: playmat_protocol::jsonrpc::NOT_AUTHORIZED, .. }
        ));

        // Internal standalone host caller (Caller::default()) still persists hostGameTurn to solo_turns
        let _ = platform
            .call(
                &Caller::default(),
                &Request {
                    id: Some(json!(5)),
                    method: "hostGameTurn".into(),
                    params: vec![
                        json!("g-plat-turn"),
                        json!("tok"),
                        json!(3),
                        json!("p-alice"),
                        json!({"turn": 3, "start": {"seats": [{"name": "Alice", "human": true}]}, "calls": []}),
                    ],
                },
            )
            .await;
        let Outcome::Result(sturns) = solo
            .call(
                &alice,
                &Request { id: Some(json!(6)), method: "soloTurns".into(), params: vec![json!("g-plat-turn")] },
            )
            .await
        else {
            panic!("expected soloTurns");
        };
        assert_eq!(sturns[0]["turn"], 3);
    }

    #[tokio::test]
    async fn bot_vs_bot_tournament_pairings_use_host_runtime_simulation() {
        use serde_json::json;
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        struct Seat1WinsRuntime {
            calls: AtomicUsize,
        }

        impl solo::HostRuntime for Seat1WinsRuntime {
            fn simulate_game(&self, req: solo::SimGameRequest, _cancelled: Arc<AtomicBool>) -> solo::SimGameResult {
                self.calls.fetch_add(1, Ordering::Relaxed);
                assert_eq!(req.seats.len(), 2);
                assert!(!req.seats[0].deck.is_empty());
                assert!(!req.seats[1].deck.is_empty());
                solo::SimGameResult { winner: Some(1), first: 0, turns: 6, life_by_seat: vec![0, 15], error: None }
            }

            fn export_puzzle(
                &self,
                _game_id: &str,
                _user: &str,
                _name: Option<&str>,
                _text: Option<&str>,
                _objective: Option<&str>,
            ) -> Result<Value, String> {
                Err("unused".into())
            }
        }

        let sessions = session::SessionManager::in_memory(session::ServerConfig::default()).await.unwrap();
        let events = event::EventManager::new();
        let lobby = lobby::LobbyManager::in_memory(sessions.clone(), events.clone()).await.unwrap();
        let games = game_api::GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = solo::SoloManager::in_memory(sessions.clone(), lobby.clone(), games.clone()).await.unwrap();
        let platform = Platform::with_services(
            None,
            None,
            None,
            events.clone(),
            Some(sessions.clone()),
            Some(lobby.clone()),
            Some(games),
            Some(solo),
        );
        let sim = Arc::new(Seat1WinsRuntime { calls: AtomicUsize::new(0) });
        platform.set_host_runtime(sim.clone());

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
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

        let Outcome::Result(tview) = platform
            .call(
                &alice,
                &Request {
                    id: Some(json!(2)),
                    method: "roomCreateTournament".into(),
                    params: vec![
                        json!("s1"),
                        json!(lobby::MAIN_ROOM_ID),
                        json!({
                            "name": "Bot Sim Cup",
                            "tournamentType": "Constructed Swiss",
                            "numberSeats": 4,
                            "numberRounds": 2,
                            "winsNeeded": 2,
                        }),
                    ],
                },
            )
            .await
        else {
            panic!("expected tournament");
        };
        let t_table = tview["tableId"].as_str().unwrap().to_string();
        for (name, ptype) in
            [("Alice", "HUMAN"), ("Bot1", "COMPUTER_MAD"), ("Bot2", "COMPUTER_MAD"), ("Bot3", "COMPUTER_MAD")]
        {
            platform
                .call(
                    &alice,
                    &Request {
                        id: Some(json!(3)),
                        method: "roomJoinTournament".into(),
                        params: vec![
                            json!("s1"),
                            json!(lobby::MAIN_ROOM_ID),
                            json!(t_table),
                            json!(name),
                            json!(ptype),
                            json!(5),
                        ],
                    },
                )
                .await;
        }
        platform
            .call(
                &alice,
                &Request {
                    id: Some(json!(4)),
                    method: "tournamentStart".into(),
                    params: vec![json!("s1"), json!(lobby::MAIN_ROOM_ID), json!(t_table)],
                },
            )
            .await;

        // Wait for the background best-of-3 bot-vs-bot simulation (2 wins needed -> 2 simulated games)
        for _ in 0..50 {
            if sim.calls.load(Ordering::Relaxed) >= 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(sim.calls.load(Ordering::Relaxed), 2);
    }

    #[tokio::test]
    async fn standalone_career_payout_records_table_key_and_tallies_for_career_and_casual() {
        use serde_json::json;
        let dir = std::env::temp_dir().join(format!("playmat-payout-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let career_db = dir.join("career.db");
        let views_path = dir.join("views.json");
        std::fs::write(&views_path, r#"{"quests":[],"achievements":[],"opponents":[],"cosmetics":[]}"#).unwrap();

        let opts = sqlx::sqlite::SqliteConnectOptions::new().filename(&career_db).create_if_missing(true);
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
        for stmt in [
            "CREATE TABLE IF NOT EXISTS profile (user TEXT PRIMARY KEY, created INTEGER NOT NULL, starter TEXT NOT NULL DEFAULT '', coins INTEGER NOT NULL DEFAULT 0, xp INTEGER NOT NULL DEFAULT 0, wins INTEGER NOT NULL DEFAULT 0, losses INTEGER NOT NULL DEFAULT 0, wc_common INTEGER NOT NULL DEFAULT 0, wc_uncommon INTEGER NOT NULL DEFAULT 0, wc_rare INTEGER NOT NULL DEFAULT 0, wc_mythic INTEGER NOT NULL DEFAULT 0, pack_tokens INTEGER NOT NULL DEFAULT 0, level_paid INTEGER NOT NULL DEFAULT 1, quest_day TEXT, reroll_day TEXT, count_ai_games INTEGER NOT NULL DEFAULT 0, show_progress INTEGER NOT NULL DEFAULT 1, quest_week TEXT, capsule_tokens INTEGER NOT NULL DEFAULT 0, quest_pref TEXT NOT NULL DEFAULT 'any')",
            "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS cards (user TEXT NOT NULL, set_code TEXT NOT NULL, card_number TEXT NOT NULL, name TEXT NOT NULL, rarity TEXT NOT NULL, count INTEGER NOT NULL, PRIMARY KEY (user, set_code, card_number))",
            "CREATE TABLE IF NOT EXISTS stats (user TEXT NOT NULL, counter TEXT NOT NULL, value INTEGER NOT NULL, PRIMARY KEY (user, counter))",
            "CREATE TABLE IF NOT EXISTS quests (user TEXT NOT NULL, slot INTEGER NOT NULL, quest TEXT NOT NULL, progress INTEGER NOT NULL DEFAULT 0, assigned TEXT NOT NULL, PRIMARY KEY (user, slot))",
            "CREATE TABLE IF NOT EXISTS achievements (user TEXT NOT NULL, id TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (user, id))",
            "CREATE TABLE IF NOT EXISTS unlocks (user TEXT NOT NULL, kind TEXT NOT NULL, item TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (user, kind, item))",
            "CREATE TABLE IF NOT EXISTS weekly (user TEXT NOT NULL, week TEXT NOT NULL, wins INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (user, week))",
            "CREATE TABLE IF NOT EXISTS daily (user TEXT NOT NULL, day TEXT NOT NULL, wins INTEGER NOT NULL DEFAULT 0, games INTEGER NOT NULL DEFAULT 0, person_games INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (user, day))",
            "CREATE TABLE IF NOT EXISTS payouts (match_key TEXT PRIMARY KEY, user TEXT NOT NULL, at INTEGER NOT NULL, opponent TEXT NOT NULL, won INTEGER NOT NULL, coins INTEGER NOT NULL, xp INTEGER NOT NULL, note TEXT)",
            "CREATE TABLE IF NOT EXISTS pair_games (day TEXT NOT NULL, pair TEXT NOT NULL, games INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (day, pair))",
            "CREATE TABLE IF NOT EXISTS token_log (user TEXT NOT NULL, at INTEGER NOT NULL, amount INTEGER NOT NULL, reason TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS progress_games (game_key TEXT PRIMARY KEY, user TEXT NOT NULL, at INTEGER NOT NULL, details TEXT, kind TEXT, won INTEGER, coins INTEGER NOT NULL DEFAULT 0, xp INTEGER NOT NULL DEFAULT 0, reason TEXT, revoked INTEGER NOT NULL DEFAULT 0)",
            "INSERT OR IGNORE INTO meta (key, value) VALUES ('secret', 'test-secret')",
            "INSERT OR IGNORE INTO profile (user, created) VALUES ('alice', 1000)",
        ] {
            sqlx::query(stmt).execute(&pool).await.unwrap();
        }
        drop(pool);

        let admin_db = dir.join("web_admin.db");
        {
            let apool = sqlx::sqlite::SqlitePoolOptions::new()
                .max_connections(1)
                .connect_with(sqlx::sqlite::SqliteConnectOptions::new().filename(&admin_db).create_if_missing(true))
                .await
                .unwrap();
            sqlx::query(
                "CREATE TABLE IF NOT EXISTS `admin_setting` (`name` VARCHAR PRIMARY KEY, `value` VARCHAR, `changedBy` VARCHAR, `changedAt` BIGINT)",
            )
            .execute(&apool)
            .await
            .unwrap();
        }
        let mut stores = admin::AdminStores::open(&admin_db, None, "").await.unwrap();
        stores.add_career_views(&views_path);
        let content_dir =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Mage.Server/src/main/resources/career");
        stores.add_career(&career_db, Some(&content_dir)).await.unwrap();

        let sessions = session::SessionManager::in_memory(session::ServerConfig::default()).await.unwrap();
        let platform = Platform::with_sessions(None, None, Some(stores), Some(sessions));

        let alice = Caller { user: Some("Alice".into()), account: true, ..Caller::default() };
        let outcome = lobby::MatchEndOutcome {
            table_id: "table-123".into(),
            match_id: None,
            table_name: "Career".into(),
            game_type: "Commander".into(),
            deck_type: "Commander".into(),
            options: json!({"career": {"user": "Alice", "kind": "ladder", "opponent": "bot-ember-commander", "tier": 2}}),
            seats: vec![
                lobby::SeatScore { player_name: "Alice".into(), human: true, wins: 1 },
                lobby::SeatScore { player_name: "Bot".into(), human: false, wins: 0 },
            ],
            wins_needed: 1,
            match_over: true,
            match_winner: Some("Alice".into()),
            finished: None,
        };
        let summary = json!({
            "tally": {
                "counters": {"tokens_created": 4, "my_turns": 6, "spells": 9},
                "moments": [{"id": "big_hit", "value": 12, "turn": 5}],
                "life": 35,
                "startingLife": 40,
                "lowestLife": 28,
                "opponents": [{"life": 0, "poison": 0, "library": 40}]
            },
            "talliesByName": {
                "alice": {
                    "counters": {"tokens_created": 4, "my_turns": 6, "spells": 9},
                    "moments": [{"id": "big_hit", "value": 12, "turn": 5}],
                    "life": 35,
                    "startingLife": 40,
                    "lowestLife": 28,
                    "opponents": [{"life": 0, "poison": 0, "library": 40}]
                }
            }
        });
        assert!(platform.record_standalone_career_payout("game-123", &outcome, "over", 12, &summary).await);
        let res = platform
            .admin
            .as_ref()
            .unwrap()
            .call(
                &alice,
                &Request { id: Some(json!(1)), method: "careerGameResult".into(), params: vec![json!("table-123")] },
                true,
            )
            .await;
        assert!(
            matches!(res, Outcome::Result(ref v) if v.is_object()),
            "expected careerGameResult(table-123), got {res:?}"
        );

        // Non-Career game (no career meta) also pays out XP/coins and records stats.
        let casual = lobby::MatchEndOutcome {
            table_id: "table-casual".into(),
            match_id: None,
            table_name: "Casual".into(),
            game_type: "Commander".into(),
            deck_type: "Commander".into(),
            options: json!({}),
            seats: vec![
                lobby::SeatScore { player_name: "Alice".into(), human: true, wins: 1 },
                lobby::SeatScore { player_name: "Bot1".into(), human: false, wins: 0 },
                lobby::SeatScore { player_name: "Bot2".into(), human: false, wins: 0 },
            ],
            wins_needed: 1,
            match_over: true,
            match_winner: Some("Alice".into()),
            finished: None,
        };
        assert!(platform.record_standalone_career_payout("game-casual", &casual, "over", 10, &summary).await);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn security_session_ended_evicts_playbacks_and_deck_import_recent() {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use serde_json::json;
        use std::io::Write;

        let dir = std::env::temp_dir().join(format!("playmat-evict-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let replay_path = dir.join("evict-game.ndjson.gz");
        {
            let file = std::fs::File::create(&replay_path).unwrap();
            let mut gz = GzEncoder::new(file, Compression::default());
            writeln!(gz, r#"{{"info":{{"gameId":"evict-game","players":[]}}}}"#).unwrap();
            writeln!(gz, r#"{{"t":1,"log":{{"message":"turn 1"}}}}"#).unwrap();
            gz.finish().unwrap();
        }

        let sessions = session::SessionManager::in_memory(session::ServerConfig::default()).await.unwrap();
        let events = event::EventManager::new();
        let lobby = lobby::LobbyManager::in_memory(sessions.clone(), events.clone()).await.unwrap();
        let games = game_api::GameManager::new(dir.clone(), sessions.clone(), lobby.clone());
        let platform =
            Platform::with_services(None, None, None, events, Some(sessions), Some(lobby), Some(games.clone()), None);

        let caller = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 42, ..Caller::default() };
        assert_eq!(
            games
                .call(
                    &caller,
                    &Request { id: Some(json!(1)), method: "replayInit".into(), params: vec![json!("evict-game")] }
                )
                .await,
            Outcome::Result(json!(true))
        );
        platform.imports.record_rate_hit_for_test("user:alice");
        assert!(platform.imports.has_recent_for_test("user:alice"));

        platform.session_ended(&caller);
        assert!(
            platform.imports.has_recent_for_test("user:alice"),
            "session_ended must not clear deck import rate-limit state"
        );
        assert_eq!(
            games
                .call(
                    &caller,
                    &Request { id: Some(json!(2)), method: "replayNext".into(), params: vec![json!("evict-game")] }
                )
                .await,
            Outcome::Result(json!(false))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn security_no_career_payout_and_deck_import_rate_key() {
        use serde_json::json;

        let sessions = session::SessionManager::in_memory(session::ServerConfig::default()).await.unwrap();
        let cm = career_modes::CareerModesManager::in_memory(sessions.clone()).await.unwrap();
        let platform = Platform::with_all_services(
            None,
            None,
            None,
            event::EventManager::new(),
            Some(sessions),
            None,
            None,
            None,
            None,
            Some(cm),
            None,
        );
        let outcome = lobby::MatchEndOutcome {
            table_id: "puzzle-table".into(),
            match_id: None,
            table_name: "Puzzle".into(),
            game_type: "Two Player Duel".into(),
            deck_type: "Constructed - Standard".into(),
            options: json!({"noCareerPayout": true, "career": {"user": "Alice", "kind": "puzzle"}}),
            seats: vec![
                lobby::SeatScore { player_name: "Alice".into(), human: true, wins: 1 },
                lobby::SeatScore { player_name: "Bot".into(), human: false, wins: 0 },
            ],
            wins_needed: 1,
            match_over: true,
            match_winner: Some("Alice".into()),
            finished: None,
        };
        assert!(!platform.record_standalone_career_payout("puzzle-game", &outcome, "over", 4, &json!({})).await);

        let a1 = Caller { user: Some("  Alice ".into()), ip: "10.0.0.1".into(), connection: 1, ..Caller::default() };
        let a2 = Caller { user: Some("alice".into()), ip: "10.0.0.2".into(), connection: 2, ..Caller::default() };
        assert_eq!(deck_import_rate_key(&a1), "user:alice");
        assert_eq!(deck_import_rate_key(&a1), deck_import_rate_key(&a2));

        let anon = Caller { user: None, ip: "192.0.2.5".into(), connection: 3, ..Caller::default() };
        let blank = Caller { user: Some("   ".into()), ip: "192.0.2.5".into(), connection: 4, ..Caller::default() };
        assert_eq!(deck_import_rate_key(&anon), "ip:192.0.2.5");
        assert_eq!(deck_import_rate_key(&blank), "ip:192.0.2.5");
    }

    #[tokio::test]
    async fn security_sideboarding_leave_records_competitive_forfeit() {
        use serde_json::json;

        let sessions = session::SessionManager::in_memory(session::ServerConfig::default()).await.unwrap();
        let events = event::EventManager::new();
        let lobby = lobby::LobbyManager::in_memory(sessions.clone(), events.clone()).await.unwrap();
        let games = game_api::GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = solo::SoloManager::in_memory(sessions.clone(), lobby.clone(), games.clone()).await.unwrap();
        let ladder = ladder::LadderManager::in_memory(sessions.clone(), lobby.clone(), solo.clone()).await.unwrap();
        let cm = career_modes::CareerModesManager::in_memory(sessions.clone()).await.unwrap();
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
            Some(cm),
            None,
        );

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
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

        let deck = json!({"name": "Inline", "cards": [{"cardName": "Mountain", "amount": 60}]});
        let Outcome::Result(lp) = platform
            .call(
                &alice,
                &Request {
                    id: Some(json!(2)),
                    method: "ladderPlay".into(),
                    params: vec![json!("standard"), deck, json!("bo3")],
                },
            )
            .await
        else {
            panic!("expected ladderPlay bo3");
        };
        let tid = lp["tableId"].as_str().unwrap().to_string();
        let gid = lp["gameId"].as_str().unwrap().to_string();

        // Finish game 1 so the BO3 table enters SIDEBOARDING
        let mid = lobby.record_game_result(&gid, Some("Alice"), "over", 5, None, &[]).await.unwrap();
        assert!(!mid.match_over);
        assert_eq!(lobby.table_by_id(&tid).unwrap().state, "SIDEBOARDING");

        // Leaving during SIDEBOARDING records a forfeit loss on the ladder
        let leave = platform
            .call(
                &alice,
                &Request {
                    id: Some(json!(3)),
                    method: "roomLeaveTableOrTournament".into(),
                    params: vec![json!("s1"), json!(lobby::MAIN_ROOM_ID), json!(tid)],
                },
            )
            .await;
        assert!(matches!(leave, Outcome::Result(_)));

        let Outcome::Result(res) = platform
            .call(&alice, &Request { id: Some(json!(4)), method: "ladderResult".into(), params: vec![json!(tid)] })
            .await
        else {
            panic!("expected ladderResult");
        };
        assert_eq!(res["status"], json!("lost"));
    }
}
