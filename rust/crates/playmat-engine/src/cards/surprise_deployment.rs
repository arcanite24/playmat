//! Surprise Deployment: "You may put a nonwhite creature card from your hand onto the battlefield. At the beginning of
//! the next end step, return that creature to your hand."

use super::*;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("SurpriseDeployment.SurpriseDeploymentEffect", apply)];

/// Optionally puts a nonwhite creature card from your hand onto the battlefield and schedules returning it to its
/// owner's hand at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !choose_use(game, d, you, "Put a nonwhite creature card from your hand onto the battlefield?")? {
        return Some(());
    }
    let hand = game.player(you).hand.clone();
    let candidates: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature) && !game.colors(c).contains(&Color::W))
        .collect();
    if candidates.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &candidates, &candidates, 1, 1, "")?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    put_onto_battlefield(game, d, card, you);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield {
        let zcc = game.obj(card).zcc;
        let delayed = Delayed {
            rule: "At the beginning of the next end step, return that permanent to its owner's hand.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::ReturnToHandTargetEffect],
            source_zcc: cx.source.1,
            fixed: vec![(card, zcc)],
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step
            .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}
