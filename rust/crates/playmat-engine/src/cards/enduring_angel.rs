//! Enduring Angel: "If your life total would be reduced to 0 or less, instead transform Enduring Angel and your life
//! total becomes 3. Then if Enduring Angel didn't transform this way, you lose the game."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement("EnduringAngel.EnduringAngelEffect", &[EventType::LoseLife], applies, replace)];

/// `LOSE_LIFE` of the Angel's controller.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

/// If the life loss would reduce the controller's life total to 0 or less, transforms the Angel, adjusts the event
/// (or sets life to 3 when already below 3) so the controller ends at 3 life, and causes the controller to lose if
/// the Angel didn't transform.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let player = cx.controller;
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let life = game.player(player).life;
    if life.saturating_sub(ev.amount) > 0 {
        return false;
    }
    let before_front = game.obj(cx.source).front.is_some();
    transform(game, cx.source);
    let transformed = game.obj(cx.source).front.is_some() != before_front;
    if life > 3 {
        ev.amount = life - 3;
    } else if life < 3 {
        ev.amount = 0;
        super::set_player_life_source_effect::set_life(game, player, 3);
    } else {
        ev.amount = 0;
    }
    if !transformed
        && !game.player(player).lost
        && !game.player(player).won
        && !cant_lose_or_win(game, player, false)
    {
        let mut lose_ev = Event::new(EventType::Loses, player);
        if !any_replacement(game, EventType::Loses) || !replace_event(game, &mut lose_ev, 0) {
            game.player_mut(player).lost = true;
            if log::kept(game) {
                let line = format!("{} has lost the game", log::player(player));
                log::inform(game, line);
            }
        }
    }
    false
}
