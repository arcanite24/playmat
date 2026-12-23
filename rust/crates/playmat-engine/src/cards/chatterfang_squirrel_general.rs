//! Chatterfang, Squirrel General: "Forestwalk. If one or more tokens would be created under your control, those
//! tokens plus that many 1/1 green Squirrel creature tokens are created instead. {B}, Sacrifice X Squirrels: Target
//! creature gets +X/-X until end of turn."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "ChatterfangSquirrelGeneral.ChatterfangSquirrelGeneralReplacementEffect",
    &[EventType::CreateToken],
    applies,
    replace_d,
)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && ev.amount > 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let count = ev.amount;
    if count <= 0 {
        return Some(false);
    }
    let token = TokenDef {
        name: "Squirrel".into(),
        class: "SquirrelToken".into(),
        types: vec![CardType::Creature],
        colors: vec![Color::G],
        subtypes: vec!["Squirrel".into()],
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
    for _ in 0..count {
        let id = game.create_obj(token_def.clone(), cx.controller, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, cx.controller, false);
        if d.stopped() {
            return None;
        }
    }
    Some(false)
}
