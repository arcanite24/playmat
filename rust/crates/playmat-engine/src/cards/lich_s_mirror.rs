//! Lich's Mirror: "If you would lose the game, instead shuffle your hand, your graveyard, and all permanents you own
//! into your library, then draw seven cards and your life total becomes 20."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "LichsMirror.LichsMirrorEffect",
    &[EventType::Loses],
    applies,
    replace,
)];

/// Applies when this artifact's controller would lose the game.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

/// Shuffles your hand, graveyard, and all permanents you own into your library, draws seven cards, and sets your life
/// total to 20. Replaces the loss event.
fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    let you = ev.player;
    let mut to_lib: Vec<ObjId> = Vec::new();
    to_lib.extend(game.player(you).hand.iter().copied());
    to_lib.extend(game.player(you).graveyard.iter().copied());
    to_lib.extend(
        game.battlefield
            .iter()
            .copied()
            .filter(|&id| !game.obj(id).phased_out && game.obj(id).owner == you),
    );
    for id in to_lib {
        to_library(game, id, true);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    draw_applied(game, you, 7, &[]);
    super::set_player_life_source_effect::set_life(game, you, 20);
    true
}
