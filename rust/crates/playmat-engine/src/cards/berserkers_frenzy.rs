//! Berserker's Frenzy: "1-14 | Choose any number of creatures. They block this turn if able."

use super::*;
use crate::state::ResolvedStatic;

const STATIC_HANDLER: &str = "BerserkersFrenzy.BerserkersFrenzyMustBlockEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::condition("BerserkersFrenzyCondition", before_blockers),
    Handler::effect("BerserkersFrenzy.BerserkersFrenzyEffect", apply),
    Handler::requirement(
        "BerserkersFrenzy.BerserkersFrenzyMustBlockEffect",
        applies,
        &[Require::MustBlock(must_block)],
    ),
];

fn before_blockers(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.step.is_none_or(|step| step < crate::state::Step::DeclareBlockers)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Creature))
        .collect();
    // `HumanPlayer.choose(Outcome.Benefit, new TargetCreaturePermanent(0, Integer.MAX_VALUE))` still prompts once
    // with an empty candidate list (`required == false`) when there are no creatures on the battlefield.
    let max = creatures.len().max(1);
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 0, max, "creatures that block if able")?;
    if chosen.is_empty() {
        return Some(());
    }
    let targets: Vec<(Target, u32)> = chosen.into_iter().map(|id| (Target::Obj(id), game.obj(id).zcc)).collect();
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": STATIC_HANDLER,
    }))
    .ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp,
        targets,
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield && cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc)
}

fn must_block(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}
