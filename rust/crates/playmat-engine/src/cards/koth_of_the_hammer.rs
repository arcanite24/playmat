//! Koth of the Hammer emblem: "Mountains you control have '{T}: This land deals 1 damage to any target.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "KothOfTheHammerEmblem.KothOfTheHammerThirdEffect",
    is_your_mountain,
    Layer::Ability(ping_ability),
)];

fn is_your_mountain(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.controller == cx.controller && game.has_subtype(id, "Mountain")
}

fn ping_ability(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let Ok(ab) = serde_json::from_value::<AbilityDef>(serde_json::json!({
        "class": "SimpleActivatedAbility",
        "cost": [{"class": "TapSourceCost"}],
        "effects": [{"class": "DamageTargetEffect", "amount": 1}],
        "targets": [{"class": "TargetAnyTarget"}],
        "rule": "{T}: This land deals 1 damage to any target.",
    })) else {
        return Vec::new();
    };
    vec![ab]
}
