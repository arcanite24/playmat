//! Memory Vampire: "Flying. Whenever Memory Vampire deals combat damage to a player, any number of target players
//! each mill that many cards. Then you may collect evidence 9. When you do, you may cast target nonland card from
//! defending player's graveyard without paying its mana cost."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("MemoryVampire.MemoryVampireEffect", apply)];

/// Offers to collect evidence 9 if able; when paid, queues the reflexive trigger targeting a nonland card in the
/// defending player's graveyard to cast without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cost = CostDef::CollectEvidenceCost { amount: 9 };
    if !can_pay_cost(game, you, cx.source_id(), &cost) {
        return Some(());
    }
    if !choose_use(game, d, you, "Collect evidence 9?")? {
        return Some(());
    }
    let paid = pay_cost(game, d, you, cx.source_id(), &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        return Some(());
    }
    let effect = EffectDef::MayCastTargetCardEffect { any_mana: false, free: true, then_exile: false };
    let filter: crate::card::Filter = serde_json::from_value(serde_json::json!([
        {"p": "not", "x": {"p": "type", "t": "LAND"}},
        {"p": "owner", "who": "opponent"},
    ]))
    .ok()?;
    let target = crate::card::TargetDef::TargetCardInGraveyard {
        filter,
        min: 1,
        max: 1,
        single: false,
        max_x: false,
        x_count: false,
        count: None,
        permanents: None,
        exiled: None,
    };
    let delayed = Delayed {
        rule: "You may cast target nonland card from defending player's graveyard without paying its mana cost.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
