//! Raphael, the Muscle: "Double all damage that creatures you control with counters on them would deal. When
//! Raphael enters, create a Mutagen token. Partner--Character select"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "RaphaelTheMuscle.RaphaelTheMuscleReplacementEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// True when the damage source is a creature you control with at least one counter on it (or last known as one).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(s) = ev.source else { return false };
    let o = game.obj(s);
    if o.controller != cx.controller || !super::gratuitous_violence::permanent_or_lki_is(game, s, CardType::Creature) {
        return false;
    }
    let counters = match o.zone {
        Zone::Battlefield => &o.counters,
        Zone::Graveyard | Zone::Exile => &o.lki_counters,
        _ => return false,
    };
    counters.iter().map(|(_, n)| *n).sum::<i32>() > 0
}

/// Doubles the damage amount.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
