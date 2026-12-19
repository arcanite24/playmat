//! Coils of the Medusa: "Sacrifice this Aura: Destroy all non-Wall creatures blocking enchanted creature."
//! Matches XMage Java's `CoilsOfTheMedusaDestroyEffect`, which destroys blockers without Defender.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CoilsOfTheMedusa.CoilsOfTheMedusaDestroyEffect", apply)];

/// Uses LKI `attached_to` after sacrificing the Aura to destroy creatures blocking the enchanted creature that do
/// not have Defender (matching XMage Java's `!blocker.hasAbility(DefenderAbility.getInstance(), game)`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let attached = if src.zcc == cx.source.1 { src.attached_to } else { src.lki_attached_to };
    let Some((enchanted, enc_zcc)) = attached else {
        return Some(());
    };
    if game.obj(enchanted).zone != Zone::Battlefield || game.obj(enchanted).zcc != enc_zcc {
        return Some(());
    }
    if game.obj(enchanted).attacking.is_none() || !game.obj(enchanted).blocked {
        return Some(());
    }
    let blockers: Vec<ObjId> = game.obj(enchanted).blocked_by.clone();
    for blocker in blockers {
        if game.obj(blocker).zone == Zone::Battlefield && !game.has_ability(blocker, &AbilityDef::DefenderAbility) {
            destroy(game, blocker);
        }
    }
    Some(())
}
