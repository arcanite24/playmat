//! Gruesome Encore: "Put target creature card from an opponent's graveyard onto the battlefield under your control.
//! It gains haste. Exile it at the beginning of the next end step. If that creature would leave the battlefield, exile
//! it instead of putting it anywhere else."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GruesomeEncore.GruesomeEncoreEffect", apply)];

/// Moves the targeted creature card from an opponent's graveyard onto the battlefield under your control, grants
/// haste, and schedules exiling it at the beginning of the next end step. (The leave-battlefield replacement is a
/// separate effect on the spell.)
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0).filter(|&c| game.obj(c).zone == Zone::Graveyard) else {
        return Some(());
    };
    if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        Arc::make_mut(&mut game.grants).push(crate::state::Grant {
            target: card,
            zcc,
            ability: AbilityDef::HasteAbility,
            until_end_of_turn: false,
            until_turn_of: None,
        });
        let delayed = Delayed {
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
