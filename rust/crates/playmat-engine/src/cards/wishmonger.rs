//! Wishmonger: "{2}: Target creature gains protection from the color of its controller's choice until end of turn.
//! Any player may activate this ability."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Wishmonger.WishmongerEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Has the targeted creature's controller choose a color, then grants that creature protection from the chosen color
/// until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(target).controller;
    let choices: Vec<String> = NAMES.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let color = loop {
        match ask(game, d, ctrl, &q) {
            Answer::Text(t) => {
                if let Some(i) = NAMES.iter().position(|n| *n == t) {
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
    if log::kept(game) {
        let name = game.obj(target).def.name.clone();
        log::inform(game, format!("{name}: {} has chosen {}", log::player(ctrl), NAMES[color.index()]));
    }
    let ability = AbilityDef::ProtectionFromColorAbility { c: color };
    grant(game, target, &ability);
    Some(())
}
