//! Soulflayer: "Delve. If a creature card with flying was exiled with Soulflayer's delve ability, Soulflayer has
//! flying. The same is true for first strike, double strike, deathtouch, haste, hexproof, indestructible, lifelink,
//! reach, trample, and vigilance."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] =
    &[Handler::continuous("Soulflayer.SoulflayerEffect", itself, Layer::Ability(delved_keywords))];

fn itself(_: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

/// Grants each of the listed keywords found on creature cards exiled with this permanent's delve ability.
/// Any `HexproofFromAbility` maps to plain `HexproofAbility`, matching Java's `instanceof HexproofBaseAbility`.
fn delved_keywords(game: &Game, cx: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    let mut out: Vec<AbilityDef> = Vec::new();
    for &c in &game.obj(cx.source).delved_cards {
        let def = &game.obj(c).def;
        if !def.is(CardType::Creature) {
            continue;
        }
        for a in &def.abilities {
            let granted = match a {
                AbilityDef::FlyingAbility => AbilityDef::FlyingAbility,
                AbilityDef::FirstStrikeAbility => AbilityDef::FirstStrikeAbility,
                AbilityDef::DoubleStrikeAbility => AbilityDef::DoubleStrikeAbility,
                AbilityDef::DeathtouchAbility => AbilityDef::DeathtouchAbility,
                AbilityDef::HasteAbility => AbilityDef::HasteAbility,
                AbilityDef::HexproofAbility | AbilityDef::HexproofFromAbility { .. } => AbilityDef::HexproofAbility,
                AbilityDef::IndestructibleAbility => AbilityDef::IndestructibleAbility,
                AbilityDef::LifelinkAbility => AbilityDef::LifelinkAbility,
                AbilityDef::ReachAbility => AbilityDef::ReachAbility,
                AbilityDef::TrampleAbility => AbilityDef::TrampleAbility,
                AbilityDef::VigilanceAbility => AbilityDef::VigilanceAbility,
                _ => continue,
            };
            if !out.contains(&granted) {
                out.push(granted);
            }
        }
    }
    out
}
