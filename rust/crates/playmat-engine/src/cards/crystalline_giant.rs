//! Crystalline Giant: "At the beginning of combat on your turn, choose a kind of counter at random that Crystalline
//! Giant doesn't have on it from among flying, first strike, deathtouch, hexproof, lifelink, menace, reach, trample,
//! vigilance, or +1/+1. Put a counter of that kind on Crystalline Giant."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrystallineGiant.CrystallineGiantEffect", apply)];

// EnumSet<CounterType> iterates in CounterType.java enum declaration order.
const COUNTERS: &[&str] = &[
    "deathtouch",
    "first strike",
    "flying",
    "hexproof",
    "lifelink",
    "menace",
    "+1/+1",
    "reach",
    "trample",
    "vigilance",
];

/// Choose one of the ten counter kinds not currently on the source at random and put one of that kind on it
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let me = cx.source_id();
    let missing: Vec<&str> = COUNTERS.iter().copied().filter(|name| game.obj(me).counter(name) == 0).collect();
    if missing.is_empty() {
        return Some(());
    }
    let i = if missing.len() < 2 { 0 } else { game.rng.next_int_bound(missing.len() as i32) as usize };
    add_counters_by(game, me, missing[i], 1, Some(cx.controller()));
    Some(())
}
