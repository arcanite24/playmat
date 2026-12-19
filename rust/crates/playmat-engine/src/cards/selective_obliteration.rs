//! Selective Obliteration: "Each player chooses a color. Then exile each permanent unless it's colorless or it's only
//! the color its controller chose."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SelectiveObliteration.SelectiveObliterationEffect", apply)];

const COLOR_NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Each player in seat order starting from controller chooses a color, then every permanent that is neither colorless
/// nor solely the color its controller chose is exiled.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut chosen: Vec<Option<Color>> = vec![None; seats];
    let choices: Vec<String> = COLOR_NAMES.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    for offset in 0..seats {
        let seat = (you + offset) % seats;
        if game.player(seat).lost {
            continue;
        }
        let k = loop {
            match ask(game, d, seat, &q) {
                Answer::Text(t) => {
                    if let Some(k) = COLOR_NAMES.iter().position(|n| *n == t) {
                        break k;
                    }
                }
                Answer::Stop => return None,
                _ => {}
            }
        };
        chosen[seat] = Some(Color::ALL[k]);
        let line = format!("{} chooses {}", log::player(seat), COLOR_NAMES[k].to_lowercase());
        log::inform(game, line);
    }
    let to_exile: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            let cols = game.colors(p);
            if cols.is_empty() {
                return false;
            }
            let ctrl = game.obj(p).controller;
            match chosen.get(ctrl).copied().flatten() {
                Some(c) => !(cols.len() == 1 && cols[0] == c),
                None => true,
            }
        })
        .collect();
    for p in to_exile {
        if game.obj(p).zone == Zone::Battlefield {
            game.move_to(p, Zone::Exile);
        }
    }
    Some(())
}
