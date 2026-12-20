//! Dawn of the Dead: "At the beginning of your upkeep, you may return target creature card from your graveyard to
//! the battlefield. That creature gains haste until end of turn. Exile it at the beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DawnOfTheDead.DawnOfTheDeadEffect", apply)];

/// Returns the targeted creature card from the graveyard to the battlefield under its controller's control, grants it
/// haste until end of turn, and schedules a delayed trigger to exile it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    put_onto_battlefield(game, d, card, you);
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: card,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
        let delayed = crate::state::Delayed {
            rule: "At the beginning of the next end step, exile that permanent.".into(),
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
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    }
    Some(())
}
