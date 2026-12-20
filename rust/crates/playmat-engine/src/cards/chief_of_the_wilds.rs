//! Chief of the Wilds: "Menace. Whenever another Wolf you control enters, put two +1/+1 counters on Chief of the
//! Wilds. If an ability of another Wolf or battle you control triggers, that ability triggers an additional time."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ChiefOfTheWilds.ChiefOfTheWildsEffect",
    &[EventType::NumberOfTriggers],
    applies,
    replace,
)];

/// Matches a battle you control or another Wolf you control (on the battlefield or via LKI in graveyard/exile).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(s) = ev.source else { return false };
    let o = game.obj(s);
    if o.controller != cx.controller {
        return false;
    }
    let (is_battle, is_wolf) = match o.zone {
        Zone::Battlefield => (game.has_type(s, CardType::Battle), game.has_subtype(s, "Wolf")),
        Zone::Graveyard | Zone::Exile => {
            let def = o.lki_def.as_ref().unwrap_or(&o.def);
            (def.is(CardType::Battle), def.has_subtype("Wolf"))
        }
        _ => return false,
    };
    is_battle || (is_wolf && s != cx.source)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(1);
    false
}
