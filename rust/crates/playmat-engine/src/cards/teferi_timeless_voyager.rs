//! Teferi, Timeless Voyager: "-8: Each creature target opponent controls phases out. Until the end of your next
//! turn, they can't phase in."

use super::*;
use crate::state::ResolvedStatic;

const CANT_PHASE_IN: &str = "TeferiTimelessVoyager.TeferiTimelessVoyagerPhaseEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TeferiTimelessVoyager.TeferiTimelessVoyagerEffect", apply),
    Handler::rule(CANT_PHASE_IN, Rule::CantPhaseIn(cant_phase_in)),
];

/// Phases out each active creature controlled by the target opponent and prevents them from phasing in until the end
/// of the controller's next turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out && game.obj(id).controller == opp && game.has_type(id, CardType::Creature)
        })
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let targets: Vec<(Target, u32)> = creatures.iter().map(|&id| (Target::Obj(id), game.obj(id).zcc)).collect();
    let until = if game.active == Some(you) { game.turn + game.seats() as u32 } else { game.turn + 1 };
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(CANT_PHASE_IN)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: vec![until.to_string()],
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp: ts,
        targets,
        until_turn_of: None,
        lasting: true,
    });
    for id in creatures {
        phase_out(game, id);
    }
    Some(())
}

fn cant_phase_in(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(until) = cx.arg_int(0).and_then(|v| u32::try_from(v).ok()) else { return false };
    if game.turn > until {
        return false;
    }
    let zcc = game.obj(id).zcc;
    cx.targets.iter().any(|&(t, z)| t == Target::Obj(id) && z == zcc)
}
