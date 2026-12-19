//! Ezuri's Predation: "For each creature your opponents control, create a 4/4 green Phyrexian Beast creature token.
//! Each of those tokens fights a different one of those creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EzurisPredation.EzurisPredationEffect", apply).tokens(&["PhyrexianBeastToken"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let opp_creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.has_type(p, CardType::Creature)
                && game.obj(p).controller != controller
                && !game.is_ally(controller, game.obj(p).controller)
        })
        .collect();
    if opp_creatures.is_empty() {
        return Some(());
    }
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let base = Arc::new(token.card());
    let count = opp_creatures.len() * token_copies(game, controller, &base);
    let mut made = Vec::new();
    for _ in 0..count {
        let token_def = made_token(game, controller, base.clone());
        let id = game.create_obj(token_def, controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, controller, false);
        made.push(id);
    }
    for (tok, opp) in made.into_iter().zip(opp_creatures) {
        let tok_ok = game.obj(tok).zone == Zone::Battlefield && game.has_type(tok, CardType::Creature);
        let opp_ok = game.obj(opp).zone == Zone::Battlefield && game.has_type(opp, CardType::Creature);
        if tok_ok && opp_ok {
            let pt = game.power_toughness(tok).0;
            let po = game.power_toughness(opp).0;
            deal_damage(game, tok, Target::Obj(opp), pt, false);
            deal_damage(game, opp, Target::Obj(tok), po, false);
            fire_fight_triggers(game, tok, opp);
            if log::kept(game) {
                log::inform(game, format!("{} fights {}", log::object(game, tok), log::object(game, opp)));
            }
        }
    }
    Some(())
}
