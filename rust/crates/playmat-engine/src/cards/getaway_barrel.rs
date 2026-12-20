//! Getaway Barrel: "When this artifact is put into a graveyard from the battlefield, reveal the top thirteen cards of
//! your library. Put a random creature card from among them onto the battlefield. Put the rest on the bottom of your
//! library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GetawayBarrel.GetawayBarrelEffect", apply)];

/// Reveals the top 13 cards, puts a random creature card from among them onto the battlefield, and puts the rest on
/// the bottom in a random order
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(13).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: top.iter().map(|c| (*c, Zone::Library)).collect(),
    });
    let creatures: Vec<ObjId> =
        top.iter().copied().filter(|c| game.obj(*c).def.types.contains(&CardType::Creature)).collect();
    if !creatures.is_empty() {
        let i = if creatures.len() < 2 { 0 } else { game.rng.next_int_bound(creatures.len() as i32) as usize };
        if !put_cards(game, d, you, &[creatures[i]], crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    let rest: Vec<ObjId> = top.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    put_on_library(game, d, you, &rest, false, false).then_some(())
}
