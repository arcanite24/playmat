//! Estrid, the Masked: "-1: Create a white Aura enchantment token named Mask attached to another target permanent. The token has enchant permanent and umbra armor."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EstridTheMasked.EstridTheMaskedTokenEffect", apply).tokens(&["MaskToken"]),
    Handler::effect("EstridTheMasked.EstridTheMaskedGraveyardEffect", return_enchantments),
];

/// Mills seven cards, then returns all non-Aura enchantment cards from your graveyard to the battlefield,
/// then does the same for Aura cards.
fn return_enchantments(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mill_eff = EffectDef::MillCardsControllerEffect { amount: crate::card::Amount::Fixed(7) };
    cx.run(game, d, &[mill_eff]);
    if d.stopped() {
        return None;
    }
    let non_auras: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| {
            let def = &game.obj(c).def;
            def.types.contains(&CardType::Enchantment) && !def.subtypes.iter().any(|s| s == "Aura")
        })
        .collect();
    for c in non_auras {
        if game.obj(c).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, c, you);
            if d.stopped() {
                return None;
            }
        }
    }
    let auras: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| {
            let def = &game.obj(c).def;
            def.types.contains(&CardType::Enchantment) && def.subtypes.iter().any(|s| s == "Aura")
        })
        .collect();
    for c in auras {
        if game.obj(c).zone == Zone::Graveyard {
            put_onto_battlefield(game, d, c, you);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}

/// Creates a Mask Aura token entering the battlefield attached to the target permanent.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(to) = cx.obj(0) else { return Some(()) };
    if game.obj(to).zone != Zone::Battlefield {
        return Some(());
    }
    let to_zcc = game.obj(to).zcc;
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let def = std::sync::Arc::new(token.card());
    let controller = cx.controller();
    let mut token_controller = controller;
    let mut n = token_copies(game, controller, &def) as i32;
    if n > 0 && any_replacement(game, EventType::CreateToken) {
        let mut ev = Event {
            amount: n,
            target: Some(cx.source_id()),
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
        token_image(game, token, cx.source_id());
    }
    for _ in 0..n {
        let token_def = made_token(game, token_controller, def.clone());
        let id = game.create_obj(token_def, token_controller, Zone::Library);
        {
            let o = game.obj_mut(id);
            o.token = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
        }
        game.attach_entering = Some((id, to, to_zcc));
        enter_battlefield(game, d, id, token_controller, false);
        if game.attach_entering.is_some_and(|(a, _, _)| a == id) {
            game.attach_entering = None;
        }
    }
    Some(())
}
