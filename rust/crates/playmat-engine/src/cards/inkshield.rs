//! Inkshield: "Prevent all combat damage that would be dealt to you this turn. For each 1 damage prevented this way, create a 2/1 white and black Inkling creature token with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Inkshield.InkshieldEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)
.effects(&["new CreateTokenEffect(new InklingToken())"])];

/// Preventable combat damage to you.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, true) && ev.player == cx.controller
}

/// Prevents all of the damage and creates that many Inkling tokens.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        if let Some(EffectDef::CreateTokenEffect { token, .. }) = cx.effects.first() {
            spawn_tokens(game, cx.source, cx.controller, token, prevented);
        }
    }
    true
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
