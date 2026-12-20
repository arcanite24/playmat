//! Ratonhnhaketon: "Whenever Ratonhnhaketon deals combat damage to a player, create a 1/1 black Assassin creature token
//! with menace. When you do, return target Equipment card from your graveyard to the battlefield, then attach it to
//! that token."

use super::*;
use crate::card::TargetDef;
use crate::state::Delayed;

const RETURN: &str = "Ratonhnhaketon.RatonhnhaketonTokenEffect_Return";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Ratonhnhaketon.RatonhnhaketonTokenEffect", apply).tokens(&["AssassinMenaceToken"]),
    Handler::effect(RETURN, return_and_attach),
];

/// Creates a 1/1 black Assassin token with menace (respecting token replacements), then fires a reflexive trigger
/// for each created token to return and attach an Equipment card from your graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let def = Arc::new(token.card());
    let mut token_controller = you;
    let mut n = token_copies(game, you, &def) as i32;
    if n > 0 && cards::any_replacement(game, cards::EventType::CreateToken) {
        let mut ev = cards::Event {
            amount: n,
            target: Some(src),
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
        token_image(game, token, src);
    }
    let mut created = Vec::new();
    for _ in 0..n {
        let token_def = made_token(game, token_controller, def.clone());
        let id = game.create_obj(token_def, token_controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, token_controller, false);
        if d.stopped() {
            return None;
        }
        created.push((id, game.obj(id).zcc));
    }
    for (tid, tzcc) in created {
        if game.obj(tid).zone != Zone::Battlefield || game.obj(tid).zcc != tzcc {
            continue;
        }
        let ret_effect: EffectDef = serde_json::from_value(serde_json::json!({
            "class": "CardEffect",
            "handler": RETURN,
            "args": [tid.0.to_string(), tzcc.to_string()],
        }))
        .ok()?;
        let target = TargetDef::TargetCardInGraveyard {
            filter: Filter(vec![Pred::Subtype { s: "Equipment".into() }, Pred::Owner { who: "you".into() }]),
            min: 1,
            max: 1,
            single: false,
            max_x: false,
            x_count: false,
            count: None,
            permanents: None,
            exiled: None,
        };
        let delayed = Delayed {
            rule: "return target Equipment card from your graveyard to the battlefield, then attach it to that token"
                .into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![ret_effect],
            source_zcc: zcc,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: vec![target],
            condition: None,
        };
        game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}

/// Returns the targeted Equipment card from your graveyard to the battlefield and attaches it to the saved token.
fn return_and_attach(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).token {
        return Some(());
    }
    let you = cx.controller();
    let Some(tid) = cx.arg_int(0).and_then(|v| u32::try_from(v).ok()).map(ObjId) else {
        return Some(());
    };
    let Some(tzcc) = cx.arg_int(1).and_then(|v| u32::try_from(v).ok()) else {
        return Some(());
    };
    put_onto_battlefield(game, d, card, you);
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield
        && tid.0 < game.objs.len() as u32
        && game.obj(tid).zone == Zone::Battlefield
        && game.obj(tid).zcc == tzcc
        && !game.protected_from(tid, card)
    {
        game.attach_to(card, tid, tzcc);
        refresh_becomes(game);
    }
    Some(())
}
