//! Thranduil, the Elvenking: "Thranduil has all activated abilities of all Elf cards in your graveyard."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("ThranduilTheElvenking.ThranduilTheElvenkingEffect", itself, Layer::Ability(gives))];

fn itself(_: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

/// All activated abilities (including mana abilities) of all Elf cards in your graveyard, deduplicated like Java's
/// `Collectors.toSet()`.
fn gives(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Vec::new();
    }
    let mut out = Vec::new();
    for &card in &game.player(cx.controller).graveyard {
        if !game.has_subtype(card, "Elf") {
            continue;
        }
        for a in &game.obj(card).def.abilities {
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
    out
}
