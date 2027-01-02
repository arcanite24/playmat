//! Rust-native Bo3 `LadderSideboarder`:
//! - Records ONLY publicly revealed human cards (`summary["revealedHumanCards"]` from `playmat-host`)
//! - Classifies opponent into `vs_graveyard`, `vs_control`, `vs_aggro`, `vs_artifacts_enchantments`, `vs_midrange`
//! - Applies scripted `playbooks.json` `in`/`out` swaps starting from the immutable Game 1 `base_deck`
//! - Falls back to a generic tag-based sideboarder so 100% of Bo3 bots with sideboards board meaningfully

use crate::ladder::roster::{
    add_card_to_array, count_card_in_array, remove_card_from_array, PlaybooksBundle, SideboardSwap,
};
use crate::limited::is_basic_land_name;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

#[derive(Default)]
pub struct SideboardTracker {
    revealed: Mutex<HashMap<String, HashSet<String>>>,
}

impl SideboardTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_revealed(&self, table_id: &str, cards: &[String]) {
        if table_id.is_empty() || cards.is_empty() {
            return;
        }
        let mut map = self.revealed.lock().unwrap();
        let entry = map.entry(table_id.to_string()).or_default();
        for c in cards {
            let trimmed = c.trim();
            if !trimmed.is_empty() {
                entry.insert(trimmed.to_string());
            }
        }
    }

    pub fn revealed_for(&self, table_id: &str) -> HashSet<String> {
        self.revealed.lock().unwrap().get(table_id).cloned().unwrap_or_default()
    }

    pub fn forget(&self, table_id: &str) {
        self.revealed.lock().unwrap().remove(table_id);
    }
}

/// Classifies publicly revealed human cards into a matchup tag:
/// `vs_graveyard`, `vs_control`, `vs_aggro`, `vs_artifacts_enchantments`, or `vs_midrange`.
pub fn classify_matchup(revealed: &HashSet<String>) -> &'static str {
    if revealed.is_empty() {
        return "vs_midrange";
    }
    let mut gy_signals = 0usize;
    let mut control_signals = 0usize;
    let mut aggro_signals = 0usize;
    let mut art_ench_signals = 0usize;
    let mut non_land = 0usize;

    for raw in revealed {
        let low = raw.to_lowercase();
        if is_basic_land_name(raw) || low.contains("land") && !low.contains("wasteland") {
            continue;
        }
        non_land += 1;

        if is_graveyard_card(&low) {
            gy_signals += 1;
        }
        if is_control_card(&low) {
            control_signals += 1;
        }
        if is_aggro_card(&low) {
            aggro_signals += 1;
        }
        if is_artifact_or_enchantment_card(&low) {
            art_ench_signals += 1;
        }
    }

    if gy_signals >= 2 {
        return "vs_graveyard";
    }
    if control_signals >= 2 {
        return "vs_control";
    }
    if aggro_signals >= 2 {
        return "vs_aggro";
    }
    if art_ench_signals >= 3 || (non_land >= 4 && art_ench_signals * 2 >= non_land) {
        return "vs_artifacts_enchantments";
    }
    "vs_midrange"
}

/// Applies Bo3 sideboarding cleanly starting from the immutable Game 1 `base_deck`.
/// Returns `(boarded_deck, matchup_tag, cards_swapped)`.
pub fn apply_sideboard(
    base_deck: &Value,
    playbook_id: Option<&str>,
    revealed: &HashSet<String>,
    playbooks: &PlaybooksBundle,
) -> (Value, &'static str, usize) {
    let matchup = classify_matchup(revealed);
    let mut deck = base_deck.clone();

    // 1. Try scripted playbook swap plan (with vs_midrange fallback)
    if let Some(pb_id) = playbook_id {
        if let Some(pb) = playbooks.deck(pb_id) {
            let plan = pb.sideboard.get(matchup).or_else(|| {
                if matchup != "vs_midrange" {
                    pb.sideboard.get("vs_midrange")
                } else {
                    None
                }
            });
            if let Some(swap) = plan {
                let n = apply_swap_plan(&mut deck, swap);
                if n > 0 {
                    return (deck, matchup, n);
                }
            }
        }
    }

    // 2. Generic tag-based fallback sideboarder so 100% of Bo3 bots with sideboards board meaningfully
    let n = apply_generic_sideboard(&mut deck, matchup);
    (deck, matchup, n)
}

