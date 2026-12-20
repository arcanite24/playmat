//! Dredge the Mire: "Each opponent chooses a creature card in their graveyard. Put those cards onto the battlefield
//! under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DredgeTheMire.DredgeTheMireEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let opps = game.opponents_of(controller);
    let mut cards: Vec<ObjId> = Vec::new();
    for opp in opps {
        let gy = game.player(opp).graveyard.clone();
        let creatures: Vec<ObjId> = gy.iter().copied().filter(|c| game.obj(*c).is(CardType::Creature)).collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, opp, &gy, &creatures, 1, 1, "")?;
        if let Some(&c) = chosen.first() {
            cards.push(c);
        }
    }
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, c, controller);
        }
    }
    Some(())
}
