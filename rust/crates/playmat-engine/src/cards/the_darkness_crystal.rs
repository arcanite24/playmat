//! The Darkness Crystal: "Black spells you cast cost {1} less to cast. If a nontoken creature an opponent controls
//! would die, instead exile it and you gain 2 life. {4}{B}{B}, {T}: Put target creature card exiled with The Darkness
//! Crystal onto the battlefield tapped under your control with two additional +1/+1 counters on it."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("TheDarknessCrystal.TheDarknessCrystalPredicate", exiled_with_this),
    Handler::replacement(
        "TheDarknessCrystal.TheDarknessCrystalExileEffect",
        &[EventType::ZoneChange],
        applies,
        replace,
    ),
    Handler::effect("TheDarknessCrystal.TheDarknessCrystalReturnEffect", return_card),
];

/// Checks whether `id` is currently exiled with `source`.
fn exiled_with_this(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let zcc = game.obj(src).zcc;
    game.obj(id).zone == Zone::Exile
        && game.exiled_for_source.iter().any(|(s, z, c)| *s == src && *z == zcc && *c == id)
}

/// `isDiesEvent` of a nontoken creature controlled by an opponent.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    let o = game.obj(id);
    ev.from == Some(Zone::Battlefield)
        && ev.to == Some(Zone::Graveyard)
        && !o.token
        && game.has_type(id, CardType::Creature)
        && o.controller != cx.controller
}

/// Exiles the dying nontoken creature into this artifact's exile zone and gains 2 life.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    if let Some(id) = ev.target {
        if !game.obj(id).token {
            let zcc = game.obj(cx.source).zcc;
            game.exiled_for_source.push((cx.source, zcc, id));
        }
    }
    gain_life(game, cx.controller, 2);
    false
}

/// Puts the targeted creature card exiled with this artifact onto the battlefield tapped under your control with two
/// additional +1/+1 counters on it.
fn return_card(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let moved = put_cards(game, d, cx.controller(), &[card], PutCards::BattlefieldTapped);
    if !moved {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        add_entering_counters_by(game, card, "+1/+1", 2, Some(cx.controller()));
    }
    (!d.stopped()).then_some(())
}
