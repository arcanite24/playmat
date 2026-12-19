//! Make an Example: "Each opponent separates the creatures they control into two piles. For each opponent, you choose
//! one of their piles. Each opponent sacrifices the creatures in their chosen pile."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MakeAnExample.MakeAnExampleEffect", apply)];

/// Each opponent splits their creatures into two piles, the controller chooses a pile for each opponent, and all
/// creatures in the chosen piles are then sacrificed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let opps: Vec<Seat> = (1..seats).map(|k| (you + k) % seats).filter(|&p| !game.player(p).lost).collect();
    let rule = item_rule(game, cx.item);
    let mut to_sacrifice: Vec<ObjId> = Vec::new();
    for opp in opps {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| !game.obj(p).phased_out && game.obj(p).controller == opp && game.has_type(p, CardType::Creature))
            .collect();
        let pile1 = choose_cards(game, d, opp, &creatures, &creatures, 0, usize::MAX, &rule)?;
        let pile2: Vec<ObjId> = creatures.into_iter().filter(|id| !pile1.contains(id)).collect();
        let msg = format!("Choose a pile for {} to sacrifice", log::player(opp));
        if choose_use(game, d, you, &msg)? {
            to_sacrifice.extend(pile1);
        } else {
            to_sacrifice.extend(pile2);
        }
    }
    for p in to_sacrifice {
        if game.obj(p).zone == Zone::Battlefield {
            sacrifice(game, p);
        }
    }
    Some(())
}
