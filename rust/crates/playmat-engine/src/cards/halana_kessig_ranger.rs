//! Halana, Kessig Ranger: "Reach. Whenever another creature you control enters, you may pay {2}. When you do, that
//! creature deals damage equal to its power to target creature. Partner"

use super::*;
use crate::card::TargetDef;

const DAMAGE: &str = "HalanaKessigRanger.HalanaKessigRangerDamageEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HalanaKessigRanger.HalanaKessigRangerTriggerEffect", apply),
    Handler::effect(DAMAGE, damage),
];

/// Fires the reflexive triggered ability carrying the entering creature's id and zone-change count.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(entered) = cx.obj(0) else { return Some(()) };
    let entered_zcc = game.obj(entered).zcc;
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": DAMAGE,
        "args": [entered.0.to_string(), entered_zcc.to_string()]
    }))
    .ok()?;
    let filter = Filter::of(vec![Pred::Type { t: CardType::Creature }]);
    let delayed = Delayed {
        rule: "That creature deals damage equal to its power to target creature.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetPermanent {
            filter,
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

/// Deals damage equal to the remembered creature's power (or LKI power if it left) to the targeted creature.
fn damage(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0).filter(|&o| game.obj(o).zone == Zone::Battlefield) else {
        return Some(());
    };
    let entered_id = ObjId(cx.args.first()?.parse().ok()?);
    let entered_zcc: u32 = cx.args.get(1)?.parse().ok()?;
    let o = game.obj(entered_id);
    let power = if o.zone == Zone::Battlefield && o.zcc == entered_zcc {
        if !game.has_type(entered_id, CardType::Creature) {
            return Some(());
        }
        game.power_toughness(entered_id).0
    } else if o.def.types.contains(&CardType::Creature) {
        o.power_lki.unwrap_or(o.def.power)
    } else {
        return Some(());
    };
    deal_damage(game, entered_id, Target::Obj(target), power, false);
    Some(())
}
