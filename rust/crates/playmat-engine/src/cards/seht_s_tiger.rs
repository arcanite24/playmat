//! Seht's Tiger: "Flash. When Seht's Tiger enters, you gain protection from the color of your choice until end of
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SehtsTiger.SehtsTigerEffect", apply)];

const COLOR_NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Prompts the controller to choose a color and grants them protection from that color until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = COLOR_NAMES.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let (color, name) = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(i) = COLOR_NAMES.iter().position(|n| *n == t) {
                    break (Color::ALL[i], COLOR_NAMES[i]);
                }
            }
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
            format!("{}: {} has chosen {}", log::object(game, cx.source_id()), log::player(you), name),
        );
    }
    let ability = AbilityDef::ProtectionFromColorAbility { c: color };
    game.eot_effects.push((
        EffectDef::GainAbilityControllerEffect {
            ability: Box::new(ability),
            until_end_of_turn: true,
            until_your_next_turn: false,
        },
        you,
        cx.source_id(),
    ));
    Some(())
}
