//! Gerrymandering: "Exile all lands. Give each player a number of those cards chosen at random equal to the number of
//! those cards the player controlled. Each player returns those cards to the battlefield under their control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Gerrymandering.GerrymanderingEffect", apply)];

/// Exiles all phased-in lands, counts how many non-token cards each player controlled among them, then randomly deals
/// that many of the exiled cards back to the battlefield under each player's control.
fn apply(game: &mut Game, d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let to_exile: Vec<(ObjId, Seat)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Land) && !game.obj(p).phased_out)
        .map(|p| (p, game.obj(p).controller))
        .collect();
    if to_exile.is_empty() {
        return Some(());
    }
    for &(p, _) in &to_exile {
        if game.obj(p).zone == Zone::Battlefield {
            game.move_to(p, Zone::Exile);
        }
    }
    let mut exiled = Vec::new();
    let mut counts = vec![0usize; game.seats()];
    for (p, ctrl) in to_exile {
        let o = game.obj(p);
        if !o.token && o.zone == Zone::Exile {
            exiled.push(p);
            counts[ctrl] += 1;
        }
    }
    for (seat, count) in counts.into_iter().enumerate() {
        if exiled.is_empty() {
            break;
        }
        for _ in 0..count {
            if exiled.is_empty() {
                break;
            }
            let idx = if exiled.len() > 1 {
                game.rng.next_int_bound(exiled.len() as i32) as usize
            } else {
                0
            };
            let card = exiled.remove(idx);
            enter_battlefield(game, d, card, seat, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
