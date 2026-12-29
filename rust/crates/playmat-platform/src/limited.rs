//! Limited booster generation, Cube/Chaos/Jumpstart pool builders, Draft bot/coach scoring,
//! and automatic 40-card Limited deck construction (Stage 2C).

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

/// Metadata for an expansion set's booster layout (exported from `ExpansionSet` in `catalog.sqlite` v5).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoosterSetInfo {
    pub code: String,
    pub name: String,
    pub has_boosters: bool,
    pub num_common: usize,
    pub num_uncommon: usize,
    pub num_rare: usize,
    pub num_land: usize,
    pub ratio_mythic: f64,
    pub has_basic_lands: bool,
}

impl Default for BoosterSetInfo {
    fn default() -> Self {
        Self {
            code: String::new(),
            name: String::new(),
            has_boosters: true,
            num_common: 10,
            num_uncommon: 3,
            num_rare: 1,
            num_land: 1,
            ratio_mythic: 8.0,
            has_basic_lands: true,
        }
    }
}

/// Minimal card descriptor for Limited booster generation, draft picks, and auto-deckbuilding.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct LimitedCard {
    /// Unique instance id inside a draft/sealed event (UUID string)
    pub id: String,
    pub name: String,
    pub set_code: String,
    pub card_number: String,
    /// "COMMON", "UNCOMMON", "RARE", "MYTHIC", "LAND", "SPECIAL"
    pub rarity: String,
    pub mana_value: i32,
    /// 5-bit WUBRG mask (W=1, U=2, B=4, R=8, G=16)
    pub colors: u8,
    pub is_land: bool,
    pub is_creature: bool,
}

impl LimitedCard {
    pub fn view_json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "displayName": self.name,
            "expansionSetCode": self.set_code,
            "cardNumber": self.card_number,
            "rarity": self.rarity,
            "manaValue": self.mana_value,
            "isLand": self.is_land,
            "isCreature": self.is_creature,
        })
    }

    pub fn deck_entry_json(&self) -> Value {
        json!({
            "cardName": self.name,
            "setCode": self.set_code,
            "cardNumber": self.card_number,
            "quantity": 1,
        })
    }

    pub fn simple_card_view(&self, id: &str) -> Value {
        json!({
            "id": id,
            "name": self.name,
            "displayName": self.name,
            "expansionSetCode": self.set_code,
            "cardNumber": self.card_number,
        })
    }
}

static DECK_VIEW_SEQ: AtomicU64 = AtomicU64::new(1);

fn next_deck_view_id() -> String {
    let seq = DECK_VIEW_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut rng = SeededRng::new(seq.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x517C_C1B7_2722_0A95));
    rng.next_uuid()
}

/// Converts a Limited pool into the Java `DeckView` JSON shape expected by `BuildScreen.tsx`.
pub fn limited_pool_to_deck_view(pool: &[LimitedCard]) -> Value {
    let mut sideboard = Map::new();
    for c in pool {
        let id = if c.id.is_empty() { next_deck_view_id() } else { c.id.clone() };
        sideboard.insert(id.clone(), c.simple_card_view(&id));
    }
    json!({
        "cards": {},
        "sideboard": Value::Object(sideboard),
    })
}

