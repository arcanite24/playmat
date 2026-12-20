//! Ugin, the Ineffable: "+1: Exile the top card of your library face down and look at it. Create a 2/2 colorless
//! Spirit creature token. When that token leaves the battlefield, put the exiled card into your hand."

use super::*;
use crate::card::{Filter, Pred};

const IS_TOKEN_PRED: &str = "UginTheIneffable.IsThisToken";
const RETURN_EFFECT: &str = "UginTheIneffable.UginTheIneffableReturnEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("UginTheIneffable.UginTheIneffableEffect", apply).tokens(&["UginTheIneffableToken"]),
    Handler::predicate("UginTheIneffable.IsThisToken", is_this_token),
    Handler::effect("UginTheIneffable.UginTheIneffableReturnEffect", return_exiled),
];

/// Exiles the top card of your library face down, creates a 2/2 colorless Spirit creature token, and registers a
/// delayed trigger for each created token to return the exiled card to your hand when that token leaves.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.face_down = true;
        o.exiled_face_down = true;
        o.exiled_with = Some(cx.source);
    }
    let before = game.objs.len();
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    if d.stopped() {
        return None;
    }
    let created: Vec<ObjId> = (before..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|id| game.obj(*id).token && game.obj(*id).zone == Zone::Battlefield)
        .collect();
    if created.is_empty() {
        return Some(());
    }
    let pred_handler = serde_json::from_value(serde_json::json!(IS_TOKEN_PRED)).ok()?;
    let ret_effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN_EFFECT})).ok()?;
    let ability = AbilityDef::TriggeredAbility {
        on: Trigger::LeavesAll { filter: Filter::of(vec![Pred::Card { handler: pred_handler }]), to_hand: false },
        effects: vec![ret_effect],
        targets: Vec::new(),
        optional: false,
        condition: None,
        trigger_condition: None,
        set_target_pointer: false,
        set_target_pointer_player: false,
        limit_per_turn: None,
        once_each_turn: false,
        modes: Vec::new(),
        mode_count: None,
        that_player_controls: false,
        that_player_name: None,
        that_player_owned: false,
        check: None,
        rule: "When this token leaves the battlefield, put the exiled card into your hand.".into(),
    };
    for tok in created {
        create_delayed_trigger(
            game,
            cx.item,
            &ability,
            &[vec![Target::Obj(tok)], vec![Target::Obj(card)]],
            cx.source,
            false,
            false,
            true,
        );
    }
    Some(())
}

/// Checks whether the leaving permanent is the exact `(ObjId, zcc)` token saved in group 0 of `dt`.
fn is_this_token(game: &Game, _you: Seat, src: Option<ObjId>, id: ObjId) -> bool {
    let Some(holder) = src else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(Target::Obj(tok)) = dt.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    let Some(tok_zcc) = dt.target_zcc.first().and_then(|zs| zs.first().copied()) else {
        return false;
    };
    id == tok && game.obj(id).zcc == tok_zcc
}

/// Returns the card exiled for the token (saved in group 1 of the delayed trigger's targets) to its owner's hand.
fn return_exiled(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(card)) = cx.item.targets.get(1).and_then(|ts| ts.first().copied()) else {
        return Some(());
    };
    let Some(zcc) = cx.item.target_zcc.get(1).and_then(|zs| zs.first().copied()) else {
        return Some(());
    };
    if game.obj(card).zone == Zone::Exile && game.obj(card).zcc == zcc {
        let o = game.obj_mut(card);
        o.face_down = false;
        o.exiled_face_down = false;
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
