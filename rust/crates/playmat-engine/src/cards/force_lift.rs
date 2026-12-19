//! Force Lift: "Exile target creature. Return that creature to the battlefield under its owner's control at the
//! beginning of the next end step. Scry 1."

use super::*;

const RETURN: &str = "ForceLift.ForceLiftReturnFromExileEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ForceLift.ForceLiftEffect", apply),
    Handler::effect(RETURN, back),
];

/// Exiles the target creature and, if it remains in exile as a card, schedules a delayed trigger to return it to the
/// battlefield under its owner's control at the beginning of the next end step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone == Zone::Exile && !game.obj(target).token {
        let zcc = game.obj(target).zcc;
        let effect: EffectDef =
            serde_json::from_value(serde_json::json!({"class": "CardEffect", "handler": RETURN})).ok()?;
        let delayed = Delayed {
            rule: "At the beginning of the next end step, return that card to the battlefield under its owner's \
                   control."
                .into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![effect],
            source_zcc: cx.source.1,
            fixed: vec![(target, zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    }
    Some(())
}

/// Returns the exiled card to the battlefield under its owner's control if it is still in exile.
fn back(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for c in cx.objs(0) {
        let o = game.obj(c);
        if o.zone == Zone::Exile && !o.token {
            let owner = o.owner;
            enter_battlefield(game, d, c, owner, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
