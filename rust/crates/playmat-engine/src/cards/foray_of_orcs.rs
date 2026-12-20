//! Foray of Orcs: "Amass Orcs 2. When you do, Foray of Orcs deals X damage to target creature an opponent controls,
//! where X is the amassed Army's power."

use super::*;
use crate::card::TargetDef;

const DAMAGE: &str = "ForayOfOrcs.ForayOfOrcsDamage";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ForayOfOrcs.ForayOfOrcsEffect", apply)
        .effects(&["new AmassEffect(2, SubType.ORC)"])
        .filters(&["StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE"]),
    Handler::effect(DAMAGE, damage),
];

/// Amasses Orcs 2 and queues the reflexive trigger dealing damage equal to the amassed Army's power to target
/// creature an opponent controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(army) = super::widespread_brutality::amass(game, d, cx, 2)? else {
        return Some(());
    };
    let zcc = game.obj(army).zcc;
    let lki_power = game.power_toughness(army).0;
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": DAMAGE,
        "args": [army.0.to_string(), zcc.to_string(), lki_power.to_string()],
    }))
    .ok()?;
    let delayed = Delayed {
        rule: "{this} deals X damage to target creature an opponent controls equal to the amassed Army's power."
            .into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetPermanent {
            filter: cx.filters.first()?.clone(),
            min: 1,
            max: 1,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}

/// Deals damage equal to the amassed Army's current power (or its last-known power if it left the battlefield).
fn damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let army = ObjId(cx.args.first()?.parse().ok()?);
    let zcc: u32 = cx.args.get(1)?.parse().ok()?;
    let lki_power: i32 = cx.args.get(2)?.parse().ok()?;
    let amount = if game.obj(army).zone == Zone::Battlefield && game.obj(army).zcc == zcc {
        game.power_toughness(army).0
    } else {
        lki_power
    };
    deal_damage(game, cx.source_id(), Target::Obj(target), amount, false);
    Some(())
}
