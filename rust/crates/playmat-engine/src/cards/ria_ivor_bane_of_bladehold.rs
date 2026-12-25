//! Ria Ivor, Bane of Bladehold: "Battle cry. At the beginning of combat on your turn, the next time target
//! creature would deal combat damage to one or more players this combat, prevent that damage. If damage is
//! prevented this way, create that many 1/1 colorless Phyrexian Mite artifact creature tokens with toxic 1 and
//! 'This creature can't block.'"

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "RiaIvorBaneOfBladehold.RiaIvorBaneOfBladeholdEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, true)
        && ev.kind == EventType::DamagePlayer
        && cx.left(game, 1) > 0
        && cx.target_obj(game, 0).is_some_and(|t| game.obj(t).zone == Zone::Battlefield && ev.source == Some(t))
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    cx.set_left(game, 0);
    if prevented > 0 {
        let token = TokenDef {
            name: "Phyrexian Mite Token".into(),
            class: "PhyrexianMiteToken".into(),
            types: vec![CardType::Artifact, CardType::Creature],
            subtypes: vec!["Phyrexian".into(), "Mite".into()],
            power: 1,
            toughness: 1,
            abilities: vec![
                AbilityDef::ToxicAbility {
                    amount: 1,
                    rule: "toxic 1 <i>(Players dealt combat damage by this creature also get a poison counter.)</i>"
                        .into(),
                },
                AbilityDef::CantBlockAbility,
            ],
            ..Default::default()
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
