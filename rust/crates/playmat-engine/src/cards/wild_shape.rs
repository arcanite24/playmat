//! Wild Shape: "Choose one. Until end of turn, target creature you control has that base power and toughness, becomes
//! that creature type, and gains that ability.
//! - 1/3 Turtle with hexproof.
//! - 1/5 Spider with reach.
//! - 3/3 Elephant with trample."

use super::*;
use crate::card::AbilityDef;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("WildShape.WildShapeEffect", apply).args(&["int", "int", "text", "text"])];

/// Until end of turn (as the engine's end-of-turn type/ability/PT changes keep it): layer 4 removes all creature
/// types and adds `Human` (matching XMage's `WildShape.java:102`, which adds `SubType.HUMAN` instead of `this.subType`),
/// layer 6 adds the mode's keyword ability, and layer 7b sets the base power and toughness.
fn apply(game: &mut Game, _: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(o) = cx.obj(0).filter(|o| game.obj(*o).zone == Zone::Battlefield) else { return Some(()) };
    let power = cx.arg_int(0).unwrap_or(0);
    let toughness = cx.arg_int(1).unwrap_or(0);
    let ability = match cx.args.get(3).map(|s| s.trim()) {
        Some("HexproofAbility.getInstance()") => Some(AbilityDef::HexproofAbility),
        Some("ReachAbility.getInstance()") => Some(AbilityDef::ReachAbility),
        Some("TrampleAbility.getInstance()") => Some(AbilityDef::TrampleAbility),
        _ => None,
    };
    let old = game.obj(o).def.clone();
    let mut def = (*old).clone();
    def.subtypes.retain(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()));
    def.all_creature_types = false;
    // Matches XMage's WildShape.java line 102: `permanent.addSubType(game, SubType.HUMAN);`
    def.subtypes.push("Human".into());
    if let Some(ab) = ability {
        if !def.abilities.contains(&ab) {
            def.abilities.push(ab);
        }
    }
    def.remove_pt_cda();
    def.power = power;
    def.toughness = toughness;
    let (zcc, at) = (game.obj(o).zcc, game.timestamp());
    game.base_pt_until_eot.push((o, zcc, power, toughness, at));
    let ob = game.obj_mut(o);
    ob.creature_types = None;
    if ob.until_end_of_turn_def.is_none() {
        ob.until_end_of_turn_def = Some(old);
    }
    ob.def = Arc::new(def);
    Some(())
}
