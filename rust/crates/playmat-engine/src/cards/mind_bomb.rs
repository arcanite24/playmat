//! Mind Bomb: "Each player may discard up to three cards. Mind Bomb deals damage to each player equal to 3 minus the
//! number of cards they discarded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MindBomb.MindBombEffect", apply)];

/// In turn order starting with the controller, each player chooses up to three cards to discard; all chosen cards
/// are discarded together, then Mind Bomb deals 3 minus that count damage to each player.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let seats: Vec<Seat> = (0..game.seats())
        .map(|k| (you + k) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();
    let mut per_player: Vec<(Seat, Vec<ObjId>)> = Vec::with_capacity(seats.len());
    let rule = item_rule(game, cx.item);
    for &p in &seats {
        let hand = game.player(p).hand.clone();
        let chosen = if hand.is_empty() {
            Vec::new()
        } else {
            choose_cards(game, d, p, &hand, &hand, 0, 3, &rule)?
        };
        per_player.push((p, chosen));
    }
    let mut counts: Vec<(Seat, usize)> = Vec::with_capacity(per_player.len());
    let mut any_discarded = false;
    for (p, chosen) in per_player {
        let mut discarded = 0usize;
        for c in chosen {
            if game.obj(c).zone == Zone::Hand {
                discard_card(game, p, c);
                discarded += 1;
                any_discarded = true;
            }
        }
        counts.push((p, discarded));
    }
    if any_discarded {
        game.discarded_cards();
    }
    for (p, discarded) in counts {
        let dmg = 3i32.saturating_sub(discarded as i32);
        if dmg > 0 && !game.player(p).lost {
            deal_damage(game, src, Target::Player(p), dmg, false);
        }
    }
    Some(())
}
