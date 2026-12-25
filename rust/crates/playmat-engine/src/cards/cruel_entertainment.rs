//! Cruel Entertainment: "Choose target player and another target player. The first player controls the second
//! player during the second player's next turn, and the second player controls the first player during the first
//! player's next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CruelEntertainment.CruelEntertainmentEffect", control_next_turns)];

fn control_next_turns(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let players: Vec<Seat> = cx
        .legal
        .first()
        .map(|ts| ts.iter().filter_map(|t| if let Target::Player(p) = *t { Some(p) } else { None }).collect())
        .unwrap_or_default();
    let (Some(&first), Some(second)) = (players.first(), players.get(1).copied().or_else(|| cx.player(1))) else {
        return Some(());
    };
    game.control_next_turn.push((first, second));
    game.control_next_turn.push((second, first));
    Some(())
}
