//! Iwamori of the Open Fist: "Trample. When Iwamori of the Open Fist enters, each opponent may put a legendary
//! creature card from their hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("IwamoriOfTheOpenFist.IwamoriOfTheOpenFistEffect", apply)];

/// Each opponent in turn order may choose a legendary creature card from their hand; all chosen cards are then put
/// onto the battlefield under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let opponents = game.opponents_of(you);
    let mut chosen_cards: Vec<(ObjId, Seat)> = Vec::new();
    for opp in opponents {
        let hand = game.player(opp).hand.clone();
        let possible: Vec<ObjId> = hand
            .iter()
            .copied()
            .filter(|c| {
                let def = &game.obj(*c).def;
                def.is(CardType::Creature) && def.supertypes.iter().any(|s| s == "LEGENDARY")
            })
            .collect();
        let chosen = choose_cards(game, d, opp, &hand, &possible, 0, 1, "put from hand to battlefield")?;
        if let Some(&card) = chosen.first() {
            chosen_cards.push((card, opp));
        }
    }
    for (card, owner) in chosen_cards {
        if game.obj(card).zone == Zone::Hand {
            put_onto_battlefield(game, d, card, owner);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
