//! Tarnation Vista: "{1}, {T}: For each color among monocolored permanents you control, add one mana of that color."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[Handler::mana("TarnationVista.TarnationVistaEffect", net, produce)];

fn compute(game: &Game, cx: &ManaCx) -> Mana {
    let mut mana = Mana::default();
    for &id in game.battlefield.iter() {
        if game.obj(id).phased_out || game.obj(id).controller != cx.seat {
            continue;
        }
        let cols = game.colors(id);
        if cols.len() == 1 {
            mana.colored[cols[0].index()] = 1;
        }
    }
    mana
}

fn net(game: &Game, cx: &ManaCx) -> Mana {
    compute(game, cx)
}

fn produce(game: &mut Game, _d: &mut dyn Decider, cx: &ManaCx) -> Option<Mana> {
    Some(compute(game, cx))
}