fn deck_array_to_view_map(entries: Option<&Value>) -> Value {
    let Some(val) = entries else {
        return Value::Object(Map::new());
    };
    if val.is_object() {
        return val.clone();
    }
    let Some(arr) = val.as_array() else {
        return Value::Object(Map::new());
    };
    let mut map = Map::new();
    for item in arr {
        let Some(name) = item
            .get("cardName")
            .and_then(Value::as_str)
            .or_else(|| item.get("name").and_then(Value::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let set_code = item
            .get("setCode")
            .and_then(Value::as_str)
            .or_else(|| item.get("expansionSetCode").and_then(Value::as_str))
            .unwrap_or("")
            .trim();
        let card_number = item.get("cardNumber").and_then(Value::as_str).unwrap_or("").trim();
        let qty =
            item.get("amount").or_else(|| item.get("quantity")).and_then(Value::as_u64).unwrap_or(1).clamp(1, 100);
        for _ in 0..qty {
            let id = next_deck_view_id();
            map.insert(
                id.clone(),
                json!({
                    "id": id,
                    "name": name,
                    "displayName": name,
                    "expansionSetCode": set_code,
                    "cardNumber": card_number,
                }),
            );
        }
    }
    Value::Object(map)
}

/// Converts raw `DeckCardLists` JSON (`cards`/`sideboard` arrays) into `DeckView` maps keyed by UUID.
pub fn deck_lists_to_deck_view(deck: &Value) -> Value {
    let mut out = Map::new();
    if let Some(name) = deck.get("name") {
        out.insert("name".into(), name.clone());
    }
    out.insert("cards".into(), deck_array_to_view_map(deck.get("cards")));
    out.insert("sideboard".into(), deck_array_to_view_map(deck.get("sideboard")));
    Value::Object(out)
}

/// Deterministic SplitMix64 PRNG so booster/cube/draft seeds are reproducible across runs.
#[derive(Clone, Debug)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed.wrapping_add(0x9E37_79B9_7F4A_7C15) }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }

    pub fn gen_range(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            return 0;
        }
        (self.next_u64() as usize) % bound
    }

    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.gen_range(i + 1);
            slice.swap(i, j);
        }
    }

    pub fn next_uuid(&mut self) -> String {
        let a = self.next_u64();
        let b = self.next_u64();
        format!(
            "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
            (a >> 32) as u32,
            (a >> 16) as u16,
            (a as u16) & 0x0fff,
            ((b >> 48) as u16 & 0x3fff) | 0x8000,
            b & 0xffff_ffff_ffff
        )
    }
}

/// Generates a single booster pack from a set's card pool using color-balanced rarity slots.
pub fn generate_booster(info: &BoosterSetInfo, pool: &[LimitedCard], rng: &mut SeededRng) -> Vec<LimitedCard> {
    let mut commons: Vec<&LimitedCard> = Vec::new();
    let mut uncommons: Vec<&LimitedCard> = Vec::new();
    let mut rares: Vec<&LimitedCard> = Vec::new();
    let mut mythics: Vec<&LimitedCard> = Vec::new();
    let mut lands: Vec<&LimitedCard> = Vec::new();
    for c in pool {
        match c.rarity.as_str() {
            "LAND" => lands.push(c),
            "COMMON" if is_basic_land_name(&c.name) => lands.push(c),
            "COMMON" => commons.push(c),
            "UNCOMMON" => uncommons.push(c),
            "RARE" => rares.push(c),
            "MYTHIC" => mythics.push(c),
            _ => commons.push(c),
        }
    }

    let mut used: HashSet<String> = HashSet::new();
    let mut pack: Vec<LimitedCard> = Vec::new();
    let pick_from = |src: &[&LimitedCard],
                     count: usize,
                     rng: &mut SeededRng,
                     used: &mut HashSet<String>,
                     pack: &mut Vec<LimitedCard>| {
        if src.is_empty() || count == 0 {
            return;
        }
        let mut idx: Vec<usize> = (0..src.len()).collect();
        rng.shuffle(&mut idx);
        let mut added = 0;
        for i in idx {
            if added >= count {
                break;
            }
            let card = src[i];
            if used.insert(card.name.clone()) {
                let mut copy = card.clone();
                copy.id = rng.next_uuid();
                pack.push(copy);
                added += 1;
            }
        }
    };

    // 1. Rare / Mythic slots (default 1:8 mythic ratio)
    for _ in 0..info.num_rare {
        let is_mythic = !mythics.is_empty() && info.ratio_mythic > 0.0 && rng.next_f64() * info.ratio_mythic <= 1.0;
        if is_mythic {
            pick_from(&mythics, 1, rng, &mut used, &mut pack);
        } else if !rares.is_empty() {
            pick_from(&rares, 1, rng, &mut used, &mut pack);
        } else {
            pick_from(&mythics, 1, rng, &mut used, &mut pack);
        }
    }

    // 2. Uncommon slots
    pick_from(&uncommons, info.num_uncommon, rng, &mut used, &mut pack);

    // 3. Color-balanced common slots: ensure at least 1 common of each WUBRG color when available
    let mut commons_left = info.num_common;
    if commons_left >= 5 && !commons.is_empty() {
        for bit in [1u8, 2, 4, 8, 16] {
            let matching: Vec<&LimitedCard> =
                commons.iter().copied().filter(|c| (c.colors & bit) != 0 && !used.contains(&c.name)).collect();
            if !matching.is_empty() {
                let choice = matching[rng.gen_range(matching.len())];
                used.insert(choice.name.clone());
                let mut copy = choice.clone();
                copy.id = rng.next_uuid();
                pack.push(copy);
                commons_left -= 1;
            }
        }
    }
    pick_from(&commons, commons_left, rng, &mut used, &mut pack);

    // 4. Basic land slot
    if info.num_land > 0 && !lands.is_empty() {
        for _ in 0..info.num_land {
            let choice = lands[rng.gen_range(lands.len())];
            let mut copy = choice.clone();
            copy.id = rng.next_uuid();
            pack.push(copy);
        }
    }

    // 5. Pad up to standard pack size if set has sparse rarity pools
    let target = (info.num_common + info.num_uncommon + info.num_rare + info.num_land).max(1);
    if pack.len() < target && !pool.is_empty() {
        pick_from(&pool.iter().collect::<Vec<_>>(), target - pack.len(), rng, &mut used, &mut pack);
    }
    pack
}

