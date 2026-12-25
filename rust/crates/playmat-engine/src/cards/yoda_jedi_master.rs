//! Yoda, Jedi Master: "0: Exile another target permanent you own. Return that card to the battlefield under your
//! control at the beginning of your next end step."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("YodaJediMaster.YodaJediMasterEffect", apply)];

/// Exiles the targeted permanent and schedules returning it to the battlefield under the controller's control at the
/// beginning of the next end step (matching XMage's `AtTheBeginOfNextEndStepDelayedTriggeredAbility`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let is_token = game.obj(perm).token;
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).zone == Zone::Exile {
        let fixed = if is_token { Vec::new() } else { vec![(perm, game.obj(perm).zcc)] };
        let delayed = Delayed {
            rule: "At the beginning of the next end step, Return that card to the battlefield under your control at the beginning of your next end step."
                .into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ReturnToBattlefieldTargetEffect {
                your_control: true,
                tapped: false,
                counters: None,
            }],
            source_zcc: cx.source.1,
            fixed,
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), cx.controller()) });
    }
    Some(())
}
