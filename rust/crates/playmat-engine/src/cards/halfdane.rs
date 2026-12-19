//! Halfdane: "At the beginning of your upkeep, change Halfdane's base power and toughness to the power and toughness
//! of target creature other than Halfdane until the end of your next upkeep."

use super::*;

const PT_HANDLER: &str = "Halfdane.HalfdanePtEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Halfdane.HalfdaneUpkeepEffect", apply),
    Handler::continuous(PT_HANDLER, is_source, Layer::SetPt(set_pt)).until_your_next_turn(),
];

/// Sets Halfdane's base power and toughness to the targeted creature's current power and toughness until your next
/// turn (the engine's closest duration to `Duration.UntilYourNextUpkeepStep`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0).filter(|&o| game.obj(o).zone == Zone::Battlefield) else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (power, toughness) = game.power_toughness(target);
    let handler = serde_json::from_value(serde_json::json!(PT_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: vec![power.to_string(), toughness.to_string()],
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    cx.run_on(game, d, &[effect], vec![Target::Obj(cx.source_id())]);
    Some(())
}

/// Applies to Halfdane while it stays the same permanent.
fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
}

/// Sets the base power and toughness snapshot (layer 7b).
fn set_pt(_game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (cx.arg_int(0).unwrap_or(0), cx.arg_int(1).unwrap_or(0))
}
