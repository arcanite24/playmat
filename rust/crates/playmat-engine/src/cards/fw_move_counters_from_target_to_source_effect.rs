//! `MoveCountersFromTargetToSourceEffect([counterType[, amount]])`:
//! "move N counter(s) of type from target onto {this}" (Arcbound Fiend, Cytoplast Root-Kin).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MoveCountersFromTargetToSourceEffect", apply).args(&["counter_type", "int"])];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let name = cx.args.first().map_or("+1/+1", |a| a.as_str());
    let amount = cx.arg_int(1).unwrap_or(1);
    if amount <= 0 || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let Some(from) = cx.obj(0) else { return Some(()) };
    if from == src || game.obj(from).zone != Zone::Battlefield || game.obj(from).counter(name) < amount {
        return Some(());
    }
    if add_counters_by(game, src, name, amount, Some(cx.controller())) <= 0 {
        return Some(());
    }
    let o = game.obj_mut(from);
    o.add_counters(name, -amount);
    o.counters.retain(|(_, k)| *k > 0);
    Some(())
}
