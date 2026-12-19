//! Kalitas, Traitor of Ghet: "Lifelink. If a nontoken creature an opponent controls would die, instead exile that card and create a 2/2 black Zombie creature token. {2}{B}, Sacrifice another Vampire or Zombie: Put two +1/+1 counters on Kalitas, Traitor of Ghet."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "KalitasTraitorOfGhet.KalitasTraitorOfGhetEffect",
    &[EventType::ZoneChange],
    applies,
    replace,
)
.effects(&["new CreateTokenEffect(new ZombieToken())"])];

/// A nontoken creature an opponent controls dying (moving from battlefield to graveyard).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.from != Some(Zone::Battlefield) || ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(id) = ev.target else { return false };
    let o = game.obj(id);
    !o.token && cx.opponent(o.controller) && game.has_type(id, CardType::Creature)
}

/// Exiles the dying creature instead and creates a 2/2 black Zombie token.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    if let Some(EffectDef::CreateTokenEffect { token, .. }) = cx.effects.first() {
        spawn_tokens(game, cx.source, cx.controller, token, 1);
    }
    false
}

/// Creates `amount` tokens of `token` for `controller`, respecting token replacement effects.
fn spawn_tokens(game: &mut Game, source: ObjId, controller: Seat, token: &TokenDef, amount: i32) {
    let def = Arc::new(token.card());
    let mut token_controller = controller;
    let mut n = amount.saturating_mul(token_copies(game, controller, &def) as i32);
    if n > 0 && any_replacement(game, EventType::CreateToken) {
        let mut ev = Event {
            amount: n,
            target: Some(source),
            combat: def.is(CardType::Creature),
            ..Event::new(EventType::CreateToken, controller)
        };
        if replace_event(game, &mut ev, 0) {
            n = 0;
        } else {
            n = ev.amount.max(0);
            token_controller = ev.player;
        }
    }
    if n > 0 {
        token_image(game, token, source);
    }
    for _ in 0..n {
        let token_def = made_token(game, token_controller, def.clone());
        let id = game.create_obj(token_def, token_controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, &mut crate::decide::Passer, id, token_controller, false);
    }
}
