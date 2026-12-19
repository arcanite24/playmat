//! Pyrrhic Revival: "Each player returns each creature card from their graveyard to the battlefield with an additional
//! -1/-1 counter on it."

use super::*;
use crate::state::ResolvedStatic;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PyrrhicRevival.PyrrhicRevivalEffect", apply),
    Handler::replacement(
        "PyrrhicRevival.PyrrhicRevivalM1M1",
        &[EventType::EntersBattlefield],
        m1m1_applies,
        m1m1_replace,
    )
    .lasting(),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let seats = game.seats();
    let mut to_battlefield: Vec<(ObjId, Seat, u32)> = Vec::new();
    for k in 0..seats {
        let seat = (cx.controller() + k) % seats;
        let gy = game.player(seat).graveyard.clone();
        for card in gy {
            if game.has_type(card, CardType::Creature) {
                let zcc = game.obj(card).zcc;
                to_battlefield.push((card, seat, zcc));
            }
        }
    }
    if to_battlefield.is_empty() {
        return Some(());
    }
    let ts = game.timestamp();
    let added = if let Ok(eff) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardStatic",
        "handler": "PyrrhicRevival.PyrrhicRevivalM1M1"
    })) {
        let targets: Vec<(Target, u32)> = to_battlefield.iter().map(|(c, _, z)| (Target::Obj(*c), *z)).collect();
        game.card_statics.push(ResolvedStatic {
            effect: eff,
            source: cx.source_id(),
            controller: cx.controller(),
            timestamp: ts,
            targets,
            until_turn_of: None,
            lasting: true,
        });
        true
    } else {
        false
    };
    let prev_together = std::mem::replace(
        &mut game.entering_together,
        to_battlefield.iter().map(|(c, _, _)| *c).collect(),
    );
    for (card, owner, _) in &to_battlefield {
        if game.obj(*card).zone == Zone::Graveyard {
            enter_battlefield(game, d, *card, *owner, false);
        }
    }
    game.entering_together = prev_together;
    if added {
        game.card_statics.retain(|r| !(r.source == cx.source_id() && r.timestamp == ts));
    }
    Some(())
}

fn m1m1_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.targets.iter().any(|(t, zcc)| *t == Target::Obj(id) && game.obj(id).zcc == zcc + 1)
}

fn m1m1_replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        add_entering_counters_by(game, id, "-1/-1", 1, Some(cx.controller));
    }
    false
}
