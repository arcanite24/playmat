//! Primal Order: "At the beginning of each player's upkeep, Primal Order deals damage to that player equal to the
//! number of nonbasic lands they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PrimalOrder.PrimalOrderDamageTargetEffect", apply)];

/// Deals damage to the upkeep player equal to the number of nonbasic lands they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let player = cx.player(0).or(game.active)?;
    let n = game
        .battlefield
        .iter()
        .filter(|&&id| {
            game.obj(id).controller == player
                && game.has_type(id, CardType::Land)
                && !game.has_supertype(id, "BASIC")
        })
        .count() as i32;
    if n > 0 {
        deal_damage(game, cx.source_id(), Target::Player(player), n, false);
    }
    Some(())
}
