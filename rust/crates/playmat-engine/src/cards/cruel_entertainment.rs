//! Cruel Entertainment: "Choose target player and another target player. The first player controls the second
//! player during the second player's next turn, and the second player controls the first player during the first
//! player's next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CruelEntertainment.CruelEntertainmentEffect", control_next_turns)];

fn control_next_turns(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (Some(first), Some(second)) = (cx.player(0), cx.player(1)) else { return Some(()) };
    game.control_next_turn.push((second, first));
    game.control_next_turn.push((first, second));
    Some(())
}
