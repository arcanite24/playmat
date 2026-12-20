//! Invincible Hymn: "Count the number of cards in your library. Your life total becomes that number."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InvincibleHymn.InvincibleHymnEffect", apply)];

/// Sets the controller's life total to the number of cards in their library by gaining or losing the difference.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let new_life = game.player(you).library.len() as i32;
    let old_life = game.player(you).life;
    if new_life > old_life {
        gain_life(game, you, new_life - old_life);
    } else if old_life > new_life {
        lose_life_by(game, you, old_life - new_life, Some(cx.source_id()), false);
    }
    Some(())
}
