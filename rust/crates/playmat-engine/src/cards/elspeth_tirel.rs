//! Elspeth Tirel: "+2: You gain 1 life for each creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElspethTirel.ElspethTirelFirstEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let amount = game
        .battlefield
        .iter()
        .filter(|p| {
            game.obj(**p).controller == controller && !game.obj(**p).phased_out && game.has_type(**p, CardType::Creature)
        })
        .count() as i32;
    if amount > 0 {
        gain_life(game, controller, amount);
    }
    Some(())
}
