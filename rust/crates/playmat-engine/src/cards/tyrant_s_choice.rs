//! Tyrant's Choice: "Will of the council -- Starting with you, each player votes for death or torture. If death gets
//! more votes, each opponent sacrifices a creature. If torture gets more votes or the vote is tied, each opponent
//! loses 4 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TyrantsChoice.TyrantsChoiceEffect", apply)];

/// Starting with the controller, each player votes for death or torture. If death wins, each opponent sacrifices a
/// creature; otherwise each opponent loses 4 life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut death_count = 0usize;
    let mut torture_count = 0usize;
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let vote_death =
            choose_use(game, d, p, "Vote for death (sacrifice a creature) or torture (lose 4 life)?")?;
        if vote_death {
            death_count += 1;
            log::inform(game, format!("{} voted for Death (sacrifice a creature)", log::player(p)));
        } else {
            torture_count += 1;
            log::inform(game, format!("{} voted for Torture (lose 4 life)", log::player(p)));
        }
    }
    let rule = item_rule(game, cx.item);
    if death_count > torture_count {
        let mut to_sac: Vec<ObjId> = Vec::new();
        for k in 0..seats {
            let p = (you + k) % seats;
            if p == you || game.player(p).lost {
                continue;
            }
            let creatures: Vec<ObjId> = game
                .battlefield
                .iter()
                .copied()
                .filter(|&o| game.obj(o).controller == p && game.has_type(o, CardType::Creature))
                .collect();
            if creatures.is_empty() {
                continue;
            }
            let chosen = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?;
            if let Some(&c) = chosen.first() {
                to_sac.push(c);
            }
        }
        for c in to_sac {
            if game.obj(c).zone == Zone::Battlefield {
                sacrifice(game, c);
            }
        }
    } else {
        for k in 0..seats {
            let p = (you + k) % seats;
            if p == you || game.player(p).lost {
                continue;
            }
            lose_life(game, p, 4);
        }
    }
    Some(())
}
