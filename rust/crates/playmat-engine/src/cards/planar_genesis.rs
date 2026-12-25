//! Planar Genesis: "Look at the top four cards of your library. You may put a land card from among them onto the
//! battlefield tapped. If you don't, put a card from among them into your hand. Put the rest on the bottom of your
//! library in a random order."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("PlanarGenesis.PlanarGenesisEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(4).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    game.looked_at.push(crate::state::LookedAt {
        viewer: you,
        source: cx.source_id(),
        zcc,
        bare: false,
        cards: cards.clone(),
    });
    let rule = item_rule(game, cx.item);
    let lands: Vec<ObjId> = cards.iter().copied().filter(|&c| game.has_type(c, CardType::Land)).collect();
    let picked = if !lands.is_empty() && choose_use(game, d, you, "Put a land card onto the battlefield tapped?")? {
        choose_cards(game, d, you, &cards, &lands, 1, 1, &rule)?
    } else {
        Vec::new()
    };
    if !picked.is_empty() {
        if !put_cards(game, d, you, &picked, PutCards::BattlefieldTapped) {
            return None;
        }
    } else {
        let rest: Vec<ObjId> = cards.iter().copied().filter(|&c| game.obj(c).zone == Zone::Library).collect();
        if !rest.is_empty() {
            let to_hand = choose_cards(game, d, you, &rest, &rest, 0, 1, &rule)?;
            if !to_hand.is_empty() && !put_cards(game, d, you, &to_hand, PutCards::Hand) {
                return None;
            }
        }
    }
    let remaining: Vec<ObjId> = cards.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !remaining.is_empty() && !put_on_library(game, d, you, &remaining, false, false) {
        return None;
    }
    Some(())
}
