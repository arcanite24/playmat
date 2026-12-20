//! Kratos, God of War: "At the beginning of each player's end step, Kratos deals damage to that player equal to the
//! number of creatures that player controls that didn't attack this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KratosGodOfWar.KratosGodOfWarEffect", apply)];

/// Deals damage to the active player equal to the number of creatures they control that did not attack this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(seat) = cx.player(0).or(game.active) else {
        return Some(());
    };
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let o = game.obj(p);
            o.controller == seat
                && game.has_type(p, CardType::Creature)
                && !game.attacked_this_turn.contains(&(p, o.zcc))
        })
        .count() as i32;
    if count > 0 {
        deal_damage(game, cx.source_id(), Target::Player(seat), count, false);
    }
    Some(())
}
