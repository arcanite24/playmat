//! Ulamog, the Defiler: "When you cast this spell, target opponent exiles half their library, rounded up."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UlamogTheDefiler.UlamogTheDefilerTargetEffect", apply)];

/// Exiles the top half (rounded up) of the target opponent's library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let to_exile = game.player(opp).library.len().div_ceil(2);
    let cards: Vec<ObjId> = game.player(opp).library.iter().take(to_exile).copied().collect();
    for c in cards {
        game.move_to(c, Zone::Exile);
    }
    Some(())
}
