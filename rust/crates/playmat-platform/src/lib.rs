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
pub mod career_modes;
pub mod catalog;
pub mod deckimport;
pub mod decks;
pub mod dice;
pub mod event;
pub mod game_api;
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
        Arc::new(Platform {
            catalog_path: catalog,
            catalog: RwLock::new(None),
            catalog_modified: Mutex::new(None),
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
    /// Returns `(table_id, game_id)` for every hosted tournament pairing launched.
    pub fn flush_event_callbacks(&self) -> Vec<(String, String)> {
        let mut launched = Vec::new();
        for _ in 0..16 {
            let callbacks = self.events.drain_callbacks();
            if callbacks.is_empty() {
                break;
            }
            for cb in callbacks {
                if cb.method == "TOURNAMENT_PAIRING" {
                    let data = &cb.data;
                    let tid = data["tournamentId"].as_str().unwrap_or(&cb.object_id);
                    let match_id = data["matchId"].as_str().unwrap_or("");
                    if match_id.is_empty() || !self.events.is_pairing_open(tid, match_id) {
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
                        if let Some(lobby) = &self.lobby {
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
                                Ok(ids) => launched.push(ids),
                                Err(e) => warn!("Tournament pairing {match_id} could not start: {e}"),
                            }
                        }
                    } else {
                        // Bot-vs-bot pairing: resolve deterministically so the round can advance
                        let p1_id = p1["playerId"].as_str().unwrap_or("");
                        let p2_id = p2["playerId"].as_str().unwrap_or("");
                        let hash = match_id.bytes().fold(0u64, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u64));
                        let (winner, w1, w2) = if hash.is_multiple_of(2) {
                            (p1_id, wins_needed as i32, 0)
                        } else {
                            (p2_id, 0, wins_needed as i32)
                        };
                        self.events.record_match_result(Some(tid), match_id, Some(winner), w1, w2);
                    }
                    continue;
                }
                if let Some(sessions) = &self.sessions {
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
    ) -> bool {
        let career_meta = outcome.options.get("career").filter(|v| v.is_object());
        let explicit_payout = outcome.options.get("careerPayout").and_then(Value::as_bool) == Some(true)
            || outcome.options.get("payout").is_some_and(|v| v.is_object());
        if career_meta.is_none() && !explicit_payout {
            return false;
        }

        let now = session::now_ms();
        let (day, _) = career::utc_day_and_week(now);
        let all_humans: Vec<&lobby::SeatScore> = outcome.seats.iter().filter(|s| s.human).collect();
        let kind_str = career_meta
            .and_then(|c| c.get("kind"))
            .and_then(Value::as_str)
            .unwrap_or(if all_humans.len() > 1 { "person" } else { "ai" });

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
                let won = outcome.match_winner.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(&user));
                Some(payouts::Event {
                    event: "matchEnded".into(),
                    key: game_id.to_string(),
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
                    counters: Default::default(),
                    moments: Vec::new(),
                })
            } else {
                let seats: Vec<payouts::Seat> = all_humans
                    .iter()
                    .map(|s| {
                        let won =
                            outcome.match_winner.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(&s.player_name));
                        payouts::Seat {
                            user: s.player_name.clone(),
                            won,
                            match_won: won,
                            counted: true,
                            counters: Default::default(),
                            moments: Vec::new(),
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
                    return paid;
                }
            }
        }

        if let Some(cm_mgr) = &self.career_modes {
            let mut any_paid = false;
            for seat in all_humans {
                let won = outcome.match_winner.as_deref().is_some_and(|w| w.eq_ignore_ascii_case(&seat.player_name));
                let game_key = format!("{game_id}/{}", seat.player_name.to_lowercase());
                if cm_mgr.record_match_payout(&seat.player_name, &game_key, kind_str, won, turns, reason).await {
                    any_paid = true;
                }
            }
            return any_paid;
        }
        false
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
            let outcome = lobby.call(caller, request).await;
            if matches!(request.method.as_str(), "deckSubmit" | "submitDeck" | "roomLeaveTableOrTournament") {
                self.flush_event_callbacks();
            }
            return outcome;
        }
        if let Some(games) = self.games.as_ref().filter(|g| g.handles(&request.method)) {
            let outcome = games.call(caller, request).await;
            if request.method == "hostGameTurn" {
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
                // a session call: before login, Java says so
                let (Some(_), Some(Value::String(link))) = (&caller.user, request.params.first()) else {
                    return Outcome::Declined;
                };
                return self.imports.import(link, &caller.connection.to_string()).await;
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
                // `call.string(0)`, `call.object(1, DeckCardLists.class)`: anything unusual is left to Java's messages
                let (Some(Value::String(deck_type)), Some(deck @ Value::Object(_))) =
                    (request.params.first(), request.params.get(1))
                else {
                    return Outcome::Declined;
                };
                match catalog.validate(deck_type, deck).await {
                    Ok(Ok(Some(result))) => Ok(result),
                    Ok(Ok(None)) => return Outcome::Declined,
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
                    Ok(None) => return Outcome::Declined,
                    other => other.map(|views| Value::Array(views.unwrap_or_default())),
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
        assert_eq!(playmat_protocol::methods().len(), 304);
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

        // Also verify Platform::call("hostGameTurn") persists to solo_turns
        let _ = platform
            .call(
                &alice,
                &Request {
                    id: Some(json!(5)),
                    method: "hostGameTurn".into(),
                    params: vec![
                        json!("g-plat-turn"),
                        json!("tok"),
                        json!(3),
                        json!("p-alice"),
                        json!({"turn": 3, "calls": []}),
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
}
