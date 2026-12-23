//! Saproling Burst: "Fading 7. Remove a fade counter from Saproling Burst: Create a green Saproling creature token.
//! It has 'This creature's power and toughness are each equal to the number of fade counters on Saproling Burst.'
//! When Saproling Burst leaves the battlefield, destroy all tokens created with Saproling Burst. They can't be
//! regenerated."

use super::*;
use crate::state::ResolvedStatic;

const TOKEN_PT: &str = "SaprolingBurst.SaprolingBurstTokenPtEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SaprolingBurst.SaprolingBurstCreateTokenEffect", create_token)
        .tokens(&["SaprolingToken"]),
    Handler::continuous(TOKEN_PT, token_pt_affects, Layer::SetPt(token_pt)).lasting(),
    Handler::trigger(
        "SaprolingBurst.SaprolingBurstLeavesBattlefieldTriggeredAbility",
        "new LeavesBattlefieldTriggeredAbility(new SaprolingBurstDestroyEffect())",
        any_batch,
    ),
    Handler::effect("SaprolingBurst.SaprolingBurstDestroyEffect", destroy_tokens),
];

fn create_token(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(token) = cx.tokens.first() else { return Some(()) };
    let before: Vec<ObjId> = game.battlefield.iter().copied().collect();
    cx.create_tokens(game, d, token, 1);
    if d.stopped() {
        return None;
    }
    let (src, src_zcc) = cx.source;
    let added: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| !before.contains(id) && game.obj(*id).token)
        .collect();
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": TOKEN_PT})).ok()?;
    for tok in added {
        let tok_zcc = game.obj(tok).zcc;
        game.exiled_for_source.push((src, src_zcc, tok));
        let timestamp = game.timestamp();
        game.card_statics.push(ResolvedStatic {
            effect: effect.clone(),
            source: src,
            controller: cx.controller(),
            timestamp,
            targets: vec![(Target::Obj(tok), tok_zcc)],
            until_turn_of: None,
            lasting: true,
        });
    }
    Some(())
}

fn token_pt_affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

fn token_pt(game: &Game, cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    let o = game.obj(cx.source);
    let n = if o.zone == Zone::Battlefield {
        o.counter("fade")
    } else {
        o.lki_counters.iter().find(|(c, _)| c == "fade").map_or(0, |(_, k)| *k)
    };
    (n, n)
}

fn destroy_tokens(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, src_zcc) = cx.source;
    let tokens: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter_map(|&(s, z, t)| {
            if s == src && (z == src_zcc || z + 1 == src_zcc) && game.obj(t).zone == Zone::Battlefield {
                Some(t)
            } else {
                None
            }
        })
        .collect();
    for tok in tokens {
        if game.obj(tok).zone == Zone::Battlefield {
            destroy_with(game, tok, false);
        }
    }
    Some(())
}
