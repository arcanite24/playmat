//! Hallowed Moonlight: "Until end of turn, if a creature would enter the battlefield and it wasn't cast, exile it
//! instead. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HallowedMoonlight.HallowedMoonlightEffect",
    &[EventType::ZoneChange, EventType::CreateToken],
    applies,
    replace,
)];

fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    match ev.kind {
        EventType::ZoneChange => {
            ev.to == Some(Zone::Battlefield)
                && ev.from != Some(Zone::Stack)
                && ev.target.is_some_and(|id| game.has_type(id, CardType::Creature))
        }
        EventType::CreateToken => ev.token.as_ref().is_some_and(|t| t.types.contains(&CardType::Creature)),
        _ => false,
    }
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    match ev.kind {
        EventType::ZoneChange => {
            ev.to = Some(Zone::Exile);
            false
        }
        EventType::CreateToken => true,
        _ => false,
    }
}
