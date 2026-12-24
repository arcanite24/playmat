//! Takeno, Samurai General: "Bushido 2. Each other Samurai creature you control gets +1/+1 for each point of
//! bushido it has."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "TakenoSamuraiGeneral.TakenoSamuraiGeneralEffect",
    other_samurai_you_control,
    Layer::ModifyPt(bushido_boost),
)];

fn other_samurai_you_control(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id != cx.source
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == cx.controller
        && game.has_type(id, CardType::Creature)
        && game.has_subtype(id, "Samurai")
}

fn bushido_boost(game: &Game, _cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let ctrl = game.obj(id).controller;
    let abs: Vec<AbilityDef> = game
        .obj(id)
        .def
        .abilities
        .iter()
        .cloned()
        .chain(game.granted_abilities(id))
        .collect();
    let mut total = 0i32;
    for ab in abs {
        if let AbilityDef::TriggeredAbility {
            on: crate::card::Trigger::BlocksOrBecomesBlocked,
            effects,
            rule,
            ..
        } = ab
        {
            if rule.starts_with("Bushido ") || rule.contains("bushido ") {
                for e in effects {
                    if let EffectDef::BoostSourceEffect { power, .. } = e {
                        total += game.value(&power, ctrl, id, 0);
                    }
                }
            }
        }
    }
    (total, total)
}
