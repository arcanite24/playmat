//! Inquisitor Eisenhorn: "You may reveal the first card you draw each turn as you draw it. Whenever you reveal an
//! instant or sorcery card this way, create Cherubael, a legendary 4/4 black Demon creature token with flying."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "InquisitorEisenhorn.InquisitorEisenhornReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller {
        return false;
    }
    if game.player(cx.controller).drawn != 0 {
        return false;
    }
    if game.player(cx.controller).library.is_empty() {
        return false;
    }
    game.get_turn_watch("inquisitor_eisenhorn", cx.source) == 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, _ev: &mut Event) -> Option<bool> {
    let Some(&top_id) = game.player(cx.controller).library.first() else {
        return Some(false);
    };
    let is_inst_or_sorc = {
        let o = game.obj(top_id);
        o.def.types.contains(&CardType::Instant) || o.def.types.contains(&CardType::Sorcery)
    };
    let name = game.obj(top_id).name().to_string();
    let msg = if is_inst_or_sorc {
        format!("Reveal first drawn card ({name}, you will create Cherubael)?")
    } else {
        format!("Reveal first drawn card ({name}, you won't create Cherubael)?")
    };
    let q = Query::YesNo { message: msg };
    let yes = loop {
        match ask(game, d, cx.controller, &q) {
            Answer::Bool(b) => break b,
            Answer::Stop => return None,
            _ => {}
        }
    };
    if !yes {
        return Some(false);
    }
    game.inc_turn_watch("inquisitor_eisenhorn", cx.source, 1);
    if is_inst_or_sorc {
        let token: TokenDef = serde_json::from_value(serde_json::json!({
            "class": "CherubaelToken",
            "name": "Cherubael",
            "supertypes": ["LEGENDARY"],
            "types": ["CREATURE"],
            "subtypes": ["Demon"],
            "colors": ["B"],
            "power": 4,
            "toughness": 4,
            "abilities": [{"class": "FlyingAbility"}]
        }))
        .ok()?;
        let def = Arc::new(token.card());
        let count = token_copies(game, cx.controller, &def);
        for _ in 0..count {
            let id = game.create_obj(def.clone(), cx.controller, Zone::Library);
            let o = game.obj_mut(id);
            o.token = true;
            o.trigger_order = (1 << 32) + id.0 as u64;
            enter_battlefield(game, d, id, cx.controller, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(false)
}
