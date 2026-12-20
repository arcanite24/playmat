//! `PreventDamageToTargetMultiAmountEffect`: "Prevent the next N damage that would be dealt this turn to any
//! number of targets, divided as you choose." (Angel of Salvation, Embolden, Remedy, Pollen Remedy, Serra's Hymn).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PreventDamageToTargetMultiAmountEffect", apply)
    .args(&["one_of:Duration.EndOfTurn", "int", "bool", "bool", "amount"])];

/// Adds one prevention shield per still-legal target using the divided amount chosen in `target_amounts`.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let only_combat = cx.args.get(2).is_some_and(|a| a.trim() == "true");
    let chosen = cx.item.targets.first().cloned().unwrap_or_default();
    let legal = cx.legal.first().cloned().unwrap_or_default();
    let src = cx.source_id();
    for (t, &amt) in chosen.iter().zip(cx.item.target_amounts.iter()) {
        if amt <= 0 || !legal.contains(t) {
            continue;
        }
        let zcc = match t {
            Target::Obj(o) => game.obj(*o).zcc,
            Target::Player(_) => 0,
        };
        game.prevent_to_target.push((*t, zcc, amt, only_combat, src));
    }
    Some(())
}
