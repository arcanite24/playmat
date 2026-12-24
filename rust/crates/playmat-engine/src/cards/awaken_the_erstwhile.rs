//! Awaken the Erstwhile: "Each player discards all the cards in their hand, then creates that many 2/2 black Zombie
//! creature tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AwakenTheErstwhile.AwakenTheErstwhileEffect", apply).tokens(&["ZombieToken"])];

/// In turn order from the controller, each player discards their hand (recording their hand size before
/// discarding), then each creates that many 2/2 black Zombie creature tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let mut counts: Vec<(Seat, i32)> = Vec::new();
    for i in 0..n {
        let p = (you + i) % n;
        if game.player(p).lost {
            continue;
        }
        let hand_size = game.player(p).hand.len() as i32;
        if hand_size > 0 {
            let _ = discard(game, d, p, hand_size);
            if d.stopped() {
                return None;
            }
            counts.push((p, hand_size));
        }
    }
    for (p, count) in counts {
        if count > 0 && !game.player(p).lost {
            let e = EffectDef::CreateTokenEffect {
                token: cx.tokens[0].clone(),
                amount: Amount::Fixed(count),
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
            cx.run_as(game, d, &[e], p);
        }
    }
    Some(())
}
