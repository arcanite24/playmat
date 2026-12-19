//! Prismatic Boon: "Choose a color. X target creatures gain protection from the chosen color until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PrismaticBoon.PrismaticBoonEffect", apply)];

/// Prompts the controller to choose a color and grants protection from it until end of turn to all targets.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let choices: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose a color".into(), choices };
    let color = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(t) => {
                if let Some(i) = names.iter().position(|n| *n == t) {
                    break Color::ALL[i];
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let ability = AbilityDef::ProtectionFromColorAbility { c: color };
    for o in cx.objs(0) {
        if game.obj(o).zone == Zone::Battlefield {
            grant(game, o, &ability);
        }
    }
    Some(())
}
