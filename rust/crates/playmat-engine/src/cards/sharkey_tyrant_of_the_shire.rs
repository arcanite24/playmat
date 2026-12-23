//! Sharkey, Tyrant of the Shire:
//! - "Activated abilities of lands your opponents control can't be activated unless they're mana
//!   abilities."
//! - "Sharkey, Tyrant of the Shire has all activated abilities of lands your opponents control
//!   except mana abilities."
//! - "Mana of any type can be spent to activate Sharkey's abilities."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule(
        "SharkeyTyrantOfTheShire.SharkeyTyrantOfTheShireReplacementEffect",
        Rule::CantActivate(cant_activate),
    )
    .args(&["filter"]),
    Handler::continuous(
        "SharkeyTyrantOfTheShire.SharkeyTyrantOfTheShireContinousEffect",
        affects_self,
        Layer::Ability(gain_abilities),
    )
    .args(&["filter"]),
    Handler::as_though(
        "SharkeyTyrantOfTheShire.SharkeyTyrantOfTheShireAsThoughEffect",
        AsThough::SpendManaAsAnyColor(spend_any),
    ),
];

fn cant_activate(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, _index: usize) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && cx.opponent(game.obj(id).controller)
        && game.has_type(id, CardType::Land)
}

fn affects_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && id == cx.source
}

fn gain_abilities(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let mut out = Vec::new();
    for &p in game.battlefield.iter() {
        let o = game.obj(p);
        if o.controller == cx.controller || !game.has_type(p, CardType::Land) {
            continue;
        }
        let lost = game.abilities_lost_at(p).is_some();
        let base: &[AbilityDef] = if lost { &[] } else { &o.def.abilities };
        for a in base {
            if a.activated().is_some()
                && a.mana().is_none()
                && !matches!(a, AbilityDef::CardManaAbility { .. })
            {
                out.push(a.clone());
            }
        }
    }
    out
}

fn spend_any(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && id == cx.source
}
