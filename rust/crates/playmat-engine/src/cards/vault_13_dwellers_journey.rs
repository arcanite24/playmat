//! Vault 13: Dweller's Journey: "III - Return two cards exiled with this Saga to the battlefield under their owners'
//! control and put the rest on the bottom of their owners' libraries."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Vault13DwellersJourney.Vault13DwellersJourneyEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let zcc = cx.source.1;
    let mut cards: Vec<ObjId> = Vec::new();
    for &(s, z, c) in game
        .exiled_until_leaves
        .iter()
        .chain(game.exiled_for_source.iter())
    {
        if s == src && (z == zcc || z + 1 == zcc) && game.obj(c).zone == Zone::Exile && !cards.contains(&c) {
            cards.push(c);
        }
    }
    for &c in game.exile.iter() {
        if game.obj(c).exiled_with.is_some_and(|(s, z)| s == src && (z == zcc || z + 1 == zcc))
            && !cards.contains(&c)
        {
            cards.push(c);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    let you = cx.controller();
    let to_play = if cards.len() > 2 {
        choose_cards(
            game,
            d,
            you,
            &cards,
            &cards,
            2,
            2,
            "Choose two cards to return to the battlefield",
        )?
    } else {
        cards.clone()
    };
    let to_play: Vec<ObjId> =
        to_play.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();
    for c in to_play {
        if game.obj(c).zone == Zone::Exile {
            let owner = game.obj(c).owner;
            put_cards(game, d, owner, &[c], crate::card::PutCards::Battlefield);
            if d.stopped() {
                return None;
            }
        }
    }
    let rest: Vec<ObjId> =
        cards.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();
    if !rest.is_empty() {
        put_cards(game, d, you, &rest, crate::card::PutCards::BottomAny);
        if d.stopped() {
            return None;
        }
    }
    let keep: Vec<_> = game
        .exiled_until_leaves
        .iter()
        .copied()
        .filter(|&(s, z, c)| !(s == src && (z == zcc || z + 1 == zcc) && game.obj(c).zone != Zone::Exile))
        .collect();
    game.exiled_until_leaves = keep;
    Some(())
}
