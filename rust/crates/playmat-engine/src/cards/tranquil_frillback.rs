//! Tranquil Frillback: "When Tranquil Frillback enters, you may pay {G} up to three times. When you pay this cost
//! one or more times, choose up to that many:
//! - Destroy target artifact or enchantment.
//! - Exile target player's graveyard.
//! - You gain 4 life."

use super::*;
use crate::card::{Amount, ModeCount, ModeDef, TargetDef};
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("TranquilFrillback.TranquilFrillbackEffect", apply)
    .filters(&["StaticFilters.FILTER_PERMANENT_ARTIFACT_OR_ENCHANTMENT"])];

/// Prompts the controller to pay `{G}` up to three times, then fires the modal reflexive trigger for up to `paid`
/// distinct modes.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let g_cost = ManaCost::parse("{G}").ok()?;
    let mut paid = 0usize;
    for _ in 0..3 {
        if pay_mana(game, d, you, &g_cost) {
            paid += 1;
        } else if d.stopped() {
            return None;
        } else {
            break;
        }
    }
    if paid == 0 {
        return Some(());
    }
    let Some(filter) = cx.filters.first().cloned() else {
        return Some(());
    };
    let all_modes = vec![
        ModeDef {
            effects: vec![EffectDef::DestroyTargetEffect],
            targets: vec![TargetDef::TargetPermanent {
                min: 1,
                max: 1,
                filter,
                distribute: None,
                x_count: false,
                count: None,
            }],
            cost: None,
            paw_print: 0,
        },
        ModeDef {
            effects: vec![EffectDef::ExileGraveyardAllTargetPlayerEffect],
            targets: vec![TargetDef::TargetPlayer { min: 1, max: 1 }],
            cost: None,
            paw_print: 0,
        },
        ModeDef {
            effects: vec![EffectDef::GainLifeEffect { amount: Amount::Fixed(4) }],
            targets: Vec::new(),
            cost: None,
            paw_print: 0,
        },
    ];
    let mc = ModeCount { min: 0, max: paid, ..ModeCount::default() };
    let delayed = Delayed {
        rule: "choose up to that many &mdash;<br>&bull Destroy target artifact or enchantment.<br>&bull Exile target player's graveyard.<br>&bull You gain 4 life.<br>".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: Vec::new(),
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        reflexive_modes: Some(Arc::new((all_modes, mc))),
        ..StackItem::spell(cx.source_id(), you)
    });
    Some(())
}