/// Generates non-overlapping Cube booster packs for `seats` players x `packs_per_seat` packs of `cards_per_pack`.
pub fn generate_cube_packs(
    cube_cards: &[LimitedCard],
    seats: usize,
    packs_per_seat: usize,
    cards_per_pack: usize,
    rng: &mut SeededRng,
) -> Vec<Vec<Vec<LimitedCard>>> {
    let mut shuffled: Vec<LimitedCard> = cube_cards.to_vec();
    rng.shuffle(&mut shuffled);
    let mut cursor = 0usize;
    let mut result = Vec::with_capacity(seats);
    for _ in 0..seats {
        let mut seat_packs = Vec::with_capacity(packs_per_seat);
        for _ in 0..packs_per_seat {
            let mut pack = Vec::with_capacity(cards_per_pack);
            for _ in 0..cards_per_pack {
                if shuffled.is_empty() {
                    break;
                }
                if cursor >= shuffled.len() {
                    rng.shuffle(&mut shuffled);
                    cursor = 0;
                }
                let mut c = shuffled[cursor].clone();
                c.id = rng.next_uuid();
                pack.push(c);
                cursor += 1;
            }
            seat_packs.push(pack);
        }
        result.push(seat_packs);
    }
    result
}

/// Generates a 40-card Jumpstart pool by combining 2 themed 20-card half-decks.
pub fn generate_jumpstart_pool(themes: &[Vec<LimitedCard>], rng: &mut SeededRng) -> Vec<LimitedCard> {
    if themes.is_empty() {
        return Vec::new();
    }
    let first = rng.gen_range(themes.len());
    let second = if themes.len() > 1 {
        let mut s = rng.gen_range(themes.len() - 1);
        if s >= first {
            s += 1;
        }
        s
    } else {
        first
    };
    let mut pool = Vec::new();
    for half in [&themes[first], &themes[second]] {
        for c in half {
            let mut copy = c.clone();
            copy.id = rng.next_uuid();
            pool.push(copy);
        }
    }
    pool
}

/// Scores a card for a draft bot / human pick coach given cards already drafted.
pub fn score_draft_pick(card: &LimitedCard, picked: &[LimitedCard]) -> f64 {
    let rarity_base = match card.rarity.as_str() {
        "MYTHIC" => 4.2,
        "RARE" => 3.6,
        "UNCOMMON" => 2.5,
        "COMMON" => 1.7,
        "LAND" => 0.4,
        _ => 1.5,
    };
    let creature_bonus = if card.is_creature { 0.45 } else { 0.0 };
    let curve_bonus = match card.mana_value {
        2 | 3 => 0.4,
        1 | 4 => 0.2,
        5 => 0.05,
        0 if card.is_land => -0.6,
        _ => -0.25,
    };

    // Color commitment: count color frequencies among already-picked non-land cards
    let mut color_counts = [0usize; 5];
    for p in picked {
        if p.is_land {
            continue;
        }
        for (bit_idx, count) in color_counts.iter_mut().enumerate() {
            if (p.colors & (1u8 << bit_idx)) != 0 {
                *count += 1;
            }
        }
    }
    let mut ranked: Vec<(usize, usize)> = color_counts.iter().copied().enumerate().collect();
    ranked.sort_by_key(|a| std::cmp::Reverse(a.1));
    let top_mask = if picked.len() >= 4 {
        let c1 = if ranked[0].1 > 0 { 1u8 << ranked[0].0 } else { 0 };
        let c2 = if ranked[1].1 > 0 { 1u8 << ranked[1].0 } else { 0 };
        c1 | c2
    } else {
        0
    };

    let color_bonus = if card.colors == 0 {
        // Colorless cards fit any deck
        0.35
    } else if top_mask == 0 {
        0.0
    } else if (card.colors & !top_mask) == 0 {
        // Strictly on-color with committed 2-color pair
        1.4
    } else if (card.colors & top_mask) != 0 {
        // Splashable
        0.2
    } else {
        // Off-color after commitment
        -1.2
    };

    rarity_base + creature_bonus + curve_bonus + color_bonus
}

