//! Sunbird Standard // Sunbird Effigy: "{T}: Add one mana of any color. Craft with one or more {5}. Sunbird
//! Effigy's power and toughness are each equal to the number of colors among the exiled cards used to craft it.
//! {T}: For each color among the exiled cards used to craft Sunbird Effigy, add one mana of that color."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[
    Handler::value("SunbirdStandard.SunbirdEffigyValue", color_count),
    Handler::mana("SunbirdStandard.SunbirdEffigyEffect", net_mana, produce_mana),
];

fn crafted_colors(game: &Game, source: ObjId) -> [bool; 5] {
    let mut cols = [false; 5];
    let zcc = game.obj(source).zcc;
    for &c in game.exile.iter() {
        if game.obj(c).exiled_with == Some((source, zcc)) {
            for color in game.colors(c) {
                cols[color.index()] = true;
            }
        }
    }
    cols
}

fn color_count(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    if game.obj(source).zone != Zone::Battlefield {
        return 0;
    }
    crafted_colors(game, source).into_iter().filter(|&b| b).count() as i32
}

fn compute_mana(game: &Game, source: ObjId) -> Mana {
    let cols = crafted_colors(game, source);
    let mut m = Mana::default();
    for (i, &has) in cols.iter().enumerate() {
        if has {
            m.colored[i] = 1;
        }
    }
    m
}

fn net_mana(game: &Game, cx: &ManaCx) -> Mana {
    compute_mana(game, cx.source)
}

fn produce_mana(game: &mut Game, _d: &mut dyn Decider, cx: &ManaCx) -> Option<Mana> {
    Some(compute_mana(game, cx.source))
}
