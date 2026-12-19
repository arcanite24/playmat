//! Mutated Cultist: "Devoid. When you cast this spell, remove all counters from up to one target permanent or
//! opponent. The next spell you cast this turn costs {1} less to cast for each counter removed this way. Deathtouch."

use super::*;
use crate::card::ManaCost;
use crate::state::ResolvedStatic;

const REDUCE_HANDLER: &str = "MutatedCultist.MutatedCultistSpellsCostReductionEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MutatedCultist.MutatedCultistEffect", apply),
    Handler::cost(REDUCE_HANDLER, CostKind::Reduce, applies, reduce),
];

/// Removes all counters from the targeted permanent or opponent, then registers a one-use cost reduction static for
/// the next spell the controller casts this turn if at least one counter was removed.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let removed = match cx.target(0) {
        Some(Target::Player(p)) => {
            let n: i32 = game.player(p).counters.iter().filter(|(_, v)| *v > 0).map(|(_, v)| *v).sum();
            game.player_mut(p).counters.clear();
            n
        }
        Some(Target::Obj(o)) if game.obj(o).zone == Zone::Battlefield => {
            let n: i32 = game.obj(o).counters.iter().filter(|(_, v)| *v > 0).map(|(_, v)| *v).sum();
            game.obj_mut(o).counters.clear();
            n
        }
        Some(Target::Obj(_)) | None => 0,
    };
    if removed > 0 {
        let handler: StaticHandler = serde_json::from_value(serde_json::json!(REDUCE_HANDLER)).ok()?;
        let cast_before = game.player(you).spells_cast;
        let effect = EffectDef::CardStatic {
            handler,
            args: vec![removed.to_string(), cast_before.to_string()],
            effects: Vec::new(),
            filters: Vec::new(),
            abilities: Vec::new(),
        };
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect,
            source: cx.source_id(),
            controller: you,
            timestamp,
            targets: Vec::new(),
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}

/// Applies to the controller's spells until another spell has been cast after the effect started.
fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    let Some(cast_before) = cx.args.get(1).and_then(|s| s.parse::<u32>().ok()) else {
        return false;
    };
    if game.player(cx.controller).spells_cast > cast_before {
        return false;
    }
    of.ability.is_none() && of.seat == cx.controller
}

/// Reduces the generic mana cost by the number of counters removed.
fn reduce(_game: &Game, cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    let n = cx.arg_int(0).unwrap_or(0).max(0) as u32;
    cost.generic = cost.generic.saturating_sub(n);
}
