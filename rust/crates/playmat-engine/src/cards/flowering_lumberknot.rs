//! Flowering Lumberknot: "Flowering Lumberknot can't attack or block unless it's paired with a creature with soulbond."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "FloweringLumberknot.FloweringLumberknotEffect",
    applies,
    &[Restrict::CantAttack(always), Restrict::CantBlock(always_block)],
)];

fn is_soulbond(a: &AbilityDef) -> bool {
    matches!(
        a,
        AbilityDef::TriggeredAbility { effects, .. }
            if effects.iter().any(|e| matches!(
                e,
                EffectDef::SoulbondEntersSelfEffect | EffectDef::SoulbondEntersOtherEffect
            ))
    )
}

fn paired_with_soulbond(game: &Game, id: ObjId) -> bool {
    let Some((other, zcc)) = game.obj(id).paired_with else { return false };
    let o = game.obj(other);
    if o.zone != Zone::Battlefield || o.zcc != zcc {
        return false;
    }
    let printed = game.abilities_lost_at(other).is_none() && o.def.abilities.iter().any(is_soulbond);
    printed || game.granted_abilities(other).iter().any(is_soulbond)
}

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && !paired_with_soulbond(game, id)
}

fn always(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}

fn always_block(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
