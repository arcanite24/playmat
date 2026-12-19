//! Life // Death (Death): "Return target creature card from your graveyard to the battlefield. You lose life equal to
//! its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LifeDeath.DeathEffect", apply)];

/// Returns the targeted creature card from the graveyard to the battlefield under the controller's control, then the
/// controller loses life equal to its mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    let you = cx.controller();
    let mv = game.obj(card).def.mana_value() as i32;
    if game.obj(card).zone == Zone::Graveyard {
        enter_battlefield(game, d, card, you, false);
        if d.stopped() {
            return None;
        }
    }
    lose_life_by(game, you, mv, Some(cx.source_id()), false);
    Some(())
}
