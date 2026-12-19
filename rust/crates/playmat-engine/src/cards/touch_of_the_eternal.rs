//! Touch of the Eternal: "At the beginning of your upkeep, count the number of permanents you control. Your life
//! total becomes that number."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TouchOfTheEternal.TouchOfTheEternalEffect", apply)];

/// Counts permanents the controller controls and sets their life total to that number.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let new_life = game
        .battlefield
        .iter()
        .filter(|&&id| !game.obj(id).phased_out && game.obj(id).controller == you)
        .count() as i32;
    let old_life = game.player(you).life;
    if new_life > old_life {
        gain_life(game, you, new_life - old_life);
    } else if old_life > new_life {
        lose_life_by(game, you, old_life - new_life, Some(cx.source_id()), false);
    }
    Some(())
}
