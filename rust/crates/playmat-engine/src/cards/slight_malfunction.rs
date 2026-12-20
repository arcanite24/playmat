//! Slight Malfunction: "Roll a six-sided die. When you do, Slight Malfunction deals 1 damage to each of up to X
//! target creatures, where X is the result." (XMage uses TargetAnyTarget(0, result).)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SlightMalfunction.SlightMalfunctionEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let result = roll_die(game, you, 6, cx.source_id());
    let rule = if result == 1 {
        "{this} deals 1 damage to up to one any target.".to_string()
    } else {
        format!("{{this}} deals 1 damage to each of up to {} any target.", log::number(result.max(0) as usize))
    };
    let delayed = Delayed {
        rule,
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::DamageTargetEffect { amount: crate::card::Amount::Fixed(1) }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![TargetDef::TargetAnyTarget {
            min: 0,
            max: result.max(0) as usize,
            another: false,
            not_first: false,
            distribute: None,
            x_count: false,
            count: None,
        }],
        condition: None,
    };
    game.pending
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
