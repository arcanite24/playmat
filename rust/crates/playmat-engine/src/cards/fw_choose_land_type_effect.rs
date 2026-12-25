//! `ChooseLandTypeEffect(outcome)`: "choose a land type" (Shimmer, Traveler's Cloak).

use super::*;

const LAND_TYPES: &[&str] = &[
    "Forest",
    "Island",
    "Mountain",
    "Plains",
    "Swamp",
    "Cave",
    "Desert",
    "Dimension",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Reef",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

pub const HANDLERS: &[Handler] = &[Handler::effect("ChooseLandTypeEffect", apply).args(&["text"])];

/// Asks the controller to choose a land type and stores it on the source object.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let choices: Vec<String> = LAND_TYPES.iter().map(|s| (*s).to_string()).collect();
    let q = Query::Choice { message: "Choose land type".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    let name = game.obj(src).name().to_string();
    if log::kept(game) {
        log::inform(game, format!("{name}: {} has chosen {chosen}", log::player(you)));
    }
    let o = game.obj_mut(src);
    o.add_info("chosen type", &format!("Chosen type: {chosen}"));
    o.chosen_type = Some(chosen);
    Some(())
}
