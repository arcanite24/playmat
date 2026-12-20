//! Puppeteer Clique: "When Puppeteer Clique enters the battlefield, put target creature card from an opponent's
//! graveyard onto the battlefield under your control. It gains haste. At the beginning of your next end step, exile
//! it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PuppeteerClique.PuppeteerCliqueEffect", apply)];

/// Puts the targeted creature card onto the battlefield under your control with haste and schedules exiling it at the
/// beginning of your next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    put_onto_battlefield(game, d, card, you);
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
        rule: format!("At the beginning of your next end step, exile {}.", log::object(game, card)),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::ExileTargetEffect],
        source_zcc: cx.source.1,
        fixed: vec![(card, zcc)],
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.at_your_next_end_step
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
