//! Hex Parasite: "{X}{B/P}: Remove up to X counters from target permanent. For each counter removed this way,
//! Hex Parasite gets +1/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HexParasite.HexParasiteEffect", apply)];

/// Removes up to X counters chosen via `multi_amount` from the targeted permanent, then gives this permanent +1/+0
/// until end of turn for each counter removed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let x = cx.item.x;
    if game.obj(target).zone != Zone::Battlefield || x < 1 {
        return Some(());
    }
    let names = java_hash_order(
        game.obj(target).counters.iter().filter(|(_, n)| *n > 0).map(|(c, _)| c.clone()).collect(),
    );
    let n = names.len();
    if n == 0 {
        return Some(());
    }
    let values = multi_amount_labeled(
        game,
        d,
        cx.controller(),
        vec![0; n],
        vec![(0, x); n],
        (0, x),
        names.clone(),
        "Choose counters",
        "Remove counters",
    )?;
    let mut removed = 0i32;
    for (name, v) in names.iter().zip(values) {
        let o = game.obj_mut(target);
        if let Some(c) = o.counters.iter_mut().find(|(c, _)| c == name) {
            let take = v.min(c.1).max(0);
            c.1 -= take;
            removed += take;
        }
    }
    if removed < 1 {
        return Some(());
    }
    let boost = EffectDef::BoostSourceEffect {
        power: crate::card::Amount::Fixed(removed),
        toughness: crate::card::Amount::Fixed(0),
        duration: crate::card::Duration::EndOfTurn,
    };
    cx.run(game, d, &[boost]);
    Some(())
}
