//! Ancient Bronze Dragon: "Flying. Whenever Ancient Bronze Dragon deals combat damage to a player, roll a d20. When
//! you do, put X +1/+1 counters on each of up to two target creatures, where X is the result."

use super::*;
use crate::card::CounterDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("AncientBronzeDragon.AncientBronzeDragonEffect", apply)
    .filters(&["StaticFilters.FILTER_PERMANENT_CREATURE"])];

/// Rolls a d20 and fires the reflexive trigger putting that many +1/+1 counters on up to two target creatures
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let result = roll_die(game, you, 20, cx.source_id());
    let target = TargetDef::TargetPermanent {
        filter: cx.filters[0].clone(),
        min: 0,
        max: 2,
        distribute: None,
        x_count: false,
        count: None,
    };
    let effect = EffectDef::AddCountersTargetEffect {
        counter: CounterDef { name: "+1/+1".into(), amount: result },
        value: None,
        second: false,
    };
    let rule = format!(
        "put {} +1/+1 counter{} on each of up to two target creatures.",
        log::number(result as usize),
        if result == 1 { "" } else { "s" }
    );
    let delayed = Delayed {
        rule,
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
