//! Seasonal analytics (`fieldMeta`, `deckStats`, `archetypeStats`, `contracts`),
//! recent match history formatting (with `opponentKind`, `ghostOwner`, `podOpponents`),
//! past season summaries, and Living Mythic Standings (merging humans + top deduplicated bots).

use crate::ladder::matchmaker::candidates_by_deck;
use crate::ladder::rewards::{season_end_payout, CONTRACTS};
use crate::ladder::roster::{BotEntry, LadderRoster, Persona};
use crate::ladder::seasons::{effective_target, label, placement, rank_index, rank_name, Seasons};
use crate::ladder::store::{GameRow, LadderStore, StandingRow};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

pub struct SeasonAnalytics {
    pub deck_stats: Vec<Value>,
    pub archetype_stats: Vec<Value>,
    pub contract_progress: HashMap<&'static str, i64>,
    pub arch_record_map: HashMap<String, (i64, i64)>,
}

pub fn compute_season_analytics(roster: &LadderRoster, season_games: &[GameRow]) -> SeasonAnalytics {
    let mut decks_map: HashMap<String, (i64, i64, i64)> = HashMap::new();
    let mut arch_map: HashMap<String, (i64, i64, i64)> = HashMap::new();
    let mut won_decks: HashSet<String> = HashSet::new();
    let mut defeated_archetypes: HashSet<String> = HashSet::new();
    let mut lost_archetypes: HashSet<String> = HashSet::new();
    let mut avenged_rival = false;
    let mut bo3_comeback = false;
    let mut best_streak = 0i64;
    let mut cur_streak = 0i64;

    // Iterate oldest to newest so streaks & rival-avenged track chronologically
    for g in season_games.iter().rev() {
        let met = roster.bot(&g.bot);
        let arch = g
            .bot_archetype
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase())
            .or_else(|| met.map(BotEntry::effective_archetype))
            .unwrap_or_else(|| "midrange".into());
        let deck_label = if g.deck.trim().is_empty() { "Deck".to_string() } else { g.deck.clone() };

        let ds = decks_map.entry(deck_label.clone()).or_default();
        let a_entry = arch_map.entry(arch.clone()).or_default();
        match g.status.as_str() {
            "won" => {
                ds.0 += 1;
                a_entry.0 += 1;
                won_decks.insert(deck_label);
                defeated_archetypes.insert(arch.clone());
                if lost_archetypes.contains(&arch) {
                    avenged_rival = true;
                }
                if g.game_score.as_deref() == Some("2-1") {
                    bo3_comeback = true;
                }
                cur_streak += 1;
                if cur_streak > best_streak {
                    best_streak = cur_streak;
                }
            }
            "lost" => {
                ds.1 += 1;
                a_entry.1 += 1;
                lost_archetypes.insert(arch);
                cur_streak = 0;
            }
            _ => {
                ds.2 += 1;
                a_entry.2 += 1;
                cur_streak = 0;
            }
        }
    }

    let mut deck_list: Vec<(String, (i64, i64, i64))> = decks_map.into_iter().collect();
    deck_list.sort_by(|a, b| (b.1 .0 + b.1 .1 + b.1 .2).cmp(&(a.1 .0 + a.1 .1 + a.1 .2)).then_with(|| a.0.cmp(&b.0)));
    let deck_stats: Vec<Value> = deck_list
        .into_iter()
        .map(|(deck, (won, lost, drew))| json!({"deck": deck, "won": won, "lost": lost, "drew": drew}))
        .collect();

    let arch_record_map: HashMap<String, (i64, i64)> =
        arch_map.iter().map(|(k, &(w, l, _))| (k.clone(), (w, l))).collect();

    let mut arch_list: Vec<(String, (i64, i64, i64))> = arch_map.into_iter().collect();
    arch_list.sort_by(|a, b| (b.1 .0 + b.1 .1 + b.1 .2).cmp(&(a.1 .0 + a.1 .1 + a.1 .2)).then_with(|| a.0.cmp(&b.0)));
    let archetype_stats: Vec<Value> = arch_list
        .into_iter()
        .map(|(archetype, (won, lost, drew))| json!({"archetype": archetype, "won": won, "lost": lost, "drew": drew}))
        .collect();

    let mut contract_progress = HashMap::new();
    contract_progress.insert("versatile", won_decks.len() as i64);
    contract_progress.insert("field-tested", defeated_archetypes.len() as i64);
    contract_progress.insert("streak-master", best_streak);
    contract_progress.insert("rival-avenged", i64::from(avenged_rival));
    contract_progress.insert("bo3-comeback", i64::from(bo3_comeback));

    SeasonAnalytics { deck_stats, archetype_stats, contract_progress, arch_record_map }
}

