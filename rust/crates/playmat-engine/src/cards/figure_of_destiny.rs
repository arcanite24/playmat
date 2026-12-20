//! Figure of Destiny: "{R/W}{R/W}{R/W}: If this creature is a Spirit, it becomes a Kithkin Spirit Warrior with base
//! power and toughness 4/4. {R/W}{R/W}{R/W}{R/W}{R/W}{R/W}: If this creature is a Warrior, it becomes a Kithkin Spirit
//! Warrior Avatar with base power and toughness 8/8, flying, and first strike."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FigureOfDestiny.FigureOfDestinySpiritEffect", spirit),
    Handler::effect("FigureOfDestiny.FigureOfDestinyWarriorEffect", warrior),
];

/// If this permanent is a Spirit, it becomes a Kithkin Spirit Warrior with base power and toughness 4/4.
fn spirit(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) || !game.has_subtype(src, "Spirit") {
        return Some(());
    }
    let at = game.timestamp();
    let o = game.obj_mut(src);
    o.creature_types = Some(["Kithkin", "Spirit", "Warrior"].map(String::from).to_vec());
    o.base_pt = Some((4, 4));
    o.base_pt_at = at;
    Some(())
}

/// If this permanent is a Warrior, it becomes a Kithkin Spirit Warrior Avatar with base power and toughness 8/8,
/// flying, and first strike.
fn warrior(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    if !cx.source_on_battlefield(game) || !game.has_subtype(src, "Warrior") {
        return Some(());
    }
    let at = game.timestamp();
    let o = game.obj_mut(src);
    o.creature_types = Some(["Kithkin", "Spirit", "Warrior", "Avatar"].map(String::from).to_vec());
    o.base_pt = Some((8, 8));
    o.base_pt_at = at;
    let grants = Arc::make_mut(&mut game.grants);
    for ability in [AbilityDef::FlyingAbility, AbilityDef::FirstStrikeAbility] {
        grants.push(Grant { target: src, zcc, ability, until_end_of_turn: false, until_turn_of: None });
    }
    Some(())
}
