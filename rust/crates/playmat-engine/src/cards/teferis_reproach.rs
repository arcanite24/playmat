//! Teferi's Reproach: "Choose target opponent. Until that player's next turn, they gain protection from everything
//! and their life total can't change. All nonland permanents they control phase out. Exile Teferi's Reproach."

use super::*;
use crate::card::Filter;
use crate::state::ResolvedStatic;

const LIFE_HANDLER: &str = "TeferisReproach.TeferisReproachLifeEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TeferisReproach.TeferisReproachEffect", apply_reproach),
    Handler::replacement(
        LIFE_HANDLER,
        &[EventType::GainLife, EventType::LoseLife],
        life_applies,
        life_replace,
    ),
    Handler::effect("TeferisReproach.TeferisReproachPhaseOutEffect", phase_out_nonlands),
];

fn apply_reproach(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    game.player_abilities_until_next_turn.push((
        opp,
        AbilityDef::ProtectionAbility { filter: Filter::default(), permanent_only: false },
        cx.source_id(),
    ));
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": LIFE_HANDLER
    }))
    .ok()?;
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp: ts,
        targets: vec![(Target::Player(opp), 0)],
        until_turn_of: Some(opp),
        lasting: true,
    });
    Some(())
}

fn life_applies(_: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.target_player(0) == Some(ev.player) && ev.amount != 0
}

fn life_replace(_: &mut Game, _: &StaticCx, _: &mut Event) -> bool {
    true
}

fn phase_out_nonlands(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == opp && !game.has_type(id, CardType::Land)
        })
        .collect();
    for id in perms {
        game.phase_out(id, false);
    }
    Some(())
}
