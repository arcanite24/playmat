//! World War Hulk:
//! - I: "The next red or green creature spell you cast this turn can be cast without paying its mana cost."
//! - II: "Put three +1/+1 counters on target creature you control."
//! - III: "Choose target creature you control. Until end of turn, double its power and toughness and it gains trample."

use super::*;
use crate::state::ResolvedStatic;

const COST_HANDLER: &str = "WorldWarHulk.WorldWarHulkCastWithoutManaEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("WorldWarHulk.WorldWarHulkEffect", apply),
    Handler::cost(
        "WorldWarHulk.WorldWarHulkCastWithoutManaEffect",
        CostKind::Set,
        applies,
        clear_cost,
    ),
];

/// Counts how many red or green creature spells `seat` has cast so far this turn.
fn rg_creatures_cast_this_turn(game: &Game, seat: Seat) -> usize {
    game.watch
        .spells
        .iter()
        .filter(|s| {
            s.caster == seat
                && s.creature
                && {
                    let cols = game.colors(s.card);
                    cols.contains(&Color::R) || cols.contains(&Color::G)
                }
        })
        .count()
}

/// Registers an end-of-turn cost-setting effect that makes the controller's next red or green creature spell free.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = rg_creatures_cast_this_turn(game, you);
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(COST_HANDLER)).ok()?;
    let ts = game.timestamp();
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let r = ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp: ts,
        targets: Vec::new(),
        until_turn_of: None,
        lasting: false,
    };
    game.card_statics.push(r);
    game.static_amounts.push((cx.source_id(), ts, count as i32));
    Some(())
}

/// Matches the controller's red or green creature spells only while no new one has been cast since chapter I resolved.
fn applies(game: &Game, cx: &StaticCx, cost_cx: &CostCx) -> bool {
    if cost_cx.ability.is_some() || cost_cx.seat != cx.controller {
        return false;
    }
    if !cost_cx.face.types.contains(&CardType::Creature) {
        return false;
    }
    if !cost_cx.face.colors.contains(&Color::R) && !cost_cx.face.colors.contains(&Color::G) {
        return false;
    }
    rg_creatures_cast_this_turn(game, cx.controller) as i32 == cx.left(game, 0)
}

/// Sets the spell's mana cost to zero (which also clears X, matching CR 107.3b).
fn clear_cost(_game: &Game, _cx: &StaticCx, _cost_cx: &CostCx, cost: &mut ManaCost) {
    *cost = ManaCost::default();
}
