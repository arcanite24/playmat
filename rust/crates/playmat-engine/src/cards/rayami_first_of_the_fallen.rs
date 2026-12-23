//! Rayami, First of the Fallen:
//! "If a nontoken creature would die, exile that card with a blood counter on it instead."
//! "As long as an exiled creature card with a blood counter on it has flying, Rayami, First of the Fallen has flying.
//! The same is true for first strike, double strike, deathtouch, haste, hexproof, indestructible, lifelink, menace,
//! protection, reach, trample, and vigilance."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "RayamiFirstOfTheFallen.RayamiFirstOfTheFallenReplacementEffect",
        &[EventType::ZoneChange],
        dies_applies,
        dies_replace,
    ),
    Handler::continuous(
        "RayamiFirstOfTheFallen.RayamiFirstOfTheFallenEffect",
        affects_self,
        Layer::Ability(granted_keywords),
    ),
];

fn dies_applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else {
        return false;
    };
    ev.from == Some(Zone::Battlefield)
        && ev.to == Some(Zone::Graveyard)
        && game.has_type(id, CardType::Creature)
        && !game.obj(id).token
}

fn dies_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else {
        return false;
    };
    if game.obj(id).token {
        return false;
    }
    game.move_to(id, Zone::Exile);
    if game.obj(id).zone == Zone::Exile {
        add_counters_by(game, id, "blood", 1, Some(cx.controller));
    }
    ev.to = Some(Zone::Exile);
    true
}

fn affects_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(cx.source).zone == Zone::Battlefield
}

fn granted_keywords(game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    for &c in game.exile.iter() {
        let o = game.obj(c);
        if o.counter("blood") <= 0 || !o.def.is(CardType::Creature) {
            continue;
        }
        for a in o.def.abilities.iter() {
            let keep = matches!(
                a,
                AbilityDef::FlyingAbility
                    | AbilityDef::FirstStrikeAbility
                    | AbilityDef::DoubleStrikeAbility
                    | AbilityDef::DeathtouchAbility
                    | AbilityDef::HasteAbility
                    | AbilityDef::HexproofAbility
                    | AbilityDef::HexproofFromAbility { .. }
                    | AbilityDef::IndestructibleAbility
                    | AbilityDef::LifelinkAbility
                    | AbilityDef::MenaceAbility
                    | AbilityDef::ProtectionAbility { .. }
                    | AbilityDef::ProtectionFromColorAbility { .. }
                    | AbilityDef::ReachAbility
                    | AbilityDef::TrampleAbility
                    | AbilityDef::VigilanceAbility
            );
            if keep && !out.contains(a) {
                out.push(a.clone());
            }
        }
    }
    out
}
