//! Stand or Fall: "At the beginning of combat on your turn, for each defending player, separate all creatures that
//! player controls into two piles and that player chooses one. Only creatures in the chosen piles can block this turn."

use super::*;
use crate::state::ResolvedStatic;

const CANT_BLOCK: &str = "StandOrFall.StandOrFallCantBlockEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("StandOrFall.StandOrFallEffect", apply),
    Handler::restriction(CANT_BLOCK, cant_block_applies, &[Restrict::CantBlock(always_true)]),
];

/// For each opponent, the controller separates that opponent's creatures into two piles and the opponent chooses
/// which pile can block this turn. All other creatures cannot block this turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut can_block: Vec<(Target, u32)> = Vec::new();
    let opps: Vec<Seat> = (1..game.seats()).map(|i| (you + i) % game.seats()).filter(|&p| !game.player(p).lost).collect();
    for opp in opps {
        let all: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                !game.obj(p).phased_out && game.obj(p).controller == opp && game.has_type(p, CardType::Creature)
            })
            .collect();
        let pile1 = choose_cards(game, d, you, &all, &all, 0, usize::MAX, "creatures to put in the first pile")?;
        let pile2: Vec<ObjId> = all.into_iter().filter(|id| !pile1.contains(id)).collect();
        let choose_first = choose_use(game, d, opp, "Choose which pile can block this turn.")?;
        let chosen = if choose_first { pile1 } else { pile2 };
        for id in chosen {
            can_block.push((Target::Obj(id), game.obj(id).zcc));
        }
    }
    let effect: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": CANT_BLOCK})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: src,
        controller: you,
        timestamp,
        targets: can_block.clone(),
        until_turn_of: None,
        lasting: false,
    });
    if log::kept(game) {
        let names: Vec<String> = can_block
            .iter()
            .filter_map(|(t, _)| if let Target::Obj(id) = t { Some(log::object(game, *id)) } else { None })
            .collect();
        log::inform(game, format!("Creatures that can block this turn: {}", names.join(", ")));
    }
    Some(())
}

/// Applies to any creature not in the chosen piles.
fn cant_block_applies(game: &Game, cx: &StaticCx, blocker: ObjId) -> bool {
    game.has_type(blocker, CardType::Creature)
        && !cx.targets.contains(&(Target::Obj(blocker), game.obj(blocker).zcc))
}

fn always_true(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}
