//! Prismatic Ward: "Enchant creature. As Prismatic Ward enters the battlefield, choose a color. Prevent all damage
//! that would be dealt to enchanted creature by sources of the chosen color."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PrismaticWard.PrismaticWardPreventDamageEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Reads the color recorded by `ChooseColorEffect` on this Aura's info lines.
fn chosen_color(game: &Game, aura: ObjId) -> Option<Color> {
    let (_, text) = game.obj(aura).info.iter().find(|(k, _)| k == "chosen color")?;
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let idx = names.iter().position(|n| text.contains(&format!("Chosen color: {n}")))?;
    Some(Color::ALL[idx])
}

/// Preventable damage to the enchanted creature from a source of the chosen color.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let Some(attached) = game.attached(cx.source) else { return false };
    if ev.target != Some(attached) {
        return false;
    }
    let Some(source) = ev.source else { return false };
    let Some(color) = chosen_color(game, cx.source) else { return false };
    game.colors(source).contains(&color)
}

/// Prevents all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
