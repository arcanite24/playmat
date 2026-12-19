//! Illusionary Presence: "Cumulative upkeep {U}. At the beginning of your upkeep, choose a land type. This creature
//! gains landwalk of the chosen type until end of turn."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect("IllusionaryPresence.IllusionaryPresenceEffect", apply)];

/// Asks the controller to choose a basic land type and grants this creature the matching landwalk until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> =
        ["Forest", "Island", "Mountain", "Plains", "Swamp"].iter().map(|c| c.to_string()).collect();
    let q = Query::Choice { message: "Choose a basic land type".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if log::kept(game) {
        log::inform(
            game,
            format!("{}:  Chosen basic land type is {}", game.obj(cx.source_id()).name(), chosen),
        );
    }
    let ability = match chosen.as_str() {
        "Plains" => AbilityDef::PlainswalkAbility,
        "Island" => AbilityDef::IslandwalkAbility,
        "Swamp" => AbilityDef::SwampwalkAbility,
        "Mountain" => AbilityDef::MountainwalkAbility,
        "Forest" => AbilityDef::ForestwalkAbility,
        _ => return Some(()),
    };
    if cx.source_on_battlefield(game) {
        Arc::make_mut(&mut game.grants).push(Grant {
            target: cx.source_id(),
            zcc: cx.source.1,
            ability,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    Some(())
}
