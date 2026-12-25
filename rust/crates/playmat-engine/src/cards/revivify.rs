//! Revivify: "Roll a d20 and add the number of creature cards in your graveyard that were put there from the
//! battlefield this turn. 1-14 | Return all creature cards in your graveyard that were put there from the battlefield
//! this turn to your hand. 15+ | Return those cards from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Revivify.RevivifyEffect", apply).args(&["bool"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let to_hand = cx.args.first().is_some_and(|a| a.trim() == "true");
    let grave = game.player(you).graveyard.clone();
    let cards: Vec<ObjId> = grave
        .into_iter()
        .filter(|&c| {
            let zcc = game.obj(c).zcc;
            game.obj(c).def.types.contains(&CardType::Creature)
                && game.watch.to_graveyard.iter().any(|&(id, z, from_bf)| id == c && z == zcc && from_bf)
        })
        .collect();
    if to_hand {
        for c in cards {
            game.move_to(c, Zone::Hand);
        }
    } else {
        for c in cards {
            put_onto_battlefield(game, d, c, you);
        }
    }
    Some(())
}
