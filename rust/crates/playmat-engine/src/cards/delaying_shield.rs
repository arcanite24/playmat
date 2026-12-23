//! Delaying Shield: "If damage would be dealt to you, put that many delay counters on Delaying Shield instead.
//! At the beginning of your upkeep, remove all delay counters from Delaying Shield. For each delay counter removed
//! this way, you lose 1 life unless you pay {1}{W}."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "DelayingShield.DelayingShieldReplacementEffect",
        &[EventType::DamagePlayer],
        applies_damage,
        replace_damage,
    ),
    Handler::effect("DelayingShield.DelayingShieldUpkeepEffect", apply_upkeep),
];

fn applies_damage(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount > 0
}

fn replace_damage(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let amount = ev.amount;
    if amount > 0 && game.obj(cx.source).zone == Zone::Battlefield {
        add_counters_by(game, cx.source, "delay", amount, Some(cx.controller));
    }
    true
}

fn apply_upkeep(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let removed = game.obj(src).counter("delay");
    if removed > 0 {
        game.obj_mut(src).add_counters("delay", -removed);
        game.obj_mut(src).counters.retain(|(_, k)| *k > 0);
    }
    let Ok(cost) = ManaCost::parse("{1}{W}") else {
        return Some(());
    };
    for i in (1..=removed).rev() {
        if choose_use(game, d, you, &format!("Pay {{1}}{{W}}? ({i} counters left to pay)"))?
            && pay_mana(game, d, you, &cost)
        {
            continue;
        }
        lose_life_by(game, you, 1, Some(src), false);
    }
    Some(())
}
