//! Inscription of Insight: "Target player creates an X/X blue Illusion creature token, where X is the number of cards
//! in their hand."

use super::*;
use crate::card::TokenDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("InscriptionOfInsight.InscriptionOfInsightEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let n = game.player(player).hand.len() as i32;
    let token: TokenDef = serde_json::from_value(serde_json::json!({
        "class": "CustomIllusionToken",
        "name": "Illusion Token",
        "types": ["CREATURE"],
        "subtypes": ["Illusion"],
        "colors": ["U"],
        "power": n,
        "toughness": n,
        "abilities": []
    }))
    .ok()?;
    let def = Arc::new(token.card());
    let count = token_copies(game, player, &def);
    for _ in 0..count {
        let id = game.create_obj(def.clone(), player, Zone::Library);
        let o = game.obj_mut(id);
        o.token = true;
        o.trigger_order = (1 << 32) + id.0 as u64;
        enter_battlefield(game, d, id, player, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