/// Executes one scripted `in`/`out` swap plan, keeping maindeck and sideboard counts exact.
pub fn apply_swap_plan(deck: &mut Value, plan: &SideboardSwap) -> usize {
    if plan.cards_in.is_empty() || plan.cards_out.is_empty() {
        return 0;
    }
    let Some(main_arr) = deck.get("cards").and_then(Value::as_array) else {
        return 0;
    };
    let Some(sb_arr) = deck.get("sideboard").and_then(Value::as_array) else {
        return 0;
    };

    let mut bring_in: Vec<(String, usize)> = Vec::new();
    let mut in_total = 0usize;
    let mut sorted_in: Vec<(&String, &usize)> = plan.cards_in.iter().collect();
    sorted_in.sort_by_key(|(k, _)| *k);
    for (name, &want) in sorted_in {
        let avail = count_card_in_array(sb_arr, name);
        let take = want.min(avail);
        if take > 0 {
            bring_in.push((name.clone(), take));
            in_total += take;
        }
    }

    let mut take_out: Vec<(String, usize)> = Vec::new();
    let mut out_total = 0usize;
    let mut sorted_out: Vec<(&String, &usize)> = plan.cards_out.iter().collect();
    sorted_out.sort_by_key(|(k, _)| *k);
    for (name, &want) in sorted_out {
        let avail = count_card_in_array(main_arr, name);
        let take = want.min(avail);
        if take > 0 {
            take_out.push((name.clone(), take));
            out_total += take;
        }
    }

    let swap_count = in_total.min(out_total);
    if swap_count == 0 {
        return 0;
    }

    // Perform exact 1-for-1 swaps
    let mut main_mut = deck.get("cards").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut sb_mut = deck.get("sideboard").and_then(Value::as_array).cloned().unwrap_or_default();

    let mut rem_in = swap_count;
    for (name, qty) in bring_in {
        let n = qty.min(rem_in);
        if n == 0 {
            break;
        }
        remove_card_from_array(&mut sb_mut, &name, n);
        add_card_to_array(&mut main_mut, &name, n, None);
        rem_in -= n;
    }

    let mut rem_out = swap_count;
    for (name, qty) in take_out {
        let n = qty.min(rem_out);
        if n == 0 {
            break;
        }
        remove_card_from_array(&mut main_mut, &name, n);
        add_card_to_array(&mut sb_mut, &name, n, None);
        rem_out -= n;
    }

    if let Some(obj) = deck.as_object_mut() {
        obj.insert("cards".into(), Value::Array(main_mut));
        obj.insert("sideboard".into(), Value::Array(sb_mut));
    }
    swap_count
}

/// Tag-based fallback sideboarder: brings in up to 4 matchup-relevant sideboard cards
/// and cuts an equal number of lowest-priority non-land maindeck cards.
fn apply_generic_sideboard(deck: &mut Value, matchup: &str) -> usize {
    let main_arr = deck.get("cards").and_then(Value::as_array).cloned().unwrap_or_default();
    let sb_arr = deck.get("sideboard").and_then(Value::as_array).cloned().unwrap_or_default();
    if main_arr.is_empty() || sb_arr.is_empty() {
        return 0;
    }

    // Score sideboard cards by matchup relevance
    let mut sb_scored: Vec<(String, usize, i32)> = collect_zone_counts(&sb_arr)
        .into_iter()
        .filter(|(name, _)| !is_basic_land_name(name))
        .map(|(name, qty)| {
            let score = sideboard_relevance(&name, matchup);
            (name, qty, score)
        })
        .filter(|(_, _, score)| *score > 0)
        .collect();
    sb_scored.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));

    if sb_scored.is_empty() {
        // Bring in up to 2 generic non-land sideboard cards if nothing matched a specific tag
        let mut fallback_sb: Vec<(String, usize)> =
            collect_zone_counts(&sb_arr).into_iter().filter(|(name, _)| !is_basic_land_name(name)).collect();
        fallback_sb.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, qty) in fallback_sb.into_iter().take(2) {
            sb_scored.push((name, qty.min(2), 1));
        }
    }

    let mut plan = SideboardSwap::default();
    let mut budget = 4usize;
    for (name, qty, _) in sb_scored {
        if budget == 0 {
            break;
        }
        let take = qty.min(budget);
        if take > 0 {
            *plan.cards_in.entry(name).or_default() += take;
            budget -= take;
        }
    }
    let want_out = 4 - budget;
    if want_out == 0 {
        return 0;
    }

    // Pick lowest-relevance non-land maindeck cards to cut
    let mut main_scored: Vec<(String, usize, i32)> = collect_zone_counts(&main_arr)
        .into_iter()
        .filter(|(name, _)| !is_likely_land(name))
        .map(|(name, qty)| {
            let cut_priority = maindeck_cut_score(&name, matchup);
            (name, qty, cut_priority)
        })
        .collect();
    main_scored.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));

    let mut rem = want_out;
    for (name, qty, _) in main_scored {
        if rem == 0 {
            break;
        }
        // Avoid cutting all 4 copies of a core card when possible
        let max_cut = if qty >= 4 { 2 } else { qty };
        let cut = max_cut.min(rem);
        if cut > 0 {
            *plan.cards_out.entry(name).or_default() += cut;
            rem -= cut;
        }
    }
    apply_swap_plan(deck, &plan)
}

