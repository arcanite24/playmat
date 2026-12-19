//! Netherborn Phalanx: "When Netherborn Phalanx enters, each opponent loses 1 life for each creature they control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NetherbornPhalanx.NetherbornPhalanxEffect", apply)];

/// Causes each opponent to lose 1 life for each active creature they control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    for opp in game.opponents_of(you) {
        let count = game
            .battlefield
            .iter()
            .filter(|&&o| {
                let obj = game.obj(o);
                obj.controller == opp && !obj.phased_out && game.has_type(o, CardType::Creature)
            })
            .count() as i32;
        if count > 0 {
            lose_life_by(game, opp, count, Some(src), false);
        }
    }
    Some(())
}
