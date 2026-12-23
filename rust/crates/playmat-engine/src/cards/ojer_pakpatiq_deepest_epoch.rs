//! Ojer Pakpatiq, Deepest Epoch:
//! - "Whenever you cast an instant spell from your hand, it gains rebound."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "OjerPakpatiqDeepestEpoch.OjerPakpatiqDeepestEpochGainReboundEffect",
    never,
    Layer::Ability(no_abilities),
)
.on_start(grant_rebound)];

/// Grants rebound directly to the targeted spell on the stack so resolution exiles it for its owner's next upkeep.
fn grant_rebound(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    if let Some(spell) = cx.target_obj(game, 0)
        && game.obj(spell).zone == Zone::Stack
    {
        let def = Arc::make_mut(&mut game.obj_mut(spell).def);
        if !def.abilities.iter().any(|a| matches!(a, AbilityDef::ReboundAbility)) {
            def.abilities.push(AbilityDef::ReboundAbility);
        }
    }
    Some(Vec::new())
}

fn never(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    false
}

fn no_abilities(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    Vec::new()
}
