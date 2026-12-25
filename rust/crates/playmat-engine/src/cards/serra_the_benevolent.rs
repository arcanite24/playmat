//! Serra the Benevolent: "-6: You get an emblem with 'If you control a creature, damage that would reduce your life
//! total to less than 1 reduces it to 1 instead.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SerraTheBenevolentEmblem.SerraTheBenevolentEmblemEffect",
    &[EventType::DamageCausesLifeLoss],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller || ev.amount <= 0 {
        return false;
    }
    let life = game.player(cx.controller).life;
    if life - ev.amount >= 1 {
        return false;
    }
    game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        !o.phased_out && o.controller == cx.controller && game.has_type(id, CardType::Creature)
    })
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let life = game.player(cx.controller).life;
    if life - ev.amount < 1 {
        ev.amount = (life - 1).max(0);
    }
    false
}
