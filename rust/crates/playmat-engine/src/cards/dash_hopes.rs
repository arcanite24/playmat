//! Dash Hopes: "When you cast Dash Hopes, any player may pay 5 life. If a player does, counter Dash Hopes."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DashHopes.DashHopesCounterSourceEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Stack || game.obj(src).zcc != cx.source.1 {
        return Some(());
    }
    let id_name = game.obj(src).name().to_string();
    let seats = game.seats();
    let pay_cost_def = CostDef::PayLifeCost { amount: 5 };
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost || game.player(p).life < 5 {
            continue;
        }
        let msg = format!("Pay 5 life to counter {}?", id_name);
        if !choose_use(game, d, p, &msg)? {
            continue;
        }
        pay_cost(game, d, p, src, &pay_cost_def);
        if log::kept(game) {
            log::inform(game, format!("{} pays 5 life to counter {}.", log::player(p), id_name));
        }
        if game.obj(src).zone == Zone::Stack && !cant_be_countered(game, src) {
            note_countered(game, src, src, controller);
            Arc::make_mut(&mut game.stack).retain(|i| i.card != src || i.ability.is_some() || i.delayed.is_some());
            game.move_to(src, Zone::Graveyard);
        }
    }
    Some(())
}
