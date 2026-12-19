//! Black Panther, Wakandan King: "Mine Vibranium - {3}: Move all +1/+1 counters from target land you control onto
//! target creature. If one or more +1/+1 counters are moved this way, you gain that much life and draw a card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BlackPantherWakandanKing.BlackPantherWakandanKingEffect", apply)];

/// Removes all +1/+1 counters from the targeted land, puts them on the targeted creature, then gains that much life
/// and draws a card if at least one counter was moved.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(land) = cx.obj(0) else { return Some(()) };
    let Some(creature) = cx.obj(1) else { return Some(()) };
    if game.obj(land).zone != Zone::Battlefield || game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let n = game.obj(land).counter("+1/+1");
    if n > 0 {
        let ob = game.obj_mut(land);
        ob.add_counters("+1/+1", -n);
        ob.counters.retain(|(_, k)| *k > 0);
        put_counters(game, creature, "+1/+1", n, you);
        gain_life(game, you, n);
        draw(game, you, 1);
    }
    Some(())
}
