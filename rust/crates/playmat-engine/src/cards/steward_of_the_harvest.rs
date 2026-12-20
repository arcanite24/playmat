//! Steward of the Harvest: "When this creature enters, exile up to three target land cards from your graveyard.
//! Creatures you control have all activated abilities of all land cards exiled with this creature."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "StewardOfTheHarvest.StewardOfTheHarvestEffect",
    controlled_creature,
    Layer::Ability(gives),
)];

/// Matches each creature you control while Steward of the Harvest is on the battlefield.
fn controlled_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == cx.controller
        && game.has_type(id, CardType::Creature)
}

/// Returns the land cards currently in exile linked to this Steward of the Harvest instance.
fn exiled_lands(game: &Game, cx: &StaticCx) -> Vec<ObjId> {
    let zcc = game.obj(cx.source).zcc;
    let mut cards = Vec::new();
    for &(s, z, c) in &game.exiled_for_source {
        if s == cx.source && z == zcc && game.obj(c).zone == Zone::Exile && !cards.contains(&c) {
            cards.push(c);
        }
    }
    for &c in game.exile.iter() {
        if game.obj(c).exiled_with == Some((cx.source, zcc)) && !cards.contains(&c) {
            cards.push(c);
        }
    }
    cards.retain(|&c| game.obj(c).def.types.contains(&CardType::Land));
    cards
}

/// Grants all battlefield activated and mana abilities of all land cards exiled with Steward of the Harvest.
fn gives(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    for card in exiled_lands(game, cx) {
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
