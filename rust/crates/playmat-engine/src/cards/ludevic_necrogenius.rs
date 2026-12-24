//! Ludevic, Necrogenius // Olag, Ludevic's Hubris: "As this creature transforms into Olag, Ludevic's Hubris, it
//! becomes a copy of a creature card exiled with it, except its name is Olag, Ludevic's Hubris, it's 4/4, and it's
//! a legendary blue and black Zombie in addition to its other colors and types. Put a number of +1/+1 counters on
//! Olag equal to the number of creature cards exiled with it."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "LudevicNecrogenius.OlagLudevicsHubrisEffect",
    &[EventType::Transforming],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source) && game.obj(cx.source).zone == Zone::Battlefield
}

fn replace(game: &mut Game, cx: &StaticCx, _ev: &mut Event) -> bool {
    let src = cx.source;
    let zcc = game.obj(src).zcc;
    if let Some(item) = game.resolving_item.as_ref() {
        if item.card == src {
            let cost_exiled = item.cost_exiled.clone();
            for c in cost_exiled {
                if game.obj(c).zone == Zone::Exile && game.obj(c).exiled_with.is_none() {
                    game.obj_mut(c).exiled_with = Some((src, zcc));
                }
            }
        }
    }
    let cards: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).exiled_with == Some((src, zcc)) && game.obj(c).is(CardType::Creature))
        .collect();
    let Some(&chosen) = cards.first() else {
        return false;
    };
    let mut copy = (*game.obj(chosen).copiable()).clone();
    copy.name = "Olag, Ludevic's Hubris".to_string();
    if !copy.supertypes.iter().any(|s| s == "LEGENDARY") {
        copy.supertypes.push("LEGENDARY".to_string());
    }
    if !copy.subtypes.iter().any(|s| s == "Zombie") {
        copy.subtypes.push("Zombie".to_string());
    }
    for c in [Color::U, Color::B] {
        if !copy.colors.contains(&c) {
            copy.colors.push(c);
        }
    }
    copy.remove_pt_cda();
    copy.power = 4;
    copy.toughness = 4;
    let copy = Arc::new(copy);
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    add_counters_by(game, src, "+1/+1", cards.len() as i32, Some(cx.controller));
    false
}
