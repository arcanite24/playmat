//! Wake the Dead: "Cast this spell only during combat on an opponent's turn. Return X target creature cards from
//! your graveyard to the battlefield. Sacrifice those creatures at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "WakeTheDead.WakeTheDeadReturnFromGraveyardToBattlefieldTargetEffect",
    apply,
)];

/// Returns the targeted creature cards from your graveyard to the battlefield, then sets up a delayed trigger to
/// sacrifice those creatures at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets = cx.objs(0);
    let mut to_sacrifice = Vec::new();
    for card in targets {
        if game.obj(card).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
            if game.obj(card).zone == Zone::Battlefield {
                to_sacrifice.push((card, game.obj(card).zcc));
            }
        }
    }
    let delayed = Delayed {
        rule: "At the beginning of the next end step, Sacrifice those creatures at the beginning of the next end step."
            .into(),
        sacrifice: to_sacrifice,
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: 0,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        ..StackItem::spell(cx.source_id(), you)
    });
    Some(())
}
