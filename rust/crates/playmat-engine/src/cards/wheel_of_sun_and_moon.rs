//! Wheel of Sun and Moon: "If a card would be put into enchanted player's graveyard from anywhere, instead that
//! card is revealed and put on the bottom of that player's library." (`WheelOfSunAndMoonEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "WheelOfSunAndMoon.WheelOfSunAndMoonEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(id) = ev.target else { return false };
    let o = game.obj(id);
    if o.token {
        return false;
    }
    game.attached_player(cx.source) == Some(o.owner)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        let from = ev.from.unwrap_or_else(|| game.obj(id).zone);
        let zcc = game.obj(cx.source).zcc;
        game.revealed.push(crate::state::Revealed {
            source: cx.source,
            zcc,
            paren: false,
            cards: vec![(id, from)],
        });
    }
    ev.to = Some(Zone::Library);
    false
}
