//! Radiant Epicure: "Converge - When Radiant Epicure enters, each opponent loses X life and you gain X life, where X
//! is the number of colors of mana spent to cast this spell."
//! Note: XMage Java applies DamagePlayersEffect(xValue, TargetController.OPPONENT) followed by gainLife(xValue).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RadiantEpicure.RadiantEpicureEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = game.obj(cx.source_id()).spent_colors.iter().filter(|n| **n > 0).count() as i32;
    if x > 0 {
        for p in 0..game.seats() {
            if p != you {
                deal_damage(game, cx.source_id(), Target::Player(p), x, false);
            }
        }
        gain_life(game, you, x);
    }
    Some(())
}
