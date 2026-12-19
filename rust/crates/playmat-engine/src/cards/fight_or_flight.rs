//! Fight or Flight: "At the beginning of combat on each opponent's turn, separate all creatures that player controls
//! into two piles. Only creatures in the pile of their choice can attack this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FightOrFlight.FightOrFlightEffect", apply),
    Handler::restriction("FightOrFlight.CantAttackExcept", applies, &[Restrict::CantAttack(cant_attack_fn)]),
];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.has_type(id, CardType::Creature)
        && !cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && game.obj(id).zcc == *z)
}

fn cant_attack_fn(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

/// Separates the attacking opponent's creatures into two piles, lets them choose which pile can attack, and adds an
/// end-of-turn restriction forbidding all other creatures from attacking.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(attacking) = game.active else {
        return Some(());
    };
    let all: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == attacking && game.has_type(p, CardType::Creature))
        .collect();
    let pile1 = choose_cards(game, d, controller, &all, &all, 0, usize::MAX, "")?;
    let pile2: Vec<ObjId> = all.into_iter().filter(|p| !pile1.contains(p)).collect();
    let choice = choose_use(game, d, attacking, "Choose which pile can attack this turn.")?;
    let can_attack = if choice { pile1 } else { pile2 };
    let ts = game.timestamp();
    let targets: Vec<(Target, u32)> = can_attack.iter().map(|&o| (Target::Obj(o), game.obj(o).zcc)).collect();
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": "FightOrFlight.CantAttackExcept",
    }))
    .ok()?;
    game.card_statics.push(crate::state::ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller,
        timestamp: ts,
        targets,
        until_turn_of: None,
        lasting: false,
    });
    if log::kept(game) {
        let names = can_attack.iter().map(|&p| log::object(game, p)).collect::<Vec<_>>().join(", ");
        log::inform(game, format!("Creatures that can attack this turn: {}", names));
    }
    Some(())
}
