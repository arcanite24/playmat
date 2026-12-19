//! Corrupted Grafstone: "Corrupted Grafstone enters tapped. {T}: Choose a color of a card in your graveyard. Add one
//! mana of that color."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] =
    &[Handler::mana("CorruptedGrafstone.CorruptedGrafstoneManaEffect", net, produce)];

/// Colors present among cards in the player's graveyard.
fn graveyard_colors(game: &Game, seat: Seat) -> Vec<Color> {
    let mut colors = Vec::new();
    for &c in &game.player(seat).graveyard {
        let cs = game.colors(c);
        for color in Color::ALL {
            if cs.contains(&color) && !colors.contains(&color) {
                colors.push(color);
            }
        }
    }
    colors
}

fn net(game: &Game, cx: &ManaCx) -> Mana {
    let mut m = Mana::default();
    for c in graveyard_colors(game, cx.seat) {
        m.colored[c.index()] = 1;
    }
    m
}

fn produce(game: &mut Game, d: &mut dyn Decider, cx: &ManaCx) -> Option<Mana> {
    let colors = graveyard_colors(game, cx.seat);
    if colors.is_empty() {
        return Some(Mana::default());
    }
    let unpaid = cx.unpaid.clone();
    let chosen = mana_type_among(game, d, cx.seat, &unpaid, &colors, false, false)?;
    Some(match chosen {
        Some(c) => Mana::of(c, 1),
        None => Mana::default(),
    })
}
