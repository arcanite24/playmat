//! Flame Discharge: "Flame Discharge deals X damage to target creature or planeswalker. If you controlled a modified
//! creature as you cast this spell, it deals X plus 2 damage instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FlameDischarge.FlameDischargeEffect", apply)];

fn is_modified(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    o.counters.iter().any(|(_, n)| *n > 0)
        || game.attachments(id).any(|a| {
            game.has_subtype(a, "Equipment")
                || (game.has_subtype(a, "Aura") && game.obj(a).controller == o.controller)
        })
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let has_modified = game.battlefield.iter().copied().any(|id| {
        game.obj(id).controller == you && game.has_type(id, CardType::Creature) && is_modified(game, id)
    });
    let dmg = cx.item.x.max(0) + if has_modified { 2 } else { 0 };
    if dmg > 0 {
        deal_damage(game, cx.source_id(), Target::Obj(target), dmg, false);
    }
    Some(())
}
