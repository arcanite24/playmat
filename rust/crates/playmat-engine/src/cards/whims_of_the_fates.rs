//! Whims of the Fates: "Starting with you, each player separates all permanents they control into three piles.
//! Then each player chooses one of their piles at random and sacrifices those permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WhimsOfTheFates.WhimsOfTheFateEffect", apply)];

/// Starting with the controller, each player separates all active permanents they control into three piles
/// (choosing pile 1, then pile 2 from the rest, with everything remaining placed into pile 3). Then each player
/// sacrifices all permanents in one of their piles chosen at random.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut order: Vec<(Seat, [Vec<ObjId>; 3])> = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let all: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == p && !game.obj(o).phased_out)
            .collect();
        game.set_card_prompt("Select the permanents for the first pile", &all);
        let pile1 = choose_cards(game, d, p, &all, &all, 0, all.len(), "the permanents for the first pile");
        game.card_prompt = None;
        let pile1 = pile1?;

        let rest1: Vec<ObjId> = all.iter().copied().filter(|id| !pile1.contains(id)).collect();
        game.set_card_prompt("Select the permanents for the second pile", &rest1);
        let pile2 = choose_cards(game, d, p, &rest1, &rest1, 0, rest1.len(), "the permanents for the second pile");
        game.card_prompt = None;
        let pile2 = pile2?;

        let pile3: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| {
                game.obj(o).controller == p
                    && !game.obj(o).phased_out
                    && !pile1.contains(&o)
                    && !pile2.contains(&o)
            })
            .collect();

        if log::kept(game) {
            for (idx, pile) in [&pile1, &pile2, &pile3].iter().enumerate() {
                let mut msg = format!("{} pile {}: ", log::player(p), idx + 1);
                if pile.is_empty() {
                    msg.push_str(" (empty)");
                } else {
                    for &perm_id in *pile {
                        if game.obj(perm_id).zone == Zone::Battlefield {
                            msg.push_str(game.obj(perm_id).name());
                            msg.push(' ');
                        }
                    }
                }
                log::inform(game, msg);
            }
        }
        order.push((p, [pile1, pile2, pile3]));
    }

    for (p, piles) in order {
        let sacrifice_pile = game.rng.next_int_bound(3) as usize;
        if log::kept(game) {
            log::inform(game, format!("{} sacrifices pile number {}", log::player(p), sacrifice_pile + 1));
        }
        for id in &piles[sacrifice_pile] {
            if game.obj(*id).zone == Zone::Battlefield {
                sacrifice(game, *id);
            }
        }
    }
    Some(())
}
