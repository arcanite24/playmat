//! Liliana's Talent: "-8: Put all creature cards from all graveyards onto the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LilianasTalent.LilianasTalentEffect", apply)];

/// Collects every creature card from all living players' graveyards in turn order and puts them onto the battlefield
/// under the controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = Vec::new();
    for offset in 0..game.seats() {
        let seat = (you + offset) % game.seats();
        if game.player(seat).lost {
            continue;
        }
        for &c in &game.player(seat).graveyard {
            if game.obj(c).is(CardType::Creature) {
                cards.push(c);
            }
        }
    }
    for card in cards {
        if game.obj(card).zone == Zone::Graveyard {
            enter_battlefield(game, d, card, you, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
