//! Heliod's Punishment: "Enchanted creature can't attack or block. It loses all abilities and has '{T}: Remove a
//! task counter from Heliod's Punishment. Then if it has no task counters on it, destroy Heliod's Punishment.'"

use super::*;

const REMOVE_TASK: &str = "HeliodsPunishment.HeliodsPunishmentEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "HeliodsPunishment.HeliodsPunishmentLoseAllAbilitiesEnchantedEffect",
        is_enchanted,
        Layer::LoseAllAbilities,
    )
    .and_layers(&[Layer::Ability(granted_ability)]),
    Handler::effect(REMOVE_TASK, remove_task_counter),
];

fn is_enchanted(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield {
        return false;
    }
    src.attached_to
        .is_some_and(|(to, zcc)| to == id && game.obj(id).zone == Zone::Battlefield && game.obj(id).zcc == zcc)
}

fn granted_ability(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let rule = "{T}: Remove a task counter from Heliod's Punishment. Then if it has no task counters on it, destroy Heliod's Punishment.";
    let Ok(eff) = serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": REMOVE_TASK})) else {
        return Vec::new();
    };
    vec![AbilityDef::SimpleActivatedAbility {
        cost: vec![CostDef::TapSourceCost],
        effects: vec![eff],
        targets: Vec::new(),
        rule: rule.into(),
        min_x: 0,
        cant_be_copied: false,
        modes: Vec::new(),
        mode_count: None,
        may_activate: None,
    }]
}

fn remove_task_counter(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let host = cx.source_id();
    let host_zcc = game.obj(host).zcc;
    let auras: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.attached_to == Some((host, host_zcc)) && o.name() == "Heliod's Punishment"
        })
        .collect();
    let Some(aura) = auras
        .iter()
        .copied()
        .find(|&id| game.obj(id).counter("task") > 0)
        .or_else(|| auras.first().copied())
    else {
        return Some(());
    };
    if game.obj(aura).counter("task") > 0 {
        if let Some(c) = game.obj_mut(aura).counters.iter_mut().find(|(n, _)| n == "task") {
            if c.1 > 0 {
                c.1 -= 1;
            }
        }
        game.obj_mut(aura).counters.retain(|(_, k)| *k > 0);
    }
    if game.obj(aura).zone == Zone::Battlefield && game.obj(aura).counter("task") == 0 {
        destroy(game, aura);
    }
    Some(())
}