fn collect_zone_counts(arr: &[Value]) -> Vec<(String, usize)> {
    let mut map: HashMap<String, usize> = HashMap::new();
    for item in arr {
        if let Some(s) = item.as_str() {
            *map.entry(s.to_string()).or_default() += 1;
        } else if let Some(n) = item.get("cardName").or_else(|| item.get("name")).and_then(Value::as_str) {
            let qty = item.get("amount").or_else(|| item.get("quantity")).and_then(Value::as_u64).unwrap_or(1) as usize;
            *map.entry(n.to_string()).or_default() += qty;
        }
    }
    map.into_iter().collect()
}

fn is_likely_land(name: &str) -> bool {
    if is_basic_land_name(name) {
        return true;
    }
    let low = name.to_lowercase();
    low.contains("temple")
        || low.contains("fountain")
        || low.contains("crypt")
        || low.contains("shrine")
        || low.contains("garden")
        || low.contains("tomb")
        || low.contains("pool")
        || low.contains("vents")
        || low.contains("foundry")
        || low.contains("grounds")
        || low.contains("sanctum")
        || low.contains("verge")
        || low.contains("passage")
        || low.contains("cavern")
        || low.contains("moor")
        || low.contains("strand")
        || low.contains("mesa")
        || low.contains("delta")
        || low.contains("mire")
        || low.contains("heath")
        || low.contains("tarn")
        || low.contains("catacombs")
        || low.contains("flats")
        || low.contains("foothills")
        || low.contains("rainforest")
}

fn is_graveyard_card(low: &str) -> bool {
    low.contains("reanimat")
        || low.contains("unearth")
        || low.contains("exhume")
        || low.contains("dredge")
        || low.contains("goryo")
        || low.contains("arclight phoenix")
        || low.contains("greasefang")
        || low.contains("stitcher's supplier")
        || low.contains("faithless looting")
        || low.contains("entomb")
        || low.contains("living end")
        || low.contains("prized amalgam")
        || low.contains("narcomoeba")
        || low.contains("creeping chill")
        || low.contains("delve")
        || low.contains("murktide")
        || low.contains("abhorrent oculus")
        || low.contains("cauldron familiar")
        || low.contains("kroxa")
}

fn is_control_card(low: &str) -> bool {
    low.contains("counterspell")
        || low.contains("negate")
        || low.contains("absorb")
        || low.contains("wrath")
        || low.contains("supreme verdict")
        || low.contains("sunfall")
        || low.contains("day of judgment")
        || low.contains("farewell")
        || low.contains("no more lies")
        || low.contains("teferi")
        || low.contains("jace, the mind sculptor")
        || low.contains("memory deluge")
        || low.contains("force of will")
        || low.contains("force of negation")
        || low.contains("archmage's charm")
        || low.contains("temporary lockdown")
        || low.contains("get lost")
}

fn is_aggro_card(low: &str) -> bool {
    low.contains("monastery swiftspear")
        || low.contains("goblin guide")
        || low.contains("soul-scar mage")
        || low.contains("heartfire hero")
        || low.contains("slickshot")
        || low.contains("lightning bolt")
        || low.contains("lava spike")
        || low.contains("skewer the critics")
        || low.contains("shock")
        || low.contains("play with fire")
        || low.contains("eidolon of the great revel")
        || low.contains("raging goblin")
        || low.contains("emberheart challenger")
        || low.contains("hired claw")
        || low.contains("guide of souls")
        || low.contains("ocelot pride")
        || low.contains("kumano faces")
}

fn is_artifact_or_enchantment_card(low: &str) -> bool {
    low.contains("affinity")
        || low.contains("ornithopter")
        || low.contains("mox")
        || low.contains("urza's saga")
        || low.contains("cranial plating")
        || low.contains("simulacrum synthesizer")
        || low.contains("all that glitters")
        || low.contains("ethereal armor")
        || low.contains("leyline")
        || low.contains("up the beanstalk")
        || low.contains("caretaker's talent")
        || low.contains("unholy annex")
        || low.contains("fable of the mirror-breaker")
        || low.contains("smuggler's copter")
        || low.contains("frogmite")
        || low.contains("myr enforcer")
        || low.contains("patchwork automaton")
        || low.contains("ensoul artifact")
}

