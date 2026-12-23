//! Batwing Brume: "Each player loses 1 life for each attacking creature they control if {B} was spent to cast this
//! spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BatwingBrume.BatwingBrumeEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    for seat in 0..game.seats() {
        let count = game
            .battlefield
            .iter()
            .filter(|&&id| {
                let o = game.obj(id);
                o.controller == seat && o.attacking.is_some() && game.has_type(id, CardType::Creature)
            })
            .count() as i32;
        if count > 0 {
            lose_life(game, seat, count);
        }
    }
    Some(())
}
