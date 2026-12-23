//! Vigor Mortis: "Return target creature card from your graveyard to the battlefield. If {G} was spent to cast Vigor
//! Mortis, that creature enters the battlefield with an additional +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "VigorMortis.VigorMortisReplacementEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    if cx.left(game, 1) <= 0 || game.obj(cx.source).spent_colors[4] == 0 {
        return false;
    }
    matches!(cx.targets.first(), Some((Target::Obj(o), zcc)) if *o == id && game.obj(id).zcc <= zcc + 1)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.set_left(game, 0);
    add_counters_by(game, id, "+1/+1", 1, Some(cx.controller));
    false
}
