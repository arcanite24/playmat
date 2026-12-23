//! Jenson Carthalion, Druid Exile: "Whenever you cast a multicolored spell, scry 1. If that spell was all colors,
//! create a 4/4 white Angel creature token with flying and vigilance. {5}, {T}: Add {W}{U}{B}{R}{G}."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("JensonCarthalionDruidExile.JensonCarthalionDruidExileCondition", cond)];

fn cond(game: &Game, _you: Seat, _src: ObjId) -> bool {
    let Some(spell) = game.resolving_item.as_ref().and_then(|i| i.cast_spell) else {
        return false;
    };
    let colors = game.colors(spell);
    Color::ALL.iter().all(|c| colors.contains(c))
}
