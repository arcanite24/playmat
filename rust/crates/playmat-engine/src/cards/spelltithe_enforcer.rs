//! Spelltithe Enforcer: "Whenever an opponent casts a spell, that player sacrifices a permanent unless they pay
//! {1}."

use super::*;
use crate::card::{Amount, CostDef, Filter};

pub const HANDLERS: &[Handler] = &[Handler::effect("SpelltitheEnforcer.SpelltitheEnforcerEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(payer) = cx.player(0) else { return Some(()) };
    let cost = [CostDef::ManaCost { cost: "{1}".into() }];
    let paid = pay_unless(game, d, payer, cx.source_id(), &cost, Some("Pay {1}?"))?;
    if !paid {
        let sac = EffectDef::SacrificeEffect {
            filter: Filter(Vec::new()),
            amount: Amount::Fixed(1),
        };
        cx.run(game, d, &[sac]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
