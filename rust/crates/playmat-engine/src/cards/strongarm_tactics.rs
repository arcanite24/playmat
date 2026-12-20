//! Strongarm Tactics: "Each player discards a card. Then each player who didn't discard a creature card this way
//! loses 4 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StrongarmTactics.StrongarmTacticsEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    let seats = game.seats();
    let mut choices: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        let chosen = if hand.is_empty() {
            Vec::new()
        } else {
            choose_cards(game, d, p, &hand, &hand, 1, 1, &rule)?
        };
        choices.push((p, chosen));
    }
    let mut no_creature: Vec<Seat> = Vec::new();
    let mut any_discarded = false;
    for (p, cards) in choices {
        let mut discarded_creature = false;
        for c in cards {
            if game.has_type(c, CardType::Creature) {
                discarded_creature = true;
            }
            discard_card(game, p, c);
            any_discarded = true;
        }
        if !discarded_creature {
            no_creature.push(p);
        }
    }
    if any_discarded {
        game.discarded_cards();
    }
    for p in no_creature {
        lose_life(game, p, 4);
    }
    Some(())
}
