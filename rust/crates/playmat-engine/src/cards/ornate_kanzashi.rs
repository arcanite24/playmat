//! Ornate Kanzashi: "{2}, {T}: Target opponent exiles the top card of their library. You may play that card this
//! turn."

use super::*;
use crate::state::ResolvedStatic;

const CAST_FROM_EXILE: &str = "OrnateKanzashi.OrnateKanzashiCastFromExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OrnateKanzashi.OrnateKanzashiEffect", apply),
    Handler::as_though(CAST_FROM_EXILE, AsThough::Play(play_exiled)),
];

/// Exiles the top card of the targeted opponent's library and lets you play it from exile this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
    let Some(card) = game.player(opp).library.first().copied() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    game.obj_mut(card).exiled_with = Some(cx.source);
    let card_zcc = game.obj(card).zcc;
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CAST_FROM_EXILE})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp,
        targets: vec![(Target::Obj(card), card_zcc)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn play_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    (cx.target_obj(game, 0) == Some(id)).then(PlayWay::default)
}
