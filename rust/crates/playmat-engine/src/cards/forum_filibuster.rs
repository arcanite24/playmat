//! Forum Filibuster: "At the beginning of your upkeep, create a 2/1 white and black Inkling creature token
//! with flying. When you do, return up to one target Aura or Equipment card from your graveyard to the
//! battlefield attached to that token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ForumFilibuster.ForumFilibusterEffect", apply).tokens(&["InklingToken"]),
    Handler::effect("ForumFilibuster.ForumFilibusterAttachEffect", apply_attach),
];

fn create_token_ids(
    game: &mut Game,
    d: &mut dyn Decider,
    token: &crate::card::TokenDef,
    controller: Seat,
    source: ObjId,
) -> Option<Vec<(ObjId, u32)>> {
    let def = Arc::new(token.card());
    let mut token_controller = controller;
    let mut n = token_copies(game, controller, &def) as i32;
    if n > 0 && cards::any_replacement(game, cards::EventType::CreateToken) {
        let mut ev = cards::Event {
            amount: n,
            target: Some(source),
            combat: def.is(CardType::Creature),
            ..cards::Event::new(cards::EventType::CreateToken, controller)
        };
        if cards::replace_event(game, &mut ev, 0) {
            n = 0;
        } else {
            n = ev.amount.max(0);
            token_controller = ev.player;
        }
    }
    if n > 0 {
        token_image(game, token, source);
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
    Some(created)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token_def) = cx.tokens.first() else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
    let created = create_token_ids(game, d, token_def, you, src)?;
    let Some(&(token_id, token_zcc)) = created.first() else {
        return Some(());
    };
    let filter = crate::card::Filter(vec![
        crate::card::Pred::Owner { who: "you".into() },
        crate::card::Pred::Or {
            xs: vec![
                crate::card::Pred::Subtype { s: "Aura".into() },
                crate::card::Pred::Subtype { s: "Equipment".into() },
            ],
        },
    ]);
    let target = crate::card::TargetDef::TargetCardInGraveyard {
        filter,
        min: 0,
        max: 1,
        single: false,
        max_x: false,
        x_count: false,
        count: None,
        permanents: None,
        exiled: None,
    };
    let Ok(attach_effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardEffect",
        "handler": "ForumFilibuster.ForumFilibusterAttachEffect",
        "args": [token_id.0.to_string(), token_zcc.to_string()],
    })) else {
        return Some(());
    };
    let delayed = Delayed {
        rule: "When you do, return up to one target Aura or Equipment card from your graveyard to the battlefield attached to that token.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![attach_effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending.push(StackItem {
        delayed: Some(Arc::new(delayed)),
        ..StackItem::spell(src, you)
    });
    Some(())
}

fn aura_can_attach(game: &Game, card: ObjId, token: ObjId, you: Seat) -> bool {
    if !game.has_subtype(card, "Aura") {
        return true;
    }
    match game.obj(card).def.spell.targets.first() {
        Some(crate::card::TargetDef::TargetPermanent { filter, .. }) => {
            game.filter_matches(filter, you, Some(card), token)
        }
        _ => false,
    }
}

fn apply_attach(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token_id_raw) = cx.arg_int(0) else {
        return Some(());
    };
    let Some(token_zcc_raw) = cx.arg_int(1) else {
        return Some(());
    };
    let token_id = ObjId(token_id_raw as u32);
    let token_zcc = token_zcc_raw as u32;
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard || game.obj(card).token {
        return Some(());
    }
    if game.obj(token_id).zone != Zone::Battlefield || game.obj(token_id).zcc != token_zcc {
        return Some(());
    }
    let you = cx.controller();
    if game.protected_from(token_id, card) || !aura_can_attach(game, card, token_id, you) {
        return Some(());
    }
    let is_aura = game.has_subtype(card, "Aura");
    if is_aura {
        game.attach_entering = Some((card, token_id, token_zcc));
    }
    enter_battlefield(game, d, card, you, false);
    if is_aura && game.attach_entering.is_some_and(|(a, _, _)| a == card) {
        game.attach_entering = None;
    }
    if d.stopped() {
        return None;
    }
    if game.obj(card).zone == Zone::Battlefield
        && game.obj(token_id).zone == Zone::Battlefield
        && game.obj(token_id).zcc == token_zcc
    {
        game.attach_to(card, token_id, token_zcc);
        refresh_becomes(game);
    }
    Some(())
}
