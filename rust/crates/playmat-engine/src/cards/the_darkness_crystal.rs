//! The Darkness Crystal: "Black spells you cast cost {1} less to cast. If a nontoken creature an opponent controls
//! would die, instead exile it and you gain 2 life. {4}{B}{B}, {T}: Put target creature card exiled with The Darkness
//! Crystal onto the battlefield tapped under your control with two additional +1/+1 counters on it."

use super::*;
use crate::card::PutCards;

const COUNTERS_HANDLER: &str = "TheDarknessCrystal.TheDarknessCrystalCountersEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("TheDarknessCrystal.TheDarknessCrystalPredicate", exiled_with_this),
    Handler::replacement(
        "TheDarknessCrystal.TheDarknessCrystalExileEffect",
        &[EventType::ZoneChange],
        applies,
        replace,
    ),
    Handler::effect("TheDarknessCrystal.TheDarknessCrystalReturnEffect", return_card),
    Handler::replacement(COUNTERS_HANDLER, &[EventType::EntersBattlefield], counters_applies, counters_replace),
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
    let handler = serde_json::from_value(serde_json::json!(COUNTERS_HANDLER)).ok()?;
    let static_eff = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let before_len = game.card_statics.len();
    cx.run_on(game, d, &[static_eff], vec![Target::Obj(card)]);
    let ts = (game.card_statics.len() > before_len)
        .then(|| game.card_statics.last().map(|r| r.timestamp))
        .flatten();
    let moved = put_cards(game, d, cx.controller(), &[card], PutCards::BattlefieldTapped);
    if let Some(ts) = ts {
        game.card_statics.retain(|r| r.timestamp != ts);
    }
    if !moved {
        return None;
    }
    (!d.stopped()).then_some(())
}

/// Applies once to the specific creature card entering from The Darkness Crystal's activated ability.
fn counters_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.left(game, 1) > 0
        && matches!(cx.targets.first(), Some((Target::Obj(o), zcc)) if *o == id && game.obj(id).zcc <= zcc + 1)
}

/// Adds two +1/+1 counters as the creature enters.
fn counters_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        add_counters_by(game, id, "+1/+1", 2, Some(cx.controller));
        cx.set_left(game, 0);
    }
    false
}
