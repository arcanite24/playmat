//! Spelltithe Enforcer: "Whenever an opponent casts a spell, that player sacrifices a permanent unless they pay
//! {1}."

use super::*;
use crate::card::{Amount, Filter, ManaCost};

pub const HANDLERS: &[Handler] = &[Handler::effect("SpelltitheEnforcer.SpelltitheEnforcerEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(payer) = cx.player(0) else { return Some(()) };
    let cost = ManaCost { generic: 1, text: "{1}".into(), ..ManaCost::default() };
    let before = game.clone();
    let paid = pay_mana(game, d, payer, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        *game = before;
        let sac = EffectDef::SacrificeEffect { filter: Filter(Vec::new()), amount: Amount::Fixed(1) };
        cx.run(game, d, &[sac]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
