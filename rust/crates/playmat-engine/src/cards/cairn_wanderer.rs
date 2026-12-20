//! Cairn Wanderer: "Changeling. As long as a creature card with flying is in a graveyard, Cairn Wanderer has flying.
//! The same is true for fear, first strike, double strike, deathtouch, haste, landwalk, lifelink, protection, reach,
//! trample, shroud, and vigilance."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "CairnWanderer.CairnWandererEffect",
    is_source,
    Layer::Ability(graveyard_keywords),
)];

/// Applies only to Cairn Wanderer while it is on the battlefield.
fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

/// Grants each listed keyword ability found on any creature card in any graveyard, each once.
fn graveyard_keywords(game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out: Vec<AbilityDef> = Vec::new();
    for seat in 0..game.seats() {
        for &card in &game.player(seat).graveyard {
            if !game.has_type(card, CardType::Creature) {
                continue;
            }
            for a in &game.obj(card).def.abilities {
                let keep = matches!(
                    a,
                    AbilityDef::FlyingAbility
                        | AbilityDef::FearAbility
                        | AbilityDef::FirstStrikeAbility
                        | AbilityDef::DoubleStrikeAbility
                        | AbilityDef::DeathtouchAbility
                        | AbilityDef::HasteAbility
                        | AbilityDef::LifelinkAbility
                        | AbilityDef::ReachAbility
                        | AbilityDef::TrampleAbility
                        | AbilityDef::ShroudAbility
                        | AbilityDef::VigilanceAbility
                        | AbilityDef::ProtectionAbility { .. }
                        | AbilityDef::ProtectionFromColorAbility { .. }
                        | AbilityDef::PlainswalkAbility
                        | AbilityDef::IslandwalkAbility
                        | AbilityDef::SwampwalkAbility
                        | AbilityDef::MountainwalkAbility
                        | AbilityDef::ForestwalkAbility
                        | AbilityDef::LandwalkAbility { .. }
                );
                if keep && !out.contains(a) {
                    out.push(a.clone());
                }
            }
        }
    }
    out
}
