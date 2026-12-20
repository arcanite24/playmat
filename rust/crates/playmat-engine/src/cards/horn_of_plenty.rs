//! Horn of Plenty: "Whenever a player casts a spell, they may pay {1}. If that player does, they draw a card at the
//! beginning of the next end step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HornOfPlenty.HornOfPlentyEffect", apply)];

/// Lets the spell's caster pay {1} to schedule a delayed trigger to draw a card at the beginning of the next end step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(caster) = cx.player(0) else { return Some(()) };
    if !choose_use(game, d, caster, "Pay {1} to draw a card at the beginning of the next end step?")? {
        return Some(());
    }
    let cost = crate::card::ManaCost::parse("{1}").ok()?;
    let paid = pay_mana(game, d, caster, &cost);
    if d.stopped() {
        return None;
    }
    if paid {
        let delayed = crate::state::Delayed {
            rule: "At the beginning of the next end step, that player draws a card.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![EffectDef::DrawCardTargetEffect { amount: crate::card::Amount::Fixed(1), optional: false }],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: Vec::new(),
            condition: None,
        };
        game.at_next_end_step.push(StackItem {
            delayed: Some(Arc::new(delayed)),
            targets: vec![vec![Target::Player(caster)]],
            target_zcc: vec![vec![0]],
            ..StackItem::spell(cx.source_id(), cx.controller())
        });
    }
    Some(())
}
