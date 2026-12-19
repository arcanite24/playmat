//! Essence of the Wild: "Creatures you control enter the battlefield as a copy of Essence of the Wild."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "EssenceOfTheWild.EssenceOfTheWildEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)];

/// A creature entering under your control while Essence of the Wild is on the battlefield (its own entry is skipped by
/// `own_entering`).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|t| {
        t != cx.source && game.obj(t).controller == cx.controller && game.has_type(t, CardType::Creature)
    })
}

/// Makes the entering creature a copy of Essence of the Wild's copiable values.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let Some(t) = ev.target else { return false };
    let copy = game.obj(cx.source).copiable();
    let o = game.obj_mut(t);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    false
}
