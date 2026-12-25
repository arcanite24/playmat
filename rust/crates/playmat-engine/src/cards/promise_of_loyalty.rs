//! Promise of Loyalty: "Each player puts a vow counter on a creature they control and sacrifices the rest.
//! Each of those creatures can't attack you or planeswalkers you control for as long as it has a vow counter on it."

use super::*;
use crate::state::ResolvedStatic;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PromiseOfLoyalty.PromiseOfLoyaltyEffect", apply),
    Handler::restriction(
        "PromiseOfLoyalty.PromiseOfLoyaltyAttackEffect",
        applies_vow,
        &[Restrict::CantAttack(always_true)],
    )
    .lasting(),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut kept: Vec<ObjId> = Vec::new();
    let rule = item_rule(game, cx.item);
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let controlled: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| !game.obj(id).phased_out && game.obj(id).controller == p && game.has_type(id, CardType::Creature))
            .collect();
        if controlled.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &controlled, &controlled, 1, 1, &rule)?;
        if let Some(&creature) = chosen.first() {
            if game.obj(creature).zone == Zone::Battlefield {
                kept.push(creature);
                add_counters_by(game, creature, "vow", 1, Some(p));
            }
        }
    }
    let all_creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Creature))
        .collect();
    let attack_effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": "PromiseOfLoyalty.PromiseOfLoyaltyAttackEffect"
    }))
    .ok()?;
    let src = cx.source_id();
    for c in all_creatures {
        if game.obj(c).zone != Zone::Battlefield {
            continue;
        }
        if kept.contains(&c) {
            let zcc = game.obj(c).zcc;
            let ts = game.timestamp();
            game.card_statics.push(ResolvedStatic {
                effect: attack_effect.clone(),
                source: src,
                controller: you,
                timestamp: ts,
                targets: vec![(Target::Obj(c), zcc)],
                until_turn_of: None,
                lasting: true,
            });
        } else {
            sacrifice(game, c);
        }
    }
    Some(())
}

fn applies_vow(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller != cx.controller
        && game.obj(id).counter("vow") > 0
}

fn always_true(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
