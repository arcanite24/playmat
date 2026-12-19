//! Surrounded by Orcs: "Amass Orcs 3, then target player mills X cards, where X is the amassed Army's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SurroundedByOrcs.SurroundedByOrcsEffect", apply)
    .effects(&["new AmassEffect(3, SubType.ORC)"])];

/// Amasses Orcs 3, then has the target player mill cards equal to the amassed Army's power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(army) = super::widespread_brutality::amass(game, d, cx, 3)? else {
        return Some(());
    };
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let amount = game.power_toughness(army).0.max(0) as usize;
    let top: Vec<ObjId> = game.player(target_player).library.iter().take(amount).copied().collect();
    if !top.is_empty() {
        note(game, EventKind::Milled, Some(target_player), None, None, top.len() as i32);
    }
    for c in top {
        game.move_to(c, Zone::Graveyard);
    }
    Some(())
}
