//! G'raha Tia, Scion Reborn: "create a 1/1 colorless Hero creature token and put X +1/+1 counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("GrahaTiaScionReborn.GrahaTiaScionRebornValue", cast_spell_mv),
    Handler::effect("GrahaTiaScionReborn.GrahaTiaScionRebornEffect", apply).tokens(&["HeroToken"]),
];

fn cast_spell_mv(game: &Game, _you: Seat, _src: ObjId, _x: i32) -> i32 {
    let Some(spell) = game.resolving_item.as_ref().and_then(|i| i.cast_spell) else {
        return 0;
    };
    let o = game.obj(spell);
    o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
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
    let count = cx.item.cast_spell.map_or(0, |s| {
        let o = game.obj(s);
        o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32
    });
    if count >= 1 {
        for (tid, tzcc) in created {
            if game.obj(tid).zone == Zone::Battlefield && game.obj(tid).zcc == tzcc {
                add_counters_by(game, tid, "+1/+1", count, Some(you));
            }
        }
    }
    Some(())
}
