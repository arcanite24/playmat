//! Obsidian Charmaw: "This spell costs {1} less to cast for each land your opponents control that could produce {C}."

use super::*;
use crate::card::{AbilityDef, ManaCost};

pub const HANDLERS: &[Handler] = &[Handler::value("ObsidianCharmaw.ObsidianCharmawValue", colorless_land_count)];

fn can_produce_colorless(game: &Game, seat: Seat, id: ObjId, a: &AbilityDef) -> bool {
    if a.mana().is_some_and(|m| m.colorless > 0) {
        return true;
    }
    match a {
        AbilityDef::AnyColorLandsProduceManaAbility { opponent, any_type: true, filter, .. } => {
            super::lands_could_produce(game, seat, id, *opponent, filter.as_ref()).1
        }
        AbilityDef::CardManaAbility { handler, args, filters, .. } => {
            let cx = ManaCx { seat, source: id, args, filters, unpaid: &ManaCost::default() };
            (handler.fns().net)(game, &cx).colorless > 0
        }
        _ => false,
    }
}

fn colorless_land_count(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            if o.phased_out || o.controller == you || !game.has_type(id, CardType::Land) {
                return false;
            }
            let seat = o.controller;
            o.def.abilities.iter().any(|a| can_produce_colorless(game, seat, id, a))
                || game.granted_abilities(id).iter().any(|a| can_produce_colorless(game, seat, id, a))
        })
        .count() as i32
}
