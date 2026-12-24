//! Rakdos Riteknife: "Equipped creature gets +1/+0 for each blood counter on Rakdos Riteknife and has '{T}, Sacrifice
//! a creature: Put a blood counter on Rakdos Riteknife.' {B}{R}, Sacrifice Rakdos Riteknife: Target player sacrifices
//! a permanent for each blood counter on Rakdos Riteknife. Equip {2}"

use super::*;
use crate::card::{Filter, Pred};

const ADD_COUNTER_HANDLER: &str = "RakdosRiteknife.AddBloodCounter";

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "RakdosRiteknife.RakdosRiteknifeEffect",
        is_equipped,
        Layer::ModifyPt(blood_power),
    )
    .and_layers(&[Layer::Ability(grant_sacrifice)]),
    Handler::effect("RakdosRiteknife.AddBloodCounter", add_blood_counter),
];

/// Matches the creature equipped by this Equipment while it is on the battlefield.
fn is_equipped(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.attached(cx.source) == Some(id)
}

/// Equipped creature gets +1/+0 for each blood counter on Rakdos Riteknife.
fn blood_power(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (game.obj(cx.source).counter("blood").max(0), 0)
}

/// Grants "{T}, Sacrifice a creature: Put a blood counter on Rakdos Riteknife." to the equipped creature.
fn grant_sacrifice(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let equip_id = cx.source;
    let equip = game.obj(equip_id);
    let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardEffect",
        "handler": ADD_COUNTER_HANDLER,
        "args": [equip_id.0.to_string(), equip.zcc.to_string()],
    })) else {
        return Vec::new();
    };
    let creature_filter = Filter::of(vec![Pred::Type { t: CardType::Creature }]);
    let rule = format!("{{T}}, Sacrifice a creature: Put a blood counter on {}.", equip.name());
    vec![AbilityDef::SimpleActivatedAbility {
        effects: vec![effect],
        cost: vec![
            CostDef::TapSourceCost,
            CostDef::SacrificeTargetCost { filter: creature_filter, amount: 1 },
        ],
        targets: Vec::new(),
        rule,
        min_x: 0,
        cant_be_copied: false,
        modes: Vec::new(),
        mode_count: None,
        may_activate: None,
    }]
}

/// Puts one blood counter on the granting Rakdos Riteknife if it is still the same permanent on the battlefield.
fn add_blood_counter(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let equip_id = ObjId(cx.args.first()?.parse::<u32>().ok()?);
    let equip_zcc: u32 = cx.args.get(1)?.parse().ok()?;
    let o = game.obj(equip_id);
    if o.zone == Zone::Battlefield && o.zcc == equip_zcc {
        add_counters_by(game, equip_id, "blood", 1, Some(cx.controller()));
    }
    Some(())
}
