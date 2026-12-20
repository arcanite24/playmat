//! Squealing Devil: "Fear. When Squealing Devil enters, you may pay {X}. If you do, target creature gets +X/+0
//! until end of turn. When Squealing Devil enters, sacrifice it unless {B} was spent to cast it."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("SquealingDevil.SquealingDevilEffect", apply)];

/// Offers to pay {X}; if paid, gives the targeted creature +X/+0 until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if !choose_use(game, d, you, "Pay {X} to give target creature +X/+0 until end of turn?")? {
        return Some(());
    }
    let x = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let cost = ManaCost { generic: x as u32, ..ManaCost::default() };
    if !pay_mana(game, d, you, &cost) {
        if d.stopped() {
            return None;
        }
        return Some(());
    }
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone == Zone::Battlefield {
        let zcc = game.obj(target).zcc;
        Arc::make_mut(&mut game.boosts).push(crate::state::Boost {
            target,
            zcc,
            power: x,
            toughness: 0,
            until_end_of_turn: true,
            until_turn_of: None,
            noncreature_too: false,
            switch: false,
        });
    }
    Some(())
}