/// Picks the highest-scoring card index from `pack` for a draft bot.
pub fn bot_pick_index(pack: &[LimitedCard], picked: &[LimitedCard]) -> usize {
    pack.iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| {
            score_draft_pick(a, picked).partial_cmp(&score_draft_pick(b, picked)).unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|(i, _)| i)
        .unwrap_or(0)
}

/// Result of auto-building a 40-card Limited deck from a Sealed or Draft pool.
#[derive(Clone, Debug)]
pub struct BuiltLimitedDeck {
    pub main: Vec<LimitedCard>,
    pub sideboard: Vec<LimitedCard>,
}

const BASIC_LANDS: [(u8, &str); 5] = [(1, "Plains"), (2, "Island"), (4, "Swamp"), (8, "Mountain"), (16, "Forest")];

pub fn is_basic_land_name(name: &str) -> bool {
    matches!(
        name,
        "Plains"
            | "Island"
            | "Swamp"
            | "Mountain"
            | "Forest"
            | "Wastes"
            | "Snow-Covered Plains"
            | "Snow-Covered Island"
            | "Snow-Covered Swamp"
            | "Snow-Covered Mountain"
            | "Snow-Covered Forest"
    )
}

/// Builds a 40-card Limited deck for a specific two-color pair `(a, b)` where indices are 0..5 for WUBRG.
pub fn build_pair_limited_deck(
    pool: &[LimitedCard],
    pair: (usize, usize),
    set_code: &str,
    rng: &mut SeededRng,
) -> BuiltLimitedDeck {
    let mask = (1u8 << pair.0) | (1u8 << pair.1);
    let mut candidates: Vec<(usize, f64)> = pool
        .iter()
        .enumerate()
        .filter(|(_, c)| !is_basic_land_name(&c.name) && !c.is_land && (c.colors == 0 || (c.colors & !mask) == 0))
        .map(|(i, c)| (i, score_draft_pick(c, &[])))
        .collect();
    candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let mut chosen_indices: HashSet<usize> = candidates.into_iter().take(23).map(|(i, _)| i).collect();
    if chosen_indices.len() < 23 {
        let mut extras: Vec<(usize, f64)> = pool
            .iter()
            .enumerate()
            .filter(|(i, c)| !chosen_indices.contains(i) && !is_basic_land_name(&c.name))
            .map(|(i, c)| (i, score_draft_pick(c, &[])))
            .collect();
        extras.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        for (i, _) in extras.into_iter().take(23 - chosen_indices.len()) {
            chosen_indices.insert(i);
        }
    }

    let mut main = Vec::new();
    let mut sideboard = Vec::new();
    let mut pip_weight = [0usize; 5];
    for (i, c) in pool.iter().enumerate() {
        if chosen_indices.contains(&i) {
            for (bit_idx, w) in pip_weight.iter_mut().enumerate() {
                if (c.colors & (1u8 << bit_idx)) != 0 {
                    *w += 1;
                }
            }
            main.push(c.clone());
        } else {
            sideboard.push(c.clone());
        }
    }

    let lands_needed = 40usize.saturating_sub(main.len());
    let total_w: usize = pip_weight.iter().sum();
    let mut land_counts: HashMap<&'static str, usize> = HashMap::new();
    if total_w == 0 {
        land_counts.insert(BASIC_LANDS[pair.0].1, lands_needed / 2);
        land_counts.insert(BASIC_LANDS[pair.1].1, lands_needed - lands_needed / 2);
    } else {
        let mut assigned = 0usize;
        let mut active_colors: Vec<(usize, usize)> =
            pip_weight.iter().copied().enumerate().filter(|(_, w)| *w > 0).collect();
        active_colors.sort_by_key(|a| std::cmp::Reverse(a.1));
        for &(ci, w) in &active_colors {
            let n = (lands_needed * w).checked_div(total_w).unwrap_or(0);
            *land_counts.entry(BASIC_LANDS[ci].1).or_default() += n;
            assigned += n;
        }
        let mut rem = lands_needed.saturating_sub(assigned);
        let mut idx = 0;
        while rem > 0 && !active_colors.is_empty() {
            let ci = active_colors[idx % active_colors.len()].0;
            *land_counts.entry(BASIC_LANDS[ci].1).or_default() += 1;
            rem -= 1;
            idx += 1;
        }
    }
    let land_set = if set_code.is_empty() { "FDN" } else { set_code };
    for (bit, name) in BASIC_LANDS {
        let count = land_counts.get(name).copied().unwrap_or(0);
        for _ in 0..count {
            main.push(LimitedCard {
                id: rng.next_uuid(),
                name: name.to_string(),
                set_code: land_set.to_string(),
                card_number: "1".into(),
                rarity: "LAND".into(),
                mana_value: 0,
                colors: bit,
                is_land: true,
                is_creature: false,
            });
        }
    }
    BuiltLimitedDeck { main, sideboard }
}

