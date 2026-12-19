//! Puca's Eye: "When this artifact enters, draw a card, then choose a color. This artifact becomes the chosen color.
//! {3}, {T}: Draw a card. Activate only if there are five colors among permanents you control."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("PucasEye.PucasEyeCondition", five_colors),
    Handler::effect("PucasEye.PucasEyeConditionEffect", apply),
];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// `ColorsAmongControlledPermanentsCount.ALL_PERMANENTS.calculate(game, source, null) == 5`
fn five_colors(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut seen: Vec<Color> = Vec::new();
    for o in game.battlefield.iter().copied() {
        if game.obj(o).controller != you {
            continue;
        }
        for c in game.colors(o) {
            if !seen.contains(&c) {
                seen.push(c);
            }
        }
    }
    seen.len() == 5
}

/// `ChoiceColor(true)` ("Choose color"), inform players, then `{this}` becomes the chosen color
/// (`BecomesColorTargetEffect(color, false, Duration.Custom)`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = NAMES.iter().map(|n| (*n).to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let k = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(k) = NAMES.iter().position(|n| *n == t) {
                    break k;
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
        let line = format!(
            "{}: {} chooses {}",
            log::object(game, cx.source_id()),
            log::player(you),
            NAMES[k].to_lowercase()
        );
        log::inform(game, line);
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let (id, zcc) = cx.source;
    game.color_overrides.push((id, zcc, vec![Color::ALL[k]], false, false));
    Some(())
}
