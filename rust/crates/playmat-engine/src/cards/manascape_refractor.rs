//! Manascape Refractor: "Manascape Refractor enters tapped. Manascape Refractor has all activated abilities of
//! all lands on the battlefield. You may spend mana as though it were mana of any color to pay the activation
//! costs of Manascape Refractor's abilities."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "ManascapeRefractor.ManascapeRefractorGainAbilitiesEffect",
        is_this,
        Layer::Ability(land_activated_abilities),
    ),
    Handler::as_though(
        "ManascapeRefractor.ManascapeRefractorSpendAnyManaEffect",
        AsThough::SpendManaAsAnyColor(is_this_and_you),
    ),
];

fn is_this(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(id).zone == Zone::Battlefield
}

fn is_this_and_you(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    seat == cx.controller && id == cx.source && game.obj(id).zone == Zone::Battlefield
}

fn land_activated_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    let self_abilities = &game.obj(cx.source).def.abilities;
    for &land in game.battlefield.iter() {
        if land == cx.source || game.obj(land).phased_out || !game.has_type(land, CardType::Land) {
            continue;
        }
        for ab in &game.obj(land).def.abilities {
            let elsewhere = matches!(
                ab,
                AbilityDef::CyclingAbility { .. }
                    | AbilityDef::ChannelAbility { .. }
                    | AbilityDef::NinjutsuAbility { .. }
                    | AbilityDef::TurnFaceUpAbility { .. }
                    | AbilityDef::GraveyardActivatedAbility { .. }
                    | AbilityDef::CommandZoneActivatedAbility { .. }
                    | AbilityDef::HandManaAbility { .. }
                    | AbilityDef::GraveyardAnyColorManaAbility { .. }
            );
            if !elsewhere
                && (ab.activated().is_some() || ab.mana().is_some())
                && !self_abilities.contains(ab)
                && !out.contains(ab)
            {
                out.push(ab.clone());
            }
        }
    }
    out
}
