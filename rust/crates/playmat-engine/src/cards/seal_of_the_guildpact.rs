//! Seal of the Guildpact: "As Seal of the Guildpact enters, choose two colors. Each spell you cast costs {1} less
//! to cast for each of the chosen colors it is."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("SealOfTheGuildpact.SealOfTheGuildpactChooseColorEffect", apply)];

const COLOR_NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

fn choose_color_from(game: &mut Game, d: &mut dyn Decider, seat: Seat, choices: &[String]) -> Option<String> {
    let q = Query::Choice { message: "Choose color".into(), choices: choices.to_vec() };
    loop {
        match ask(game, d, seat, &q) {
            Answer::Text(t) if choices.iter().any(|c| c == &t) => return Some(t),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
}

/// Prompts the controller to choose two distinct colors as Seal of the Guildpact enters, recording them on the
/// permanent's marks and info.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let first_choices: Vec<String> = COLOR_NAMES.iter().map(|n| n.to_string()).collect();
    let color1 = choose_color_from(game, d, you, &first_choices)?;
    let second_choices: Vec<String> =
        COLOR_NAMES.iter().filter(|n| **n != color1).map(|n| n.to_string()).collect();
    let color2 = choose_color_from(game, d, you, &second_choices)?;
    if log::kept(game) {
        log::inform(
            game,
            format!("{}: {} has chosen {} and {}.", log::object(game, src), log::player(you), color1, color2),
        );
    }
    let o = game.obj_mut(src);
    o.marks.retain(|m| !m.starts_with("chosen color1 ") && !m.starts_with("chosen color2 "));
    o.marks.push(format!("chosen color1 {color1}"));
    o.marks.push(format!("chosen color2 {color2}"));
    o.add_info("chosen colors", &format!("Chosen colors: {color1} and {color2}"));
    Some(())
}
