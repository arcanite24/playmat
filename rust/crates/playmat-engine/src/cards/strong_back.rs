//! Strong Back: "Enchant creature. Equip abilities you activate that target enchanted creature cost {3} less to
//! activate. Aura spells you cast that target enchanted creature cost {3} less to cast. Enchanted creature gets
//! +2/+2 for each Aura and Equipment attached to it."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::cost("StrongBack.StrongBackEquipEffect", CostKind::Reduce, applies_equip, reduce_three),
    Handler::cost("StrongBack.StrongBackAuraSpellEffect", CostKind::Reduce, applies_aura, reduce_three),
];

fn targets_enchanted(game: &Game, cx: &StaticCx, of: &CostCx, targets: &[TargetDef]) -> bool {
    let Some(enchanted) = game.attached(cx.source) else {
        return false;
    };
    let spell = of.ability.is_none();
    if let Some(item) = game.stack.iter().rev().find(|i| i.card == of.card && i.ability.is_none() == spell) {
        return item.targets.iter().flatten().any(|t| *t == Target::Obj(enchanted));
    }
    for def in targets {
        let (_, objs) = possible_targets(game, of.seat, def, Some(of.card));
        if objs.contains(&enchanted) {
            return true;
        }
    }
    false
}

fn applies_equip(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.seat != cx.controller || game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let Some(a) = of.ability else { return false };
    let AbilityDef::EquipAbility { targets, .. } = a else {
        return false;
    };
    targets_enchanted(game, cx, of, targets)
}

fn applies_aura(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() || of.seat != cx.controller || game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    if !game.has_subtype(of.card, "Aura") {
        return false;
    }
    let spell = &of.face.spell;
    let mut targets: Vec<TargetDef> = Vec::new();
    for k in 0..spell.modes.len().max(1) {
        targets.extend(spell.mode(k).1.iter().cloned());
    }
    targets_enchanted(game, cx, of, &targets)
}

fn reduce_three(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(3);
}
