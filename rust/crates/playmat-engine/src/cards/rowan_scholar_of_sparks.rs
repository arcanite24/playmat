//! Rowan, Scholar of Sparks // Will, Scholar of Frost:
//! Rowan +1: "deals 1 damage to each opponent. If you've drawn three or more cards this turn, she deals 3 damage to
//! each opponent instead."
//! Will -7: "Exile up to five target permanents. For each permanent exiled this way, its controller creates a 4/4 blue
//! and red Elemental creature token."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("RowanScholarOfSparks.RowanScholarOfSparksCondition", drawn_three_or_more),
    Handler::effect("RowanScholarOfSparks.WillScholarOfFrostEffect", will_exile_and_tokens)
        .tokens(&["Elemental44Token"]),
];

/// `CardsAmountDrawnThisTurnWatcher`: whether the controller has drawn three or more cards this turn.
fn drawn_three_or_more(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).drawn >= 3
}

/// Exiles up to five targeted permanents, then has each exiled permanent's former controller create a 4/4 blue and red
/// Elemental creature token for each permanent of theirs exiled this way.
fn will_exile_and_tokens(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let gone: Vec<(ObjId, Seat)> = cx
        .objs(0)
        .into_iter()
        .filter(|&o| game.obj(o).zone == Zone::Battlefield)
        .map(|o| (o, game.obj(o).controller))
        .collect();
    if gone.is_empty() {
        return Some(());
    }
    let mut counts = vec![0i32; game.seats()];
    for (o, ctrl) in gone {
        game.move_to(o, Zone::Exile);
        if game.obj(o).zone == Zone::Exile {
            counts[ctrl] += 1;
        }
    }
    for (seat, n) in counts.into_iter().enumerate() {
        if n > 0 {
            let eff = EffectDef::CreateTokenEffect {
                token: token.clone(),
                amount: Amount::Fixed(n),
                tapped_and_attacking: false,
                tapped: false,
                attacking: false,
                sacrifice_at_end_of_combat: false,
                sacrifice_at_next_end_step: false,
                haste_until_end_of_turn: false,
                also: None,
                additional_tokens: Vec::new(),
                attach_source: None,
            };
            cx.run_as(game, d, &[eff], seat);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
