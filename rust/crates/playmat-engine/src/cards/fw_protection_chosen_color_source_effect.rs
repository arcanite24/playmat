//! ProtectionChosenColorSourceEffect: "{this} has protection from the chosen color." (Layer 6).

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ProtectionChosenColorSourceEffect",
    affects,
    Layer::Ability(protection),
)];

/// Reads the color recorded by ChooseColorEffect on this permanent's info lines.
fn chosen_color(game: &Game, source: ObjId) -> Option<Color> {
    let (_, text) = game.obj(source).info.iter().find(|(k, _)| k == "chosen color")?;
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let idx = names.iter().position(|n| text.contains(&format!("Chosen color: {n}")))?;
    Some(Color::ALL[idx])
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source && game.obj(cx.source).zone == Zone::Battlefield
}

fn protection(game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    let Some(c) = chosen_color(game, cx.source) else {
        return Vec::new();
    };
    vec![AbilityDef::ProtectionFromColorAbility { c }]
}
