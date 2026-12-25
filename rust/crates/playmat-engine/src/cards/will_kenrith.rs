//! Will Kenrith: "-2: Target player draws two cards. Until your next turn, instant, sorcery, and planeswalker spells
//! that player casts cost {2} less to cast."

use super::*;
use crate::state::ResolvedStatic;

const COST_STATIC: &str = "WillKenrith.WillKenrithCostReductionStatic";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WillKenrith.WillKenrithCostReductionEffect", apply),
    Handler::cost(COST_STATIC, CostKind::Reduce, applies, reduce),
];

/// Registers a cost-reduction static lasting until the controller's next turn for the targeted player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": COST_STATIC})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp,
        targets: vec![(Target::Player(player), 0)],
        until_turn_of: Some(cx.controller()),
        lasting: false,
    });
    Some(())
}

fn applies(_game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() || cx.target_player(0) != Some(of.seat) {
        return false;
    }
    of.face.types.iter().any(|t| {
        matches!(t, CardType::Instant | CardType::Sorcery | CardType::Planeswalker)
    })
}

fn reduce(_game: &Game, _cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(2);
}
