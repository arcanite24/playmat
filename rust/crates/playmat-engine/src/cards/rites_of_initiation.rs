//! Rites of Initiation: "Discard any number of cards at random. Creatures you control get +1/+0 until end of turn for
//! each card discarded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RitesOfInitiation.RitesOfInitiationEffect", apply)];

/// Asks how many cards to discard at random, discards that many, and gives creatures you control +N/+0 until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let max = game.player(you).hand.len() as i32;
    let num_to_discard = if max == 0 {
        0
    } else {
        loop {
            match ask(game, d, you, &Query::Amount { min: 0, max }) {
                Answer::Int(k) if (0..=max).contains(&k) => break k,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    discard_at_random(game, you, num_to_discard);
    if num_to_discard > 0 {
        for id in game.battlefield.iter().copied().collect::<Vec<_>>() {
            if !game.obj(id).phased_out && game.obj(id).controller == you && game.has_type(id, CardType::Creature) {
                boost(game, id, num_to_discard, 0, Duration::EndOfTurn);
            }
        }
    }
    Some(())
}
