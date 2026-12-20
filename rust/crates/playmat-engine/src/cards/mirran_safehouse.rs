//! Mirran Safehouse: "As long as Mirran Safehouse is on the battlefield, it has all activated abilities of all land
//! cards in all graveyards."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("MirranSafehouse.MirranSafehouseEffect", itself, Layer::Ability(gives))];

fn itself(_: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

/// All activated abilities (activated and mana abilities) of all land cards in all living players' graveyards,
/// deduplicated like Java's `Collectors.toSet()`.
fn gives(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Vec::new();
    }
    let seats = game.seats();
    let mut out = Vec::new();
    for offset in 0..seats {
        let p = (cx.controller + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        for &card in &game.player(p).graveyard {
            let o = game.obj(card);
            if !o.is(CardType::Land) {
                continue;
            }
            for a in &o.def.abilities {
                let elsewhere = matches!(
                    a,
                    AbilityDef::CyclingAbility { .. }
                        | AbilityDef::ChannelAbility { .. }
                        | AbilityDef::NinjutsuAbility { .. }
                        | AbilityDef::TurnFaceUpAbility { .. }
                        | AbilityDef::GraveyardActivatedAbility { .. }
                );
                if !elsewhere && (a.activated().is_some() || a.mana().is_some()) && !out.contains(a) {
                    out.push(a.clone());
                }
            }
        }
    }
    out
}
