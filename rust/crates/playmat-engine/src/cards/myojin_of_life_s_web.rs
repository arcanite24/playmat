//! Myojin of Life's Web: "Myojin of Life's Web enters the battlefield with a divinity counter on it if you cast it
//! from your hand. Myojin of Life's Web has indestructible as long as it has a divinity counter on it. Remove a
//! divinity counter from Myojin of Life's Web: Put any number of creature cards from your hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MyojinOfLifesWeb.MyojinOfLifesWebPutCreatureOnBattlefieldEffect", apply)];

/// Lets the controller choose any number of creature cards from their hand and puts them onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let creatures: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Creature)).collect();
    let chosen = choose_cards(game, d, you, &hand, &creatures, 0, usize::MAX, &item_rule(game, cx.item))?;
    for c in chosen {
        if game.obj(c).zone == Zone::Hand {
            put_onto_battlefield(game, d, c, you);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
