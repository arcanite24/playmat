//! The Golden Throne: "If you would lose the game, instead exile The Golden Throne and your life total becomes 1."
//! (`TheGoldenThroneEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "TheGoldenThrone.TheGoldenThroneEffect",
    &[EventType::Loses],
    applies,
    replace,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    game.move_to(cx.source, Zone::Exile);
    super::set_player_life_source_effect::set_life(game, ev.player, 1);
    true
}
