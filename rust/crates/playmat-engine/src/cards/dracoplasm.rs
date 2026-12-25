//! Dracoplasm: "Flying. As Dracoplasm enters, sacrifice any number of creatures. Dracoplasm's power becomes the total
//! power of those creatures and its toughness becomes their total toughness. {R}: Dracoplasm gets +1/+0 until end of
//! turn."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "Dracoplasm.DracoplasmEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace_d,
)];

fn applies(_: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::EntersBattlefield && ev.target == Some(cx.source)
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let you = cx.controller;
    let src = cx.source;
    let others: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            id != src
                && game.obj(id).controller == you
                && game.has_type(id, CardType::Creature)
                && !cant_be_sacrificed(game, id)
        })
        .collect();
    if others.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(
        game,
        d,
        you,
        &others,
        &others,
        0,
        others.len(),
        "creatures to sacrifice for Dracoplasm",
    )?;
    if chosen.is_empty() {
        return Some(false);
    }
    let mut total_p = 0i32;
    let mut total_t = 0i32;
    for id in chosen {
        let (p, t) = game.power_toughness(id);
        let zcc = game.obj(id).zcc;
        sacrifice(game, id);
        if game.obj(id).zone != Zone::Battlefield || game.obj(id).zcc != zcc {
            total_p = total_p.saturating_add(p);
            total_t = total_t.saturating_add(t);
        }
    }
    let at = game.timestamp();
    let zcc = game.obj(src).zcc;
    game.base_pt_sets.push(crate::state::BasePtSet {
        id: src,
        zcc,
        power: Some(Amount::Fixed(total_p)),
        toughness: Some(Amount::Fixed(total_t)),
        source: src,
        controller: you,
        x: 0,
        at,
        until_eot: false,
    });
    Some(false)
}
