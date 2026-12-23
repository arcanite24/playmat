//! Sekki, Seasons' Guide: "If damage would be dealt to Sekki, prevent that damage, remove that many +1/+1 counters from
//! Sekki, and create that many 1/1 colorless Spirit creature tokens."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SekkiSeasonsGuide.SekkiSeasonsGuideEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false) && ev.target == Some(cx.source)
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let damage = ev.amount;
    cx.prevent(ev, i32::MAX);
    if damage <= 0 {
        return true;
    }
    if game.obj(cx.source).zone == Zone::Battlefield {
        let cur = game.obj(cx.source).counter("+1/+1");
        let rem = cur.min(damage);
        if rem > 0 {
            game.obj_mut(cx.source).add_counters("+1/+1", -rem);
        }
    }
    let token = TokenDef {
        name: "Spirit".into(),
        class: "SpiritToken".into(),
        types: vec![CardType::Creature],
        colors: Vec::new(),
        subtypes: vec!["Spirit".into()],
        supertypes: Vec::new(),
        power: 1,
        toughness: 1,
        abilities: Vec::new(),
        all_creature_types: false,
        loyalty: None,
        images: std::collections::BTreeMap::new(),
        back: None,
        cost: String::new(),
    };
    let token_def = Arc::new(token.card());
    for _ in 0..damage {
        let id = game.create_obj(Arc::clone(&token_def), cx.controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        game.move_to(id, Zone::Battlefield);
    }
    true
}
