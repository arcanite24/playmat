//! Jorn, God of Winter // Kaldring, the Rimestaff: "{T}: You may play target snow permanent card from your graveyard
//! this turn. If you do, it enters tapped."

use super::*;
use crate::state::ResolvedStatic;

const TAP_HANDLER: &str = "JornGodOfWinter.KaldringTheRimestaffTapEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("JornGodOfWinter.KaldringTheRimestaffEffect", apply),
    Handler::replacement(
        "JornGodOfWinter.KaldringTheRimestaffTapEffect",
        &[EventType::EntersBattlefield],
        tap_applies,
        tap_replace,
    ),
];

/// Allows the controller to play the targeted snow permanent card from their graveyard this turn and installs an
/// end-of-turn replacement effect causing that card to enter tapped.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let you = cx.controller();
    let turn = game.turn;
    {
        let o = game.obj_mut(card);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.cast_only = false;
        o.any_mana = false;
    }
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(TAP_HANDLER)).ok()?;
    let ts = game.timestamp();
    let effect = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let r = ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp: ts,
        targets: Vec::new(),
        until_turn_of: None,
        lasting: false,
    };
    game.card_statics.push(r);
    // Track by ObjId across Graveyard -> Stack -> Battlefield zcc transitions until end of turn.
    game.static_amounts.push((cx.source_id(), ts, card.0 as i32));
    Some(())
}

/// Matches the targeted card entering the battlefield this turn, regardless of zone-change counter increments.
fn tap_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let tracked = cx.left(game, -1);
    tracked >= 0 && ev.target.is_some_and(|id| id.0 as i32 == tracked)
}

/// Causes the entering permanent to enter tapped (`target.setTapped(true)`).
fn tap_replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        game.obj_mut(id).tapped = true;
    }
    false
}
