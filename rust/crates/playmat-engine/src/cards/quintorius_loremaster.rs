//! Quintorius, Loremaster: "{1}{R}{W}, {T}, Sacrifice a Spirit: Choose target card exiled with Quintorius. You may
//! cast that card this turn without paying its mana cost. If that spell would be put into a graveyard, put it on the
//! bottom of its owner's library instead."

use super::*;
use crate::state::ResolvedStatic;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("QuintoriusLoremaster.QuintoriusLoremasterPredicate", exiled_with_source),
    Handler::effect("QuintoriusLoremaster.QuintoriusLoremasterEffect", apply),
    Handler::replacement(
        "QuintoriusLoremaster.QuintoriusLoremasterReplacementEffect",
        &[EventType::ZoneChange],
        repl_applies,
        repl_replace,
    ),
];

fn exiled_with_source(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let src_zcc = game.obj(src).zcc;
    let o = game.obj(id);
    if o.zone != Zone::Exile {
        return false;
    }
    o.exiled_with.is_some_and(|(s, z)| s == src && (z == src_zcc || z + 1 == src_zcc))
        || game
            .exiled_for_source
            .iter()
            .any(|(s, z, c)| *s == src && (*z == src_zcc || *z + 1 == src_zcc) && *c == id)
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    let turn = game.turn;
    let card_zcc = game.obj(card).zcc;
    let o = game.obj_mut(card);
    o.may_play = Some((cx.controller(), turn));
    o.may_play_end_step = false;
    o.may_play_while = None;
    o.play_free = true;
    o.cast_only = true;
    if let Ok(eff) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardStatic",
        "handler": "QuintoriusLoremaster.QuintoriusLoremasterReplacementEffect"
    })) {
        let ts = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect: eff,
            source: cx.source_id(),
            controller: cx.controller(),
            timestamp: ts,
            targets: vec![(Target::Obj(card), card_zcc + 1)],
            until_turn_of: None,
            lasting: false,
        });
    }
    Some(())
}

fn repl_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some((Target::Obj(card), zcc)) = cx.targets.first().copied() else { return false };
    ev.target == Some(card)
        && ev.from == Some(Zone::Stack)
        && ev.to == Some(Zone::Graveyard)
        && game.obj(card).zcc == zcc
}

fn repl_replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    // `move_to(..., Zone::Library)` pushes to the bottom of the owner's library
    ev.to = Some(Zone::Library);
    false
}