pub async fn build_contracts_json(
    store: &LadderStore,
    user: &str,
    format: &str,
    queue: &str,
    season: i64,
    progress_map: &HashMap<&'static str, i64>,
) -> Vec<Value> {
    let mut out = Vec::new();
    for spec in CONTRACTS {
        if spec.id == "bo3-comeback" && queue != "bo3" {
            continue;
        }
        let raw = progress_map.get(spec.id).copied().unwrap_or(0);
        let progress = raw.min(spec.target);
        let done = raw >= spec.target;
        let claimed = store.has_reward(user, format, queue, season, &format!("contract:{}", spec.id)).await;
        out.push(json!({
            "id": spec.id,
            "progress": progress,
            "target": spec.target,
            "done": done,
            "coins": spec.coins,
            "xp": spec.xp,
            "tokens": spec.tokens,
            "claimed": claimed,
        }));
    }
    out
}

pub fn build_field_meta(
    roster: &LadderRoster,
    format: &str,
    queue: &str,
    player_rating: f64,
    player_step: i64,
    arch_records: &HashMap<String, (i64, i64)>,
) -> Vec<Value> {
    if format == "limited" {
        return Vec::new();
    }
    let rank_idx = rank_index(player_step);
    let target = effective_target(player_rating, rank_idx, 0);
    let near = candidates_by_deck(roster, format, queue, target, rank_idx, 14);
    let mut by_arch: HashMap<String, (usize, Vec<String>)> = HashMap::new();
    for b in near {
        let arch = b.effective_archetype();
        let entry = by_arch.entry(arch).or_insert_with(|| (0, Vec::new()));
        entry.0 += 1;
        if entry.1.len() < 3 && !b.deck_name.is_empty() && !entry.1.contains(&b.deck_name) {
            entry.1.push(b.deck_name.clone());
        }
    }
    let mut entries: Vec<(String, usize, Vec<String>)> =
        by_arch.into_iter().map(|(arch, (decks, samples))| (arch, decks, samples)).collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    entries
        .into_iter()
        .take(6)
        .map(|(arch, decks, sample_decks)| {
            let (won, lost) = arch_records.get(&arch).copied().unwrap_or((0, 0));
            json!({
                "archetype": arch,
                "decks": decks,
                "sampleDecks": sample_decks,
                "won": won,
                "lost": lost,
            })
        })
        .collect()
}

pub fn build_past_seasons(
    roster: &LadderRoster,
    all_standings: &[StandingRow],
    current_season: i64,
    queue: &str,
) -> (Vec<Value>, Value) {
    let mut seasons = Vec::new();
    for s in all_standings {
        if s.season >= current_season {
            continue;
        }
        let end_pay = season_end_payout(queue, s.peak, &roster.league);
        let placed_label = if seasons.is_empty() { Some(label(placement(s.step))) } else { None };
        let mut entry = json!({
            "season": s.season,
            "seasonName": Seasons::name(s.season),
            "peakStep": s.peak,
            "peakRank": rank_name(s.peak),
            "peakLabel": label(s.peak),
            "endLabel": label(s.step),
            "coins": end_pay.coins,
            "tokens": end_pay.tokens,
            "packs": end_pay.packs,
            "mythicWildcards": end_pay.mythic_wildcards,
        });
        if let Some(pl) = placed_label {
            entry["placedLabel"] = json!(pl);
        }
        seasons.push(entry);
    }
    let last_season = seasons.first().cloned().unwrap_or(Value::Null);
    (seasons, last_season)
}

pub fn opponent_view_from_game_row(roster: &LadderRoster, row: &GameRow) -> Value {
    if let Some(raw_pilot) = row.pilot_json.as_deref() {
        if let Ok(parsed) = serde_json::from_str::<Value>(raw_pilot) {
            if parsed.is_object() {
                return parsed;
            }
        }
    }
    if row.opponent_kind == "human" {
        let name = row.opponent_name.as_deref().unwrap_or(&row.bot);
        return json!({
            "botId": row.bot,
            "name": name,
            "deckName": "",
            "archetype": row.bot_archetype.as_deref().unwrap_or("midrange"),
            "opponentKind": "human",
            "deckHidden": false,
        });
    }
    if let Some(bot) = roster.bot(&row.bot) {
        let mut persona = bot.persona.clone().unwrap_or_default();
        if let Some(oname) = row.opponent_name.as_deref().filter(|s| !s.is_empty()) {
            persona.name = oname.to_string();
        }
        return LadderRoster::opponent_view(bot, &persona, &row.opponent_kind, row.ghost_owner.as_deref());
    }
    let mut v = json!({
        "botId": row.bot,
        "name": row.opponent_name.as_deref().unwrap_or(&row.bot),
        "archetype": row.bot_archetype.as_deref().unwrap_or("midrange"),
        "opponentKind": row.opponent_kind,
        "deckHidden": false,
    });
    if let Some(owner) = &row.ghost_owner {
        v["ghostOwner"] = json!(owner);
    }
    v
}

