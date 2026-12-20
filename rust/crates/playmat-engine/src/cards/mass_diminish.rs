//! Mass Diminish: "Until your next turn, creatures target player controls have base power and toughness 1/1."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MassDiminish.MassDiminishEffect", apply),
    Handler::continuous("MassDiminish.MassDiminishPtEffect", is_affected, Layer::SetPt(one_one))
        .until_your_next_turn(),
];

/// Locks in all active creatures controlled by target player and sets their base power and toughness to 1/1 until
/// the controller's next turn (`SetBasePowerToughnessAllEffect(1, 1, Duration.UntilYourNextTurn, filter)`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let creatures: Vec<Target> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == target_player && game.has_type(id, CardType::Creature)
        })
        .map(Target::Obj)
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let handler = serde_json::from_value(serde_json::json!("MassDiminish.MassDiminishPtEffect")).ok()?;
    let e = EffectDef::CardStatic {
        handler,
        args: Vec::new(),
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    cx.run_on(game, d, &[e], creatures);
    Some(())
}

/// Matches any permanent that was locked in when Mass Diminish resolved.
fn is_affected(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.targets.iter().any(|(t, zcc)| *t == Target::Obj(id) && game.obj(id).zcc == *zcc)
}

/// Sets base power and toughness to 1/1 (layer 7b).
fn one_one(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (1, 1)
}
