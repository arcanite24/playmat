//! Shadrix Silverquill: "Flying, double strike. At the beginning of combat on your turn, you may choose two. Each
//! mode must target a different player.
//! - Target player creates a 2/1 white and black Inkling creature token with flying.
//! - Target player draws a card and loses 1 life.
//! - Target player puts a +1/+1 counter on each creature they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShadrixSilverquill.ShadrixSilverquillEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.obj(id).controller == player && game.has_type(id, CardType::Creature))
        .collect();
    for id in creatures {
        put_counters(game, id, "+1/+1", 1, player);
    }
    Some(())
}
