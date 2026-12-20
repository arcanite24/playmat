//! `CantBlockActivateAttachedEffect` (Demotion, Gelid Shackles): "Enchanted creature can't block, and its activated
//! abilities can't be activated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "CantBlockActivateAttachedEffect",
    attached,
    Layer::Ability(cant_block_or_activate),
)];

fn attached(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.attached(cx.source) == Some(id)
}

fn cant_block_or_activate(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::CantBlockAbility, AbilityDef::CantActivateAbilitiesAbility]
}
