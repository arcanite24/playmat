//! Jhoira, Weatherlight Corsair: "Whenever Jhoira enters or attacks, target opponent reveals cards from the top of
//! their library until they reveal a historic permanent card. You put that card onto the battlefield under your control
//! and lose life equal to that permanent's mana value. That player puts the rest of the revealed cards on the bottom of
//! their library in a random order."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("JhoiraWeatherlightCorsair.JhoiraWeatherlightCorsairEffect", apply)];

fn is_historic(game: &Game, id: ObjId) -> bool {
    game.has_type(id, CardType::Artifact)
        || game.obj(id).def.supertypes.iter().any(|s| s == "LEGENDARY")
        || game.has_subtype(id, "Saga")
}

fn is_permanent_card(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    o.is(CardType::Artifact)
        || o.is(CardType::Battle)
        || o.is(CardType::Creature)
        || o.is(CardType::Enchantment)
        || o.is(CardType::Land)
        || o.is(CardType::Planeswalker)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let library = game.player(opponent).library.clone();
    let mut revealed = Vec::new();
    let mut historic = None;
    for card in library {
        revealed.push(card);
        if is_permanent_card(game, card) && is_historic(game, card) {
            historic = Some(card);
            break;
        }
    }
    if !revealed.is_empty() {
        let cards = revealed.iter().map(|&c| (c, game.obj(c).zone)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc: cx.source.1,
            paren: false,
            cards,
        });
    }
    if let Some(card) = historic {
        revealed.retain(|&c| c != card);
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
        if game.obj(card).zone == Zone::Battlefield {
            let mv = game.obj(card).def.mana_value() as i32;
            lose_life(game, you, mv);
        }
    }
    let rest: Vec<ObjId> = revealed.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_on_library(game, d, opponent, &rest, false, false) {
        return None;
    }
    Some(())
}
