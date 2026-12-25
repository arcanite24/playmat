//! Moonlit Meditation: "Enchant artifact or creature you control. The first time you would create one or more tokens
//! each turn, you may instead create that many tokens that are copies of enchanted permanent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "MoonlitMeditation.MoonlitMeditationEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)];

const KEY: &str = "moonlit_meditation_used";

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount > 0 && game.get_turn_watch(KEY, cx.source) == 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    if game.get_turn_watch(KEY, cx.source) > 0 {
        return Some(false);
    }
    game.inc_turn_watch(KEY, cx.source, 1);
    let Some((attached, zcc)) = game.obj(cx.source).attached_to else {
        return Some(false);
    };
    if game.obj(attached).zone != Zone::Battlefield || game.obj(attached).zcc != zcc {
        return Some(false);
    }
    let name = game.obj(attached).name().to_string();
    let msg = format!("Replace the tokens with copies of {name}?");
    if !choose_use(game, d, cx.controller, &msg)? {
        return Some(false);
    }
    let amount = ev.amount.max(0) as u32;
    token_copy_modified(game, d, attached, cx.controller, amount, &|_| {});
    if d.stopped() {
        return None;
    }
    Some(true)
}
