//! Postmortem Lunge: "Return target creature card with mana value X from your graveyard to the battlefield. It gains
//! haste. Exile it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PostmortemLunge.PostmortemLungeEffect", apply)];

/// Returns the targeted creature card from the graveyard under its owner's control, grants it haste, and sets up a
/// delayed trigger to exile it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let owner = game.obj(card).owner;
    enter_battlefield(game, d, card, owner, false);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        Arc::make_mut(&mut game.grants).push(Grant {
            target: card,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: false,
            until_turn_of: None,
        });
        let delayed = Delayed {
            rule: "At the beginning of the next end step, exile it.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ExileTargetEffect],
            source_zcc: cx.source.1,
            fixed: vec![(card, zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source.0, cx.controller()) });
    }
    Some(())
}
