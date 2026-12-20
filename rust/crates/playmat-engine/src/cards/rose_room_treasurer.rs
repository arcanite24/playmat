//! Rose Room Treasurer: "Alliance - Whenever another creature you control enters, create a Treasure token if this is
//! the first or second time this ability has resolved this turn. Otherwise, you may pay {X}. When you do, Rose Room
//! Treasurer deals X damage to any target."

use super::*;
use crate::card::{Amount, ManaCost};

pub const HANDLERS: &[Handler] = &[Handler::effect("RoseRoomTreasurer.RoseRoomTreasurerEffect", apply)
    .tokens(&["TreasureToken"])
    .effects(&["new DamageTargetEffect(1)"])];

/// Creates a Treasure token on the first or second resolution this turn; otherwise offers to pay {X} and fires a
/// reflexive trigger dealing X damage to any target.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let count = cx
        .item
        .ability
        .map(|(index, _)| {
            let turn = game.turn;
            let now = game.obj(src).zcc;
            game.abilities_resolved
                .iter()
                .filter(|r| r.0 == src && r.1 == index && r.2 == now && r.3 == turn)
                .count()
        })
        .unwrap_or(0);
    if count <= 2 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 1);
            if d.stopped() {
                return None;
            }
        }
        return Some(());
    }
    if !choose_use(game, d, you, "Pay {X} to deal X damage to any target?")? {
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
    let mut e = cx.effects[0].clone();
    if let EffectDef::DamageTargetEffect { amount } = &mut e {
        *amount = Amount::Fixed(x);
    }
    let target = TargetDef::TargetAnyTarget {
        min: 1,
        max: 1,
        another: false,
        not_first: false,
        distribute: None,
        x_count: false,
        count: None,
    };
    let delayed = Delayed {
        rule: format!("{{this}} deals {x} damage to any target."),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![e],
        source_zcc: zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), x, ..StackItem::spell(src, you) });
    Some(())
}
