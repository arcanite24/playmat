//! Drana and Linvala:
//! - "Activated abilities of creatures your opponents control can't be activated."
//! - "Drana and Linvala has all activated abilities of all creatures your opponents control. You may spend mana as
//!   though it were mana of any color to activate those abilities."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule(
        "DranaAndLinvala.DranaAndLinvalaCantActivateEffect",
        Rule::CantUseActivatedAbilities(cant_use_opponents_creature),
    ),
    Handler::continuous(
        "DranaAndLinvala.DranaAndLinvalaGainAbilitiesEffect",
        affects_self,
        Layer::Ability(gain_opponents_creature_abilities),
    ),
    Handler::as_though(
        "DranaAndLinvala.DranaAndLinvalaManaEffect",
        AsThough::SpendManaAsAnyColor(is_self_and_you),
    ),
];

fn cant_use_opponents_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && cx.opponent(game.obj(id).controller)
        && game.has_type(id, CardType::Creature)
}

fn affects_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(cx.source).zone == Zone::Battlefield
}

fn gain_opponents_creature_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    for &p in game.battlefield.iter() {
        let o = game.obj(p);
        if o.controller == cx.controller || !game.has_type(p, CardType::Creature) {
            continue;
        }
        if game.abilities_lost_at(p).is_some() {
            continue;
        }
        for a in &o.def.abilities {
            if a.activated().is_some()
                || a.mana().is_some()
                || matches!(a, AbilityDef::CardManaAbility { .. })
            {
                out.push(a.clone());
            }
        }
    }
    out
}

fn is_self_and_you(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    seat == cx.controller && id == cx.source && game.obj(id).zone == Zone::Battlefield
}
