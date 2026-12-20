//! Maestros Ascendancy: "Once during each of your turns, you may cast an instant or sorcery spell from your graveyard
//! by sacrificing a creature in addition to paying its other costs. If a spell cast this way would be put into your
//! graveyard, exile it instead."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::as_though("MaestrosAscendancy.MaestrosAscendancyCastEffect", AsThough::PlayThen(can_cast, mark_cast)),
    Handler::replacement(
        "MaestrosAscendancy.MaestrosAscendancyExileEffect",
        &[EventType::ZoneChange],
        applies_exile,
        replace_exile,
    ),
];

fn is_instant_or_sorcery(def: &CardDef) -> bool {
    def.types.contains(&CardType::Instant) || def.types.contains(&CardType::Sorcery)
}

fn spell_mark(game: &Game, source: ObjId) -> String {
    format!("maestros_{}_{}", source.0, game.obj(source).zcc)
}

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: once during each of your turns, an instant or sorcery card you own in your
/// graveyard may be cast by sacrificing a creature in addition to paying its other costs.
/// Tracks per-turn usage in `game.static_amounts` keyed by `(cx.source, game.static_at(cx.source))`; cleanup clears
/// permanent static entries at end of turn, matching `MaestrosAscendancyWatcher`.
fn can_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.active != Some(seat) {
        return None;
    }
    let o = game.obj(id);
    if o.owner != seat || o.zone != Zone::Graveyard || !is_instant_or_sorcery(face) {
        return None;
    }
    let used = cx.left(game, 0);
    if seat < 31 && (used & (1i32 << seat)) != 0 {
        return None;
    }
    Some(PlayWay {
        mana: Some(face.cost.clone()),
        costs: vec![CostDef::SacrificeTargetCost {
            filter: Filter::of(vec![Pred::Type { t: CardType::Creature }]),
            amount: 1,
        }],
    })
}

/// Records that `controller` cast a spell this turn using this Maestros Ascendancy, and marks the spell on the stack
/// so `MaestrosAscendancyExileEffect` exiles it instead of putting it into its owner's graveyard.
fn mark_cast(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, spell: ObjId) -> Option<()> {
    if controller < 31 {
        let key = (source, game.static_at(source));
        let bit = 1i32 << controller;
        match game.static_amounts.iter_mut().find(|(o, t, _)| (*o, *t) == key) {
            Some(e) => e.2 |= bit,
            None => game.static_amounts.push((key.0, key.1, bit)),
        }
    }
    let mark = spell_mark(game, source);
    game.obj_mut(spell).marks.push(mark);
    Some(())
}

/// Applies when a spell cast via this Maestros Ascendancy would move from the stack to its controller's graveyard.
fn applies_exile(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.from != Some(Zone::Stack) || ev.to != Some(Zone::Graveyard) || ev.player != cx.controller {
        return false;
    }
    let Some(target) = ev.target else { return false };
    let mark = spell_mark(game, cx.source);
    game.obj(target).marks.contains(&mark)
}

/// Replaces going to the graveyard with going to exile.
fn replace_exile(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    false
}
