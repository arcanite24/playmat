//! Pol Jamaar, Illusionist: "When Pol Jamaar, Illusionist enters, choose a creature type. Draw a card for each
//! creature you control of that type."

use super::gain_all_creature_types_attached_effect::CREATURE_TYPES;
use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PolJamaarIllusionist.PolJamaarIllusionistEffect", apply)];

/// Prompts the controller to choose a creature type, then draws a card for each creature they control of that type.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let choices: Vec<String> = CREATURE_TYPES.iter().map(|s| (*s).to_string()).collect();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, controller, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    log::inform(game, format!("{} chooses {chosen}", log::player(controller)));
    let amount = game
        .battlefield
        .iter()
        .filter(|id| {
            game.obj(**id).controller == controller
                && game.has_type(**id, CardType::Creature)
                && game.has_subtype(**id, &chosen)
        })
        .count();
    if amount > 0 {
        draw(game, controller, amount);
    }
    Some(())
}