pub fn build_recent_games(roster: &LadderRoster, rows: &[GameRow]) -> Vec<Value> {
    rows.iter()
        .filter(|r| r.status != "void")
        .map(|row| {
            let opp = opponent_view_from_game_row(roster, row);
            let pod_opponents: Option<Vec<Value>> = row.pod_bots.as_deref().and_then(|raw| {
                let parsed: Value = serde_json::from_str(raw).ok()?;
                let arr = parsed.as_array()?;
                let list: Vec<Value> = arr
                    .iter()
                    .filter_map(|item| {
                        if let Some(obj) = item.as_object() {
                            if let Some(v) = obj.get("opponent") {
                                return Some(v.clone());
                            }
                            return Some(item.clone());
                        }
                        let bid = item.as_str()?;
                        roster.bot(bid).map(|b| {
                            let p = b
                                .persona
                                .clone()
                                .unwrap_or_else(|| Persona { name: b.deck_name.clone(), ..Persona::default() });
                            LadderRoster::opponent_view(b, &p, "pilot", None)
                        })
                    })
                    .collect();
                (!list.is_empty()).then_some(list)
            });
            let delta = match (row.step_before, row.step_after) {
                (Some(b), Some(a)) => Some(a - b),
                _ => None,
            };
            let inspectable = row.status != "playing"
                && (row.bot_deck.as_deref().is_some_and(|s| !s.is_empty())
                    || row.pod_bots.as_deref().is_some_and(|s| !s.is_empty())
                    || roster.bot(&row.bot).is_some());
            let mut g = json!({
                "id": row.id,
                "status": row.status,
                "opponent": opp,
                "opponentKind": row.opponent_kind,
                "deck": row.deck,
                "botArchetype": row.bot_archetype,
                "stepBefore": row.step_before,
                "stepAfter": row.step_after,
                "delta": delta,
                "turns": row.turns,
                "gameScore": row.game_score,
                "inspectable": inspectable,
                "started": row.started,
                "ended": row.ended,
            });
            if let Some(owner) = &row.ghost_owner {
                g["ghostOwner"] = json!(owner);
            }
            if let Some(pods) = pod_opponents {
                g["podOpponents"] = Value::Array(pods);
            }
            g
        })
        .collect()
}

/// Builds Living Mythic Standings merging human Mythic players + top 25 deduplicated calibrated bots.
pub async fn build_mythic_standings(
    store: &LadderStore,
    roster: &LadderRoster,
    viewer: &str,
    format: &str,
    queue: &str,
    season: i64,
    include_bots: bool,
) -> Vec<Value> {
    struct Entry {
        name: String,
        rating: i64,
        skill: Option<i64>,
        bot: bool,
        deck_name: Option<String>,
        archetype: Option<String>,
        colors: Option<String>,
        games: i64,
        you: bool,
    }

    let mut rows: Vec<Entry> = Vec::new();
    for br in store.mythic_humans(format, queue, season).await {
        rows.push(Entry {
            you: br.user.eq_ignore_ascii_case(viewer),
            name: br.user,
            rating: br.value,
            skill: None,
            bot: false,
            deck_name: None,
            archetype: None,
            colors: None,
            games: br.games,
        });
    }

    if include_bots {
        let mut best_by_deck: HashMap<&str, Entry> = HashMap::new();
        for bot in roster.bots_for(format, queue) {
            let rating = bot.start_rating().rating.round() as i64;
            let key = bot.deck_key();
            let replace = best_by_deck.get(key).is_none_or(|prev| {
                rating > prev.rating || (rating == prev.rating && bot.skill > prev.skill.unwrap_or(0))
            });
            if replace {
                let name = bot
                    .persona
                    .as_ref()
                    .map(|p| p.name.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| bot.deck_name.clone());
                best_by_deck.insert(
                    key,
                    Entry {
                        name,
                        rating,
                        skill: Some(bot.skill),
                        bot: true,
                        deck_name: Some(bot.deck_name.clone()),
                        archetype: Some(bot.effective_archetype()),
                        colors: Some(bot.colors.clone()),
                        games: bot.games.unwrap_or(0),
                        you: false,
                    },
                );
            }
        }
        let mut bot_rows: Vec<Entry> = best_by_deck.into_values().collect();
        bot_rows.sort_by(|a, b| {
            b.rating.cmp(&a.rating).then_with(|| b.skill.cmp(&a.skill)).then_with(|| a.name.cmp(&b.name))
        });
        bot_rows.truncate(25);
        rows.extend(bot_rows);
    }

    rows.sort_by(|a, b| b.rating.cmp(&a.rating).then_with(|| a.bot.cmp(&b.bot)).then_with(|| a.name.cmp(&b.name)));
    rows.into_iter()
        .enumerate()
        .map(|(idx, e)| {
            let mut obj = json!({
                "rank": idx + 1,
                "name": e.name,
                "rating": e.rating,
                "bot": e.bot,
                "games": e.games,
                "you": e.you,
            });
            if let Some(sk) = e.skill {
                obj["skill"] = json!(sk);
                if sk >= 8 {
                    obj["boss"] = json!(true);
                }
            }
            if let Some(dn) = e.deck_name {
                obj["deckName"] = json!(dn);
            }
            if let Some(arch) = e.archetype {
                obj["archetype"] = json!(arch);
            }
            if let Some(cols) = e.colors {
                obj["colors"] = json!(cols);
            }
            obj
        })
        .collect()
}
