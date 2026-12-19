//! Novijen, Heart of Progress: "{G}{U}, {T}: Put a +1/+1 counter on each creature that entered this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NovijenHeartOfProgress.NovijenHeartOfProgressEffect", apply)];

/// Puts a +1/+1 counter on every creature on the battlefield that entered this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let turn = game.turn;
    let entered: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Creature) && game.obj(id).entered_turn == turn)
        .collect();
    for id in entered {
        if game.obj(id).zone == Zone::Battlefield {
            add_counters_by(game, id, "+1/+1", 1, Some(you));
        }
    }
    Some(())
}
