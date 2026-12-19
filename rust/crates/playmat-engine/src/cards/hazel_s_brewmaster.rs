//! Hazel's Brewmaster: "Menace. Whenever Hazel's Brewmaster enters or attacks, exile up to one target card from a
//! graveyard and create a Food token. Foods you control have all activated abilities of all creature cards exiled with
//! Hazel's Brewmaster."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "HazelsBrewmaster.HazelsBrewmasterAbilityEffect",
    foods_you_control,
    Layer::Ability(exiled_activated_abilities),
)];

/// Matches Foods controlled by Hazel's Brewmaster's controller while it remains on the battlefield.
fn foods_you_control(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_subtype(id, "Food")
}

/// Collects all activated abilities (including activated mana abilities) of creature cards exiled with this source.
fn exiled_activated_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let zcc = game.obj(cx.source).zcc;
    let mut out = Vec::new();
    for &(s, sz, card) in &game.exiled_for_source {
        if s == cx.source && sz == zcc && game.obj(card).zone == Zone::Exile && game.has_type(card, CardType::Creature) {
            for ab in &game.obj(card).def.abilities {
                if (ab.activated().is_some() || ab.mana().is_some()) && !out.contains(ab) {
                    out.push(ab.clone());
                }
            }
        }
    }
    out
}
