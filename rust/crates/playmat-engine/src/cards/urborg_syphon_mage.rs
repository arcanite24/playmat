//! Urborg Syphon-Mage: "{2}{B}, {T}, Discard a card: Each other player loses 2 life. You gain life equal to the life
//! lost this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UrborgSyphonMage.UrborgSyphonMageEffect", apply)];

/// Makes each other player lose 2 life and gains life for the controller equal to the total life lost.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut total = 0i32;
    for k in 0..seats {
        let p = (you + k) % seats;
        if p == you || game.player(p).lost {
            continue;
        }
        let before = game.player(p).life;
        lose_life_by(game, p, 2, Some(cx.source_id()), false);
        total += (before - game.player(p).life).max(0);
    }
    if total > 0 {
        gain_life(game, you, total);
    }
    Some(())
}
