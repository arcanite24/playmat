//! Stone Idol Trap: "Stone Idol Trap costs {1} less to cast for each attacking creature. Create a 6/12 colorless
//! Construct artifact creature token with trample. Exile it at the beginning of your next end step."

use super::*;
use crate::card::ManaCost;

const SACRIFICE_TOKEN: &str = "StoneIdolTrap.StoneIdolTrapSacrificeTokenEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::cost(
        "StoneIdolTrap.StoneIdolTrapCostReductionEffect",
        CostKind::Reduce,
        is_this_spell,
        reduce_by_attackers,
    )
    .in_any_zone(),
    Handler::effect("StoneIdolTrap.StoneIdolTrapEffect", apply).tokens(&["StoneIdolToken"]),
    Handler::effect(SACRIFICE_TOKEN, sacrifice_token),
];

fn is_this_spell(_game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.card == cx.source
}

fn reduce_by_attackers(game: &Game, _cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    let attackers = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).attacking.is_some() && game.has_type(id, CardType::Creature))
        .count() as u32;
    cost.generic = cost.generic.saturating_sub(attackers);
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let before: Vec<ObjId> = game.battlefield.to_vec();
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    if d.stopped() {
        return None;
    }
    let created: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !before.contains(id) && game.obj(*id).token && game.obj(*id).controller == you)
        .collect();
    if let Some(&tok) = created.first() {
        let tok_zcc = game.obj(tok).zcc;
        let ability: AbilityDef = serde_json::from_value(serde_json::json!({
            "class": "TriggeredAbility",
            "on": {"e": "step_begins", "step": "end", "who": "you"},
            "effects": [{"class": "CardEffect", "handler": SACRIFICE_TOKEN}],
            "rule": "At the beginning of your next end step, sacrifice those tokens."
        }))
        .expect("StoneIdolTrap delayed trigger");
        let mut def = (*game.obj(cx.source_id()).def).clone();
        def.abilities = vec![ability];
        let holder = game.create_obj(Arc::new(def), you, Zone::Command);
        game.obj_mut(holder).trigger_order = (1 << 32) + holder.0 as u64;
        game.delayed_triggers.push(crate::state::DelayedTrigger {
            holder,
            source: cx.source,
            targets: vec![vec![Target::Obj(tok)]],
            target_zcc: vec![vec![tok_zcc]],
            end_of_turn: false,
            until_end_of_next_turn: None,
            until_your_next_turn: None,
            once: true,
        });
    }
    Some(())
}

fn sacrifice_token(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for tok in cx.objs(0) {
        if game.obj(tok).zone == Zone::Battlefield {
            sacrifice(game, tok);
        }
    }
    Some(())
}
