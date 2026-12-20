//! Pox: "Each player loses a third of their life, then discards a third of the cards in their hand, then sacrifices a
//! third of the creatures they control, then sacrifices a third of the lands they control. Round up each time."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Pox.PoxEffect", apply)];

/// Applies each step of Pox in turn order starting with the spell's controller, rounding up each third.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);

    // Each player loses a third of their life, rounded up.
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let life = game.player(p).life;
        if life > 0 {
            lose_life(game, p, (life as u32).div_ceil(3) as i32);
        }
    }

    // Then each player discards a third of the cards in their hand, rounded up.
    let mut to_discard: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        let n = hand.len().div_ceil(3);
        if n > 0 {
            let chosen = choose_cards(game, d, p, &hand, &hand, n, n, &rule)?;
            to_discard.push((p, chosen));
        }
    }
    for (p, cards) in to_discard {
        for c in cards {
            if game.obj(c).zone == Zone::Hand {
                discard_card(game, p, c);
            }
        }
    }

    // Then each player sacrifices a third of the creatures they control, rounded up.
    let mut creatures_to_sac: Vec<ObjId> = Vec::new();
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| game.obj(*id).controller == p && game.has_type(*id, CardType::Creature))
            .collect();
        let n = creatures.len().div_ceil(3);
        if n > 0 {
            let chosen = choose_cards(game, d, p, &creatures, &creatures, n, n, &rule)?;
            creatures_to_sac.extend(chosen);
        }
    }
    for id in creatures_to_sac {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
        }
    }

    // Then each player sacrifices a third of the lands they control, rounded up.
    let mut lands_to_sac: Vec<ObjId> = Vec::new();
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let lands: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|id| game.obj(*id).controller == p && game.has_type(*id, CardType::Land))
            .collect();
        let n = lands.len().div_ceil(3);
        if n > 0 {
            let chosen = choose_cards(game, d, p, &lands, &lands, n, n, &rule)?;
            lands_to_sac.extend(chosen);
        }
    }
    for id in lands_to_sac {
        if game.obj(id).zone == Zone::Battlefield {
            sacrifice(game, id);
        }
    }

    Some(())
}