/// Returns the ranked two-color pairs `(pair_indices, label, score)` for a Limited pool.
pub fn rank_color_pairs(pool: &[LimitedCard]) -> Vec<((usize, usize), String, f64)> {
    const LETTERS: [char; 5] = ['W', 'U', 'B', 'R', 'G'];
    let nonbasics: Vec<&LimitedCard> = pool.iter().filter(|c| !is_basic_land_name(&c.name)).collect();
    let mut ranked = Vec::with_capacity(10);
    for (a, &la) in LETTERS.iter().enumerate() {
        for (b, &lb) in LETTERS.iter().enumerate().skip(a + 1) {
            let mask = (1u8 << a) | (1u8 << b);
            let mut scores: Vec<f64> = nonbasics
                .iter()
                .filter(|c| !c.is_land && (c.colors == 0 || (c.colors & !mask) == 0))
                .map(|c| score_draft_pick(c, &[]))
                .collect();
            scores.sort_by(|x, y| y.partial_cmp(x).unwrap_or(std::cmp::Ordering::Equal));
            let s: f64 = scores.into_iter().take(23).sum();
            let label = format!("{la}{lb}");
            ranked.push(((a, b), label, s));
        }
    }
    ranked.sort_by(|x, y| y.2.partial_cmp(&x.2).unwrap_or(std::cmp::Ordering::Equal));
    ranked
}

