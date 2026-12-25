//! Case of the Pilfered Proof: "Solved - If one or more tokens would be created under your control, those tokens
//! plus a Clue token are created instead."

use super::*;
use std::cell::Cell;

thread_local! {
    static IN_CASE: Cell<bool> = const { Cell::new(false) };
}

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CaseOfThePilferedProof.CaseOfThePilferedProofTriggeredAbility",
        "new OrTriggeredAbility(Zone.BATTLEFIELD, new AddCountersTargetEffect(CounterType.P1P1.createInstance()).setText(\"put a +1/+1 counter on it\"), false, \"Whenever a Detective you control enters and whenever a Detective you control is turned face up, \", new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, null, new FilterControlledPermanent(SubType.DETECTIVE), false, SetTargetPointer.PERMANENT), new TurnedFaceUpAllTriggeredAbility(null, new FilterControlledPermanent(SubType.DETECTIVE), true))",
        any_batch,
    ),
    Handler::replacement_d(
        "CaseOfThePilferedProof.CaseOfThePilferedProofReplacementEffect",
        &[EventType::CreateToken],
        applies,
        replace_d,
    )
    .effects(&["new CreateTokenEffect(new ClueArtifactToken())"]),
];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::CreateToken && ev.player == cx.controller && ev.amount > 0 && !IN_CASE.with(Cell::get)
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let Some(clue_effect) = cx.effects.first() else { return Some(false) };
    let zcc = game.obj(cx.source).zcc;
    let item = StackItem::spell(cx.source, cx.controller);
    IN_CASE.with(|f| f.set(true));
    apply_each_effect(game, d, &item, std::slice::from_ref(clue_effect), &[], (cx.source, zcc));
    IN_CASE.with(|f| f.set(false));
    if d.stopped() {
        return None;
    }
    Some(false)
}
