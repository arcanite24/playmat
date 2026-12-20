//! Feudkiller's Verdict: "You gain 10 life. Then if you have more life than an opponent, create a 5/5 white Giant
//! Warrior creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FeudkillersVerdict.FeudkillersVerdictEffect", apply).tokens(&["GiantWarriorToken"])];

/// Controller gains 10 life, then creates a 5/5 white Giant Warrior token if they have more life than an opponent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    gain_life(game, controller, 10);
    let my_life = game.player(controller).life;
    let more_life = game.opponents_of(controller).iter().any(|&opp| my_life > game.player(opp).life);
    if more_life {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, 1);
        }
    }
    Some(())
}
