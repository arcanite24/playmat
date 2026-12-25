//! Stone Idol Trap: "Stone Idol Trap costs {1} less to cast for each attacking creature. Create a 6/12 colorless
//! Construct artifact creature token with trample. Exile it at the beginning of your next end step."

use super::*;
use crate::card::ManaCost;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[
    Handler::cost(
        "StoneIdolTrap.StoneIdolTrapCostReductionEffect",
        CostKind::Reduce,
        is_this_spell,
        reduce_by_attackers,
    )
    .in_any_zone(),
    Handler::effect("StoneIdolTrap.StoneIdolTrapEffect", apply).tokens(&["StoneIdolToken"]),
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
    let created: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !before.contains(id) && game.obj(*id).token && game.obj(*id).controller == you)
        .map(|id| (id, game.obj(id).zcc))
        .collect();
    if !created.is_empty() {
        let delayed = Delayed {
            rule: "At the beginning of your next end step, sacrifice those tokens.".into(),
            sacrifice: created,
            warp_exile: Vec::new(),
            effects: Vec::new(),
            source_zcc: 0,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_your_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
