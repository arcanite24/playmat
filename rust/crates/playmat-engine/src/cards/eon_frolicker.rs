//! Eon Frolicker: "Flying. When Eon Frolicker enters, if you cast it, target opponent takes an extra turn after this
//! one. Until your next turn, you and planeswalkers you control gain protection from that player."

use super::*;
use crate::state::ResolvedStatic;

const PROTECT_DMG: &str = "EonFrolicker.EonFrolickerProtectDamage";
const PROTECT_TGT: &str = "EonFrolicker.EonFrolickerProtectTarget";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EonFrolicker.EonFrolickerEffect", apply),
    Handler::replacement(
        PROTECT_DMG,
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        applies_dmg,
        prevent_dmg,
    )
    .until_your_next_turn(),
    Handler::rule(PROTECT_TGT, Rule::CantBeTargeted(cant_target)).until_your_next_turn(),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let you = cx.controller();
    let src = cx.source_id();
    game.extra_turns.push(opp);
    for name in [PROTECT_DMG, PROTECT_TGT] {
        if let Ok(handler) = serde_json::from_value::<StaticHandler>(serde_json::json!(name)) {
            let effect = EffectDef::CardStatic {
                handler,
                args: Vec::new(),
                effects: Vec::new(),
                filters: Vec::new(),
                abilities: Vec::new(),
            };
            let timestamp = game.timestamp();
            game.card_statics.push(ResolvedStatic {
                effect,
                source: src,
                controller: you,
                timestamp,
                targets: vec![(Target::Player(opp), 0)],
                until_turn_of: Some(you),
                lasting: false,
            });
        }
    }
    Some(())
}

fn applies_dmg(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(opp) = cx.target_player(0) else {
        return false;
    };
    if !ev.preventable {
        return false;
    }
    let from_opp = ev.source.is_some_and(|s| game.obj(s).controller == opp);
    if !from_opp {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev.target.is_some_and(|id| {
            let o = game.obj(id);
            o.controller == cx.controller && game.has_type(id, CardType::Planeswalker)
        }),
        _ => false,
    }
}

fn prevent_dmg(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}

fn cant_target(game: &Game, cx: &StaticCx, seat: Seat, _src: ObjId, id: ObjId) -> bool {
    let Some(opp) = cx.target_player(0) else {
        return false;
    };
    if seat != opp {
        return false;
    }
    let o = game.obj(id);
    o.controller == cx.controller && game.has_type(id, CardType::Planeswalker)
}
