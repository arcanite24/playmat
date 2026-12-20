//! Archery Training: "Enchant creature. At the beginning of your upkeep, you may put an arrow counter on Archery
//! Training. Enchanted creature has '{T}: This creature deals X damage to target attacking or blocking creature, where
//! X is the number of arrow counters on Archery Training.'"

use super::*;
use crate::card::{Filter, Pred, TargetDef};

const DAMAGE_HANDLER: &str = "ArcheryTraining.ArcheryTrainingDamageEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("ArcheryTraining.ArcheryTrainingEffect", is_enchanted, Layer::Ability(grant_ability)),
    Handler::effect("ArcheryTraining.ArcheryTrainingDamageEffect", damage_effect),
];

/// Matches the creature this Aura is currently attached to while on the battlefield.
fn is_enchanted(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.attached(cx.source) == Some(id)
}

/// Grants "{T}: This creature deals X damage to target attacking or blocking creature, where X is the number of arrow
/// counters on Archery Training."
fn grant_ability(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let aura_id = cx.source;
    let aura = game.obj(aura_id);
    let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardEffect",
        "handler": DAMAGE_HANDLER,
        "args": [aura_id.0.to_string(), aura.zcc.to_string(), aura.counter("arrow").to_string()],
    })) else {
        return Vec::new();
    };
    let rule = format!(
        "{{T}}: This creature deals X damage to target attacking or blocking creature, where X is the number of arrow counters on {}.",
        aura.name()
    );
    vec![AbilityDef::SimpleActivatedAbility {
        effects: vec![effect],
        cost: vec![CostDef::TapSourceCost],
        targets: vec![TargetDef::TargetPermanent {
            filter: Filter::of(vec![Pred::Type { t: CardType::Creature }, Pred::InCombat]),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        rule,
        min_x: 0,
        cant_be_copied: false,
        modes: Vec::new(),
        mode_count: None,
        may_activate: None,
    }]
}

/// Deals damage equal to the number of arrow counters on the granting Archery Training Aura to the target attacking
/// or blocking creature.
fn damage_effect(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let aura_id = ObjId(cx.args.first()?.parse::<u32>().ok()?);
    let aura_zcc: u32 = cx.args.get(1)?.parse().ok()?;
    let o = game.obj(aura_id);
    let amount = if o.zcc == aura_zcc {
        o.counter("arrow")
    } else {
        cx.args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0)
    };
    if amount > 0 {
        deal_damage(game, cx.source_id(), Target::Obj(target), amount, false);
    }
    Some(())
}
