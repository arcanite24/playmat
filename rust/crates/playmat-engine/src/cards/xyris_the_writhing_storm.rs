//! Xyris, the Writhing Storm: "Whenever Xyris, the Writhing Storm deals combat damage to a player, you and that
//! player each draw that many cards." (`XyrisTheWrithingStormCombatDamageEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "XyrisTheWrithingStorm.XyrisTheWrithingStormCombatDamageEffect",
    apply,
)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(damaged) = cx.player(0) else { return Some(()) };
    let amount = cx.item.x.max(0) as usize;
    if amount == 0 {
        return Some(());
    }
    dredge_or_draw(game, d, cx.controller(), amount);
    if d.stopped() {
        return None;
    }
    dredge_or_draw(game, d, damaged, amount);
    if d.stopped() {
        return None;
    }
    Some(())
}
