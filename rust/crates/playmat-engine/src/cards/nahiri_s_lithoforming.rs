//! Nahiri's Lithoforming: "Sacrifice X lands. For each land sacrificed this way, draw a card. You may play X
//! additional lands this turn. Lands you control enter the battlefield tapped this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("NahirisLithoforming.NahirisLithoformingSacrificeEffect", apply),
    Handler::replacement(
        "NahirisLithoforming.PermanentsEnterBattlefieldTappedEffect",
        &[EventType::EntersBattlefield],
        enters_tapped_applies,
        enters_tapped_replace,
    )
    .args(&["filter", "text"]),
];

/// Sacrifices X lands (up to the number you control), draws a card for each land sacrificed this way, and allows
/// playing X additional lands this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x;
    if x <= 0 {
        return Some(());
    }
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == you && game.has_type(*id, CardType::Land))
        .collect();
    let land_count = (x as usize).min(lands.len());
    let mut chosen: Vec<ObjId> = Vec::new();
    while chosen.len() < land_count {
        let possible: Vec<ObjId> = lands.iter().copied().filter(|id| !chosen.contains(id)).collect();
        if possible.is_empty() {
            break;
        }
        match ask(game, d, you, &Query::Cards { objs: possible.clone(), required: true }) {
            Answer::Obj(o) if possible.contains(&o) => chosen.push(o),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
    let mut sacrificed = 0usize;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield {
            let before = game.player(you).sacrificed;
            sacrifice(game, id);
            if game.player(you).sacrificed > before {
                sacrificed += 1;
            }
        }
    }
    draw(game, you, sacrificed);
    cx.run(game, d, &[EffectDef::PlayAdditionalLandsThisTurnEffect { amount: x as u32 }]);
    Some(())
}

/// `PermanentsEnterBattlefieldTappedEffect(StaticFilters.FILTER_CONTROLLED_PERMANENT_LANDS, Duration.EndOfTurn)`
fn enters_tapped_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|id| cx.matches(game, 0, id))
}

fn enters_tapped_replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        game.obj_mut(id).tapped = true;
    }
    false
}
