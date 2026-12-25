//! Glyph of Delusion: "Put X glyph counters on target creature that target Wall blocked this turn, where X is the
//! power of that blocked creature. The creature gains 'This creature doesn't untap during your untap step if it has
//! a glyph counter on it' and 'At the beginning of your upkeep, remove a glyph counter from this creature.'"

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[
    Handler::target(
        "GlyphOfDelusion.GlyphOfDelusionSecondTarget",
        "new TargetPermanent(StaticFilters.FILTER_PERMANENT_CREATURE)",
        blocked_by_target_wall,
    ),
    Handler::effect("GlyphOfDelusion.GlyphOfDelusionEffect", apply),
];

fn blocked_by_target_wall(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield || !game.has_type(id, CardType::Creature) {
        return false;
    }
    let Some(wall) = game.chosen_before.iter().find_map(|t| if let Target::Obj(w) = t { Some(*w) } else { None })
    else {
        return true;
    };
    if wall == id {
        return false;
    }
    let wall_zcc = game.obj(wall).zcc;
    let id_zcc = o.zcc;
    game.watch.blocks.iter().any(|&((blk, bz), (att, az))| blk == wall && bz == wall_zcc && att == id && az == id_zcc)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(1) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(target).0;
    if power > 0 {
        put_counters(game, target, "glyph", power, cx.controller());
    }
    let zcc = game.obj(target).zcc;
    let upkeep_remove: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "TriggeredAbility",
        "on": { "e": "step_begins", "step": "upkeep", "who": "you" },
        "effects": [{ "class": "RemoveCounterSourceEffect", "counter": { "name": "glyph", "amount": 1 } }],
        "rule": "At the beginning of your upkeep, remove a glyph counter from this creature.",
    }))
    .ok()?;
    let dont_untap: AbilityDef = serde_json::from_value(serde_json::json!({
        "class": "SimpleStaticAbility",
        "effects": [{
            "class": "ConditionalContinuousEffect",
            "condition": { "c": "source_counter", "name": "glyph", "n": 1 },
            "effect": { "class": "DontUntapInControllersUntapStepSourceEffect" },
        }],
        "rule": "This creature doesn't untap during your untap step if it has a glyph counter on it.",
    }))
    .ok()?;
    let grants = Arc::make_mut(&mut game.grants);
    grants.push(Grant { target, zcc, ability: dont_untap, until_end_of_turn: false, until_turn_of: None });
    grants.push(Grant { target, zcc, ability: upkeep_remove, until_end_of_turn: false, until_turn_of: None });
    Some(())
}
