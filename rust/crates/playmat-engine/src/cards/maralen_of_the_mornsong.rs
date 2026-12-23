//! Maralen of the Mornsong:
//! - "Players can't draw cards."
//! - "At the beginning of each player's draw step, that player loses 3 life, searches their library for a card, puts it
//!   into their hand, then shuffles."

use super::*;
use crate::card::Filter;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("MaralenOfTheMornsong.MaralenOfTheMornsongEffect", Rule::CantDraw(always_true)),
    Handler::effect("MaralenOfTheMornsong.MaralenOfTheMornsongEffect2", draw_step_effect),
];

fn always_true(_game: &Game, _cx: &StaticCx, _seat: Seat) -> bool {
    true
}

fn draw_step_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = game.active else {
        return Some(());
    };
    lose_life(game, player, 3);
    let empty = Filter::default();
    let chosen = search_library(game, d, player, &empty, 0, 1, cx.source_id())?;
    for card in chosen {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Hand);
        }
    }
    let mut lib = game.player(player).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(player).library = lib;
    Some(())
}
