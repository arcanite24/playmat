//! Faith's Shield: "Target permanent you control gains protection from the color of your choice until end of turn.
//! Fateful hour: If you have 5 or less life, instead you and each permanent you control gain protection from the
//! color of your choice until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FaithsShield.FaithsShieldEffect", apply)];

const COLOR_NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

fn choose_prot_color(game: &mut Game, d: &mut dyn Decider, seat: Seat, message: &str) -> Option<(Color, &'static str)> {
    let choices: Vec<String> = COLOR_NAMES.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: message.into(), choices };
    loop {
        match ask(game, d, seat, &q) {
            Answer::Text(t) => {
                if let Some(i) = COLOR_NAMES.iter().position(|n| *n == t) {
                    return Some((Color::ALL[i], COLOR_NAMES[i]));
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    if game.player(controller).life > 5 {
        let (color, _) = choose_prot_color(game, d, controller, "Choose a color to gain protection against it")?;
        let ability = AbilityDef::ProtectionFromColorAbility { c: color };
        for o in cx.objs(0) {
            if game.obj(o).zone == Zone::Battlefield {
                grant(game, o, &ability);
            }
        }
        return Some(());
    }
    let (color, name) = choose_prot_color(game, d, controller, "Choose color")?;
    if log::kept(game) {
        log::inform(
            game,
            format!("{}: {} has chosen {}", log::object(game, cx.source_id()), log::player(controller), name),
        );
    }
    let ability = AbilityDef::ProtectionFromColorAbility { c: color };
    for id in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.obj(id).controller == controller {
            grant(game, id, &ability);
        }
    }
    game.eot_effects.push((
        EffectDef::GainAbilityControllerEffect {
            ability: Box::new(ability),
            until_end_of_turn: true,
            until_your_next_turn: false,
        },
        controller,
        cx.source_id(),
    ));
    Some(())
}
