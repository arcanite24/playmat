//! Omen Machine: "Players can't draw cards. At the beginning of each player's draw step, that player exiles the top
//! card of their library. If it's a land card, the player puts it onto the battlefield. Otherwise, the player casts
//! it without paying its mana cost if able."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("OmenMachine.OmenMachineEffect", Rule::CantDraw(always)),
    Handler::effect("OmenMachine.OmenMachineEffect2", exile_top_play),
];

fn always(_game: &Game, _cx: &StaticCx, _seat: Seat) -> bool {
    true
}

fn exile_top_play(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0).or(game.active) else { return Some(()) };
    let Some(card) = game.player(p).library.first().copied() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    if game.has_type(card, CardType::Land) {
        enter_battlefield(game, d, card, p, false);
    } else {
        cast_free(game, d, p, card);
    }
    (!d.stopped()).then_some(())
}
