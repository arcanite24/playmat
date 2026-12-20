//! Phyrexian Processor: "As Phyrexian Processor enters, pay any amount of life. {4}, {T}: Create an X/X black
//! Phyrexian Minion creature token, where X is the life paid as Phyrexian Processor entered the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PhyrexianProcessor.PhyrexianProcessorPayLifeEffect", pay_life),
    Handler::effect("PhyrexianProcessor.PhyrexianProcessorCreateTokenEffect", create_token)
        .tokens(&["PhyrexianMinionToken"]),
];

/// Prompts the controller to pay any amount of life from 0 to their life total and records it on this permanent.
fn pay_life(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let max = game.player(you).life;
    let pay_amount = if max <= 0 {
        0
    } else {
        loop {
            match ask(game, d, you, &Query::Amount { min: 0, max }) {
                Answer::Int(n) if (0..=max).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    if pay_amount > 0 {
        lose_life(game, you, pay_amount);
    }
    if log::kept(game) {
        let name = game.obj(src).name().to_string();
        log::inform(game, format!("{name}: {} pays {pay_amount} life.", log::player(you)));
    }
    let o = game.obj_mut(src);
    o.marks.retain(|m| !m.starts_with("life paid "));
    o.marks.push(format!("life paid {pay_amount}"));
    o.add_info("life paid", &format!("Life paid: {pay_amount}"));
    Some(())
}

/// Creates an X/X black Phyrexian Minion token where X is the recorded life paid as this entered.
fn create_token(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(x) = game.obj(src).marks.iter().find_map(|m| m.strip_prefix("life paid ")?.parse::<i32>().ok()) else {
        return Some(());
    };
    let Some(base) = cx.tokens.first() else { return Some(()) };
    let mut token = base.clone();
    token.power = x;
    token.toughness = x;
    cx.create_tokens(game, d, &token, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