fn sideboard_relevance(name: &str, matchup: &str) -> i32 {
    let low = name.to_lowercase();
    match matchup {
        "vs_graveyard" => {
            if low.contains("rest in peace")
                || low.contains("soul-guide lantern")
                || low.contains("leyline of the void")
                || low.contains("relic of progenitus")
                || low.contains("tormod's crypt")
                || low.contains("unlicensed hearse")
                || low.contains("ghost vacuum")
                || low.contains("nihil spellbomb")
                || low.contains("scavenging ooze")
                || low.contains("surgical extraction")
                || low.contains("grafdigger's cage")
                || low.contains("endurance")
                || low.contains("faerie macabre")
                || low.contains("bojuka")
            {
                10
            } else if low.contains("exile") || low.contains("grave") || low.contains("counter") {
                4
            } else {
                0
            }
        }
        "vs_aggro" => {
            if low.contains("sweep")
                || low.contains("anger of the gods")
                || low.contains("pyroclasm")
                || low.contains("brotherhood's end")
                || low.contains("temporary lockdown")
                || low.contains("knockout blow")
                || low.contains("authority of the consuls")
                || low.contains("weather the storm")
                || low.contains("cut down")
                || low.contains("fatal push")
                || low.contains("lightning helix")
                || low.contains("swords to plowshares")
                || low.contains("path to exile")
                || low.contains("wrath")
                || low.contains("verdict")
                || low.contains("feed the clan")
                || low.contains("kor firewalker")
                || low.contains("dragon's claw")
                || low.contains("end the festivities")
                || low.contains("electrickery")
                || low.contains("breath weapon")
                || low.contains("fiery cannonade")
            {
                10
            } else if low.contains("shock") || low.contains("bolt") || low.contains("lifelink") || low.contains("gain")
            {
                5
            } else {
                0
            }
        }
        "vs_control" => {
            if low.contains("duress")
                || low.contains("thoughtseize")
                || low.contains("negate")
                || low.contains("disdainful stroke")
                || low.contains("mystical dispute")
                || low.contains("spell pierce")
                || low.contains("veil of summer")
                || low.contains("pyroblast")
                || low.contains("red elemental blast")
                || low.contains("hydroblast")
                || low.contains("blue elemental blast")
                || low.contains("liliana")
                || low.contains("planeswalker")
                || low.contains("chandra")
                || low.contains("kaito")
                || low.contains("unstoppable")
                || low.contains("cavern of souls")
                || low.contains("defense grid")
            {
                10
            } else if low.contains("counter") || low.contains("draw") || low.contains("discard") {
                4
            } else {
                0
            }
        }
        "vs_artifacts_enchantments" => {
            if low.contains("disenchant")
                || low.contains("naturalize")
                || low.contains("abrade")
                || low.contains("wear // tear")
                || low.contains("force of vigor")
                || low.contains("boseiju")
                || low.contains("pick your poison")
                || low.contains("tear asunder")
                || low.contains("destroy evil")
                || low.contains("cast into the fire")
                || low.contains("dust to dust")
                || low.contains("gorilla shaman")
                || low.contains("shenanigans")
                || low.contains("ancient grudge")
                || low.contains("collector ouphe")
                || low.contains("stony silence")
                || low.contains("haywire mite")
                || low.contains("knight of autumn")
                || low.contains("loran of the third path")
                || low.contains("brotherhood's end")
            {
                10
            } else if low.contains("destroy") || low.contains("exile") || low.contains("shatter") {
                4
            } else {
                0
            }
        }
        _ => {
            // vs_midrange: value, removal, planeswalkers, grindy threats
            if low.contains("destroy")
                || low.contains("exile")
                || low.contains("murder")
                || low.contains("doom blade")
                || low.contains("go for the throat")
                || low.contains("sheoldred")
                || low.contains("disdainful stroke")
                || low.contains("duress")
                || low.contains("thoughtseize")
                || low.contains("abrade")
                || low.contains("chandra")
                || low.contains("liliana")
                || low.contains("unlicensed hearse")
            {
                7
            } else {
                2
            }
        }
    }
}

fn maindeck_cut_score(name: &str, matchup: &str) -> i32 {
    let low = name.to_lowercase();
    match matchup {
        "vs_control" => {
            // Cut narrow creature removal against control
            if low.contains("cut down")
                || low.contains("fatal push")
                || low.contains("doom blade")
                || low.contains("go for the throat")
                || low.contains("murder")
                || low.contains("pacifism")
                || low.contains("swords to plowshares")
                || low.contains("path to exile")
                || low.contains("wrath")
                || low.contains("verdict")
            {
                10
            } else {
                2
            }
        }
        "vs_aggro" => {
            // Cut slow card draw / expensive top-end / counterspells against aggro
            if low.contains("divination")
                || low.contains("memory deluge")
                || low.contains("thoughtseize")
                || low.contains("duress")
                || low.contains("sign in blood")
                || low.contains("dragon")
                || low.contains("elemental")
                || low.contains("wurm")
            {
                10
            } else {
                2
            }
        }
        _ => 3,
    }
}
