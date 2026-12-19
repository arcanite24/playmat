//! Hall of Gemstone: "At the beginning of each player's upkeep, that player chooses a color. Until end of turn, lands tapped for mana produce mana of the chosen color instead of any other color."

use super::*;
use crate::card::{Color, Mana};

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HallOfGemstone.HallOfGemstoneEffect",
    &[EventType::TappedForMana],
    applies,
    replace,
)
.on_start(choose_color)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// `init`: the player whose upkeep began chooses a color, stored as a WUBRG index via `cx.set_left`.
fn choose_color(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let chooser = cx.target_player(0).or(game.active).unwrap_or(cx.controller);
    let choices: Vec<String> = NAMES.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let k = loop {
        match ask(game, d, chooser, &q) {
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
    cx.set_left(game, k as i32);
    Some(cx.targets.to_vec())
}

/// `TAPPED_FOR_MANA` of any land.
fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|l| game.has_type(l, CardType::Land))
}

/// Converts colored mana produced by the land into the chosen color, leaving colorless mana unchanged.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let idx = cx.left(game, -1);
    if !(0..5).contains(&idx) {
        return false;
    }
    if let Some(m) = ev.mana.as_mut() {
        let colored: u32 = m.colored.iter().sum();
        let colorless = m.colorless;
        *m = Mana::of(Color::ALL[idx as usize], colored);
        m.colorless = colorless;
    }
    false
}
