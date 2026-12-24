//! Hostility: "If a spell you control would deal damage to an opponent, prevent that damage. Create a 3/1 red
//! Elemental Shaman creature token with haste for each 1 damage prevented this way."

use super::*;
use crate::card::{Color, TokenDef};

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Hostility.HostilityEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || ev.kind != EventType::DamagePlayer || !cx.opponent(ev.player) {
        return false;
    }
    let Some(src) = ev.source else {
        return false;
    };
    game.obj(src).zone == Zone::Stack
        && game
            .stack
            .iter()
            .any(|i| i.card == src && i.ability.is_none() && i.controller == cx.controller)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        let token = TokenDef {
            name: "Elemental Shaman Token".into(),
            class: "ElementalShamanToken".into(),
            types: vec![CardType::Creature],
            colors: vec![Color::R],
            subtypes: vec!["Elemental".into(), "Shaman".into()],
            supertypes: Vec::new(),
            power: 3,
            toughness: 1,
            abilities: vec![AbilityDef::HasteAbility],
            all_creature_types: false,
            loyalty: None,
            images: std::collections::BTreeMap::new(),
            back: None,
            cost: String::new(),
        };
        spawn_tokens(game, cx.source, cx.controller, &token, prevented);
    }
    true
}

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
