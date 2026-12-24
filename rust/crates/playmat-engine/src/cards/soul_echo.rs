//! Soul Echo: "Soul Echo enters with X echo counters on it. You don't lose the game for having 0 or less life.
//! At the beginning of your upkeep, sacrifice Soul Echo if there are no echo counters on it. Otherwise, target
//! opponent may choose that for each 1 damage that would be dealt to you until your next upkeep, you remove an
//! echo counter from Soul Echo instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SoulEcho.SoulEchoOpponentsChoiceEffect", ask_opponent)
        .effects(&["new SoulEchoReplacementEffect()"]),
    Handler::replacement(
        "SoulEcho.SoulEchoReplacementEffect",
        &[EventType::DamagePlayer],
        applies,
        replace,
    )
    .until_your_next_turn(),
];

fn ask_opponent(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let msg = format!(
        "Have all damage dealt to {} be removed from echo counters on {} instead until {}'s next upkeep?",
        log::player(you),
        log::object(game, cx.source_id()),
        log::player(you),
    );
    if choose_use(game, d, opponent, &msg)? {
        cx.run(game, d, cx.effects);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePlayer && ev.player == cx.controller && game.obj(cx.source).zone == Zone::Battlefield
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let amount = ev.amount.max(0);
    if amount > 0 {
        let obj = game.obj_mut(cx.source);
        let mut left = amount;
        for (name, count) in obj.counters.iter_mut() {
            if name == "echo" && left > 0 {
                let take = (*count).min(left);
                *count -= take;
                left -= take;
            }
        }
        obj.counters.retain(|(_, n)| *n > 0);
    }
    true
}