/// Builds a 40-card Limited deck (23 best playables in top 2 colors + 17 proportional basic lands).
pub fn auto_build_limited_deck(pool: &[LimitedCard], set_code: &str, rng: &mut SeededRng) -> BuiltLimitedDeck {
    let best_pair = rank_color_pairs(pool).first().map(|(pair, _, _)| *pair).unwrap_or((0, 1));
    build_pair_limited_deck(pool, best_pair, set_code, rng)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_set_pool() -> Vec<LimitedCard> {
        let mut out = Vec::new();
        for (idx, bit) in [1u8, 2, 4, 8, 16].iter().enumerate() {
            for k in 0..10 {
                out.push(LimitedCard {
                    id: String::new(),
                    name: format!("Common-{idx}-{k}"),
                    set_code: "TST".into(),
                    card_number: format!("{}", idx * 20 + k),
                    rarity: "COMMON".into(),
                    mana_value: (k % 5) as i32 + 1,
                    colors: *bit,
                    is_land: false,
                    is_creature: k % 2 == 0,
                });
            }
            for k in 0..4 {
                out.push(LimitedCard {
                    id: String::new(),
                    name: format!("Uncommon-{idx}-{k}"),
                    set_code: "TST".into(),
                    card_number: format!("{}", 100 + idx * 10 + k),
                    rarity: "UNCOMMON".into(),
                    mana_value: 3,
                    colors: *bit,
                    is_land: false,
                    is_creature: true,
                });
            }
            out.push(LimitedCard {
                id: String::new(),
                name: format!("Rare-{idx}"),
                set_code: "TST".into(),
                card_number: format!("{}", 200 + idx),
                rarity: "RARE".into(),
                mana_value: 4,
                colors: *bit,
                is_land: false,
                is_creature: true,
            });
            out.push(LimitedCard {
                id: String::new(),
                name: format!("Mythic-{idx}"),
                set_code: "TST".into(),
                card_number: format!("{}", 220 + idx),
                rarity: "MYTHIC".into(),
                mana_value: 5,
                colors: *bit,
                is_land: false,
                is_creature: true,
            });
        }
        for (bit, name) in BASIC_LANDS {
            out.push(LimitedCard {
                id: String::new(),
                name: name.into(),
                set_code: "TST".into(),
                card_number: "250".into(),
                rarity: "LAND".into(),
                mana_value: 0,
                colors: bit,
                is_land: true,
                is_creature: false,
            });
        }
        out
    }

    #[test]
    fn generates_color_balanced_15_card_booster_and_builds_40_card_deck() {
        let pool = sample_set_pool();
        let info = BoosterSetInfo { code: "TST".into(), name: "Test".into(), ..BoosterSetInfo::default() };
        let mut rng = SeededRng::new(42);
        let pack = generate_booster(&info, &pool, &mut rng);
        assert_eq!(pack.len(), 15);
        assert_eq!(pack.iter().filter(|c| c.rarity == "RARE" || c.rarity == "MYTHIC").count(), 1);
        assert_eq!(pack.iter().filter(|c| c.rarity == "UNCOMMON").count(), 3);
        assert_eq!(pack.iter().filter(|c| c.rarity == "COMMON").count(), 10);
        assert_eq!(pack.iter().filter(|c| c.rarity == "LAND").count(), 1);

        // Sealed pool (6 packs = 90 cards) -> auto-build 40-card deck
        let mut sealed = Vec::new();
        for _ in 0..6 {
            sealed.extend(generate_booster(&info, &pool, &mut rng));
        }
        let built = auto_build_limited_deck(&sealed, "TST", &mut rng);
        assert_eq!(built.main.len(), 40);
        assert!(built.main.iter().filter(|c| c.is_land).count() >= 15);
    }

    #[test]
    fn cube_packs_and_bot_color_commitment() {
        let pool = sample_set_pool();
        let mut rng = SeededRng::new(99);
        let cube = generate_cube_packs(&pool, 8, 3, 15, &mut rng);
        assert_eq!(cube.len(), 8);
        assert_eq!(cube[0].len(), 3);
        assert_eq!(cube[0][0].len(), 15);

        // After picking 5 white cards, bot prefers an on-color white uncommon over an off-color black uncommon
        let picked: Vec<LimitedCard> = (0..5)
            .map(|k| LimitedCard {
                id: format!("p{k}"),
                name: format!("W-{k}"),
                set_code: "TST".into(),
                card_number: "1".into(),
                rarity: "COMMON".into(),
                mana_value: 2,
                colors: 1,
                is_land: false,
                is_creature: true,
            })
            .collect();
        let pack = vec![
            LimitedCard {
                id: "off".into(),
                name: "Black Uncommon".into(),
                set_code: "TST".into(),
                card_number: "2".into(),
                rarity: "UNCOMMON".into(),
                mana_value: 3,
                colors: 4,
                is_land: false,
                is_creature: true,
            },
            LimitedCard {
                id: "on".into(),
                name: "White Uncommon".into(),
                set_code: "TST".into(),
                card_number: "3".into(),
                rarity: "UNCOMMON".into(),
                mana_value: 3,
                colors: 1,
                is_land: false,
                is_creature: true,
            },
        ];
        assert_eq!(bot_pick_index(&pack, &picked), 1);
    }

    #[test]
    fn deck_view_helpers_expand_quantities_with_unique_uuids() {
        let pool = vec![LimitedCard {
            id: "card-1".into(),
            name: "Shock".into(),
            set_code: "M21".into(),
            card_number: "159".into(),
            rarity: "COMMON".into(),
            mana_value: 1,
            colors: 8,
            is_land: false,
            is_creature: false,
        }];
        let pv = limited_pool_to_deck_view(&pool);
        assert_eq!(pv["sideboard"]["card-1"]["name"], "Shock");
        assert_eq!(pv["sideboard"]["card-1"]["expansionSetCode"], "M21");
        assert_eq!(pv["sideboard"]["card-1"]["cardNumber"], "159");
        assert_eq!(pv["cards"].as_object().unwrap().len(), 0);

        let raw = json!({
            "cards": [{"cardName": "Mountain", "setCode": "FDN", "cardNumber": "279", "amount": 2}],
            "sideboard": [{"cardName": "Abrade", "setCode": "FDN", "cardNumber": "188", "quantity": 1}]
        });
        let dv = deck_lists_to_deck_view(&raw);
        let cards_map = dv["cards"].as_object().unwrap();
        let sb_map = dv["sideboard"].as_object().unwrap();
        assert_eq!(cards_map.len(), 2);
        assert_eq!(sb_map.len(), 1);
        for (k, v) in cards_map {
            assert_eq!(v["id"], k.as_str());
            assert_eq!(v["name"], "Mountain");
            assert_eq!(v["expansionSetCode"], "FDN");
        }
    }
}
