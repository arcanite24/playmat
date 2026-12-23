//! Empowered Autogenerator: "{T}: Put a charge counter on Empowered Autogenerator. Add X mana of any one color,
//! where X is the number of charge counters on Empowered Autogenerator." (`EmpoweredAutogeneratorManaEffect`)

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[Handler::mana(
    "EmpoweredAutogenerator.EmpoweredAutogeneratorManaEffect",
    net,
    produce,
)];

fn net(game: &Game, cx: &ManaCx) -> Mana {
    let n = (game.obj(cx.source).counter("charge").max(0) as u32).saturating_add(1);
    Mana { colored: [n; 5], ..Mana::default() }
}

fn produce(game: &mut Game, d: &mut dyn Decider, cx: &ManaCx) -> Option<Mana> {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return Some(Mana::default());
    }
    add_counters_by(game, cx.source, "charge", 1, Some(cx.seat));
    let n = game.obj(cx.source).counter("charge").max(0) as u32;
    if n == 0 {
        return Some(Mana::default());
    }
    let c = any_color_asking(game, d, cx.seat, cx.unpaid, "Choose a color to add mana of that color")?;
    Some(Mana::of(c, n))
}
