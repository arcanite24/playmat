//! Prismatic Strands: "Prevent all damage that sources of the color of your choice would deal this turn."

use super::*;
use crate::state::ResolvedStatic;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PrismaticStrands.PrismaticStrandsEffect", apply),
    Handler::replacement(
        "PrismaticStrands.PrismaticStrandsPreventionEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        prev_applies,
        prev_replace,
    ),
];

/// Prompts the controller to choose a color and installs a turn-long prevention effect for sources of that color.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let codes = ["W", "U", "B", "R", "G"];
    let choices: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose a color".into(), choices };
    let idx = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(t) => {
                if let Some(i) = names.iter().position(|n| *n == t) {
                    break i;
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
            "{}: {} has chosen sources of the color {}",
            log::object(game, cx.source_id()),
            log::player(cx.controller()),
            names[idx]
        );
        log::inform(game, line);
    }
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": "PrismaticStrands.PrismaticStrandsPreventionEffect",
        "args": [codes[idx]],
    }))
    .ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp,
        targets: Vec::new(),
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

/// Applies when preventable damage is dealt by a source sharing the chosen color.
fn prev_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    let color = match cx.args.first().map(|s| s.as_str()) {
        Some("W") => Color::W,
        Some("U") => Color::U,
        Some("B") => Color::B,
        Some("R") => Color::R,
        Some("G") => Color::G,
        _ => return false,
    };
    ev.source.is_some_and(|s| game.colors(s).contains(&color))
}

/// Prevents all damage from the event.
fn prev_replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
