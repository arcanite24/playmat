//! Scriv, the Obligator: "Flying. Deathtouch. Whenever Scriv enters or attacks, create a white Aura enchantment
//! token named Contract attached to target creature an opponent controls. The token has enchant creature and
//! 'Whenever enchanted creature attacks, it gets +2/+0 until end of turn if it's attacking one of your opponents.
//! Otherwise, its controller loses 2 life.'"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ScrivTheObligator.ScrivTheObligatorEffect", apply).tokens(&["ContractToken"]),
    Handler::effect("ContractToken.ContractTokenEffect", contract_effect),
];

/// Creates a Contract Aura token attached to the targeted creature an opponent controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let Some(tok_def) = cx.tokens.first() else {
        return Some(());
    };
    let def = Arc::new(tok_def.card());
    let mut token_controller = you;
    let mut n = token_copies(game, you, &def) as i32;
    if n > 0 && cards::any_replacement(game, cards::EventType::CreateToken) {
        let mut ev = cards::Event {
            amount: n,
            target: Some(cx.source_id()),
            combat: def.is(CardType::Creature),
            ..cards::Event::new(cards::EventType::CreateToken, you)
        };
        if cards::replace_event(game, &mut ev, 0) {
            n = 0;
        } else {
            n = ev.amount.max(0);
            token_controller = ev.player;
        }
    }
    if n > 0 {
        token_image(game, tok_def, cx.source_id());
    }
    for _ in 0..n {
        if game.obj(target).zone != Zone::Battlefield {
            break;
        }
        let target_zcc = game.obj(target).zcc;
        let token_def = made_token(game, token_controller, def.clone());
        let id = game.create_obj(token_def, token_controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        game.attach_entering = Some((id, target, target_zcc));
        enter_battlefield(game, d, id, token_controller, false);
        if game.attach_entering.is_some_and(|(a, _, _)| a == id) {
            game.attach_entering = None;
        }
        if d.stopped() {
            return None;
        }
    }
    Some(())
}

/// Contract token trigger: +2/+0 until end of turn if the enchanted creature is attacking an opponent of the
/// Aura's controller, otherwise that creature's controller loses 2 life.
fn contract_effect(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let attacking_opp = game.obj(creature).attacking.is_some_and(|def| def != you);
    if attacking_opp {
        let zcc = game.obj(creature).zcc;
        Arc::make_mut(&mut game.boosts).push(crate::state::Boost {
            target: creature,
            zcc,
            power: 2,
            toughness: 0,
            until_end_of_turn: true,
            until_turn_of: None,
            noncreature_too: false,
            switch: false,
        });
    } else {
        let ctrl = game.obj(creature).controller;
        lose_life(game, ctrl, 2);
    }
    Some(())
}
