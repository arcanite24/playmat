//! Colfenor's Urn: "At the beginning of the end step, if three or more cards have been exiled with Colfenor's Urn,
//! sacrifice it. If you do, return those cards to the battlefield under their owner's control."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ColfenorsUrn.ColfenorsUrnEffect", apply),
    Handler::condition("ColfenorsUrn.ColfenorsUrnCondition", three_or_more_exiled),
];

/// Sacrifices Colfenor's Urn; if it leaves the battlefield, returns all cards exiled with it to the battlefield
/// under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    sacrifice(game, src);
    let left = game.obj(src).zone != Zone::Battlefield || game.obj(src).zcc != cx.source.1;
    if left {
        return_from_exile_for_source(game, d, cx.source, "battlefield");
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

/// Checks whether three or more cards are currently exiled with this permanent.
fn three_or_more_exiled(game: &Game, _you: Seat, src: ObjId) -> bool {
    let zcc = game.obj(src).zcc;
    let mut cards: Vec<ObjId> = Vec::new();
    for (s, z, c) in game.exiled_for_source.iter().copied() {
        if s == src && z == zcc && game.obj(c).zone == Zone::Exile && !cards.contains(&c) {
            cards.push(c);
        }
    }
    for c in game.exile.iter().copied() {
        if game.obj(c).exiled_with == Some((src, zcc)) && !cards.contains(&c) {
            cards.push(c);
        }
    }
    cards.len() > 2
}
