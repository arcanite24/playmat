//! Myojin of Grim Betrayal: "Myojin of Grim Betrayal enters the battlefield with an indestructible counter on it if
//! you cast it from your hand. Remove an indestructible counter from Myojin of Grim Betrayal: Put onto the battlefield
//! under your control all creature cards in all graveyards that were put there from anywhere this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MyojinOfGrimBetrayal.MyojinOfGrimBetrayalEffect", apply)];

/// Puts onto the battlefield under the controller's control every creature card still in a graveyard that was put
/// there from anywhere this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = Vec::new();
    for &(id, zcc, _) in &game.watch.to_graveyard {
        let o = game.obj(id);
        if o.zone == Zone::Graveyard && o.zcc == zcc && o.is(CardType::Creature) && !cards.contains(&id) {
            cards.push(id);
        }
    }
    for c in cards {
        if game.obj(c).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, c, you);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
