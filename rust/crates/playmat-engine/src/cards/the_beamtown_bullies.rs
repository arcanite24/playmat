//! The Beamtown Bullies: "{T}: Target opponent whose turn it is puts target nonlegendary creature card from your
//! graveyard onto the battlefield under their control. It gains haste. Goad it. At the beginning of the next end
//! step, exile it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheBeamtownBullies.TheBeamtownBulliesEffect", apply)];

/// Has the target opponent put the targeted nonlegendary creature card from the controller's graveyard onto the
/// battlefield under their control, grants it haste, goads it, and schedules exiling it at the beginning of the next
/// end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let Some(card) = cx.obj(1) else { return Some(()) };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    put_onto_battlefield(game, d, card, opponent);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(card).zcc;
    Arc::make_mut(&mut game.grants).push(crate::state::Grant {
        target: card,
        zcc,
        ability: AbilityDef::HasteAbility,
        until_end_of_turn: false,
        until_turn_of: None,
    });
    // Sentinel goader seat keeps the creature goaded for as long as it remains on the battlefield (`Duration.Custom`).
    game.goaded.push((card, zcc, usize::MAX));
    let delayed = crate::state::Delayed {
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
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
