//! Apprentice Necromancer: "{B}, {T}, Sacrifice Apprentice Necromancer: Return target creature card from your
//! graveyard to the battlefield. That creature gains haste. At the beginning of the next end step, sacrifice it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ApprenticeNecromancer.ApprenticeNecromancerEffect", apply)];

/// Returns the targeted creature card from your graveyard to the battlefield, grants it haste permanently while it
/// stays on the battlefield, and schedules a delayed trigger to sacrifice it at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    Arc::make_mut(&mut game.grants).push(Grant {
        target: card,
        zcc,
        ability: AbilityDef::HasteAbility,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    let delayed = Delayed {
        rule: "At the beginning of the next end step, sacrifice the creature.".into(),
        sacrifice: vec![(card, zcc)],
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
