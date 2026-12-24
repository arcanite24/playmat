//! Assemble the Entmoot: "Creatures you control have reach. Sacrifice this enchantment: Create three tapped X/X
//! green Treefolk creature tokens, where X is the amount of life you gained this turn. Put a reach counter on each
//! of them."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AssembleTheEntmoot.AssembleTheEntmootEffect", apply).tokens(&["SylvanOfferingTreefolkToken"]),
];

/// Creates three tapped X/X Treefolk tokens where X is the life the controller gained this turn, then puts a reach
/// counter on each of them.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(mut token) = cx.tokens.first().cloned() else {
        return Some(());
    };
    let x = game.player(you).life_gained;
    token.power = x;
    token.toughness = x;
    let first = game.objs.len();
    let e = EffectDef::CreateTokenEffect {
        token,
        amount: Amount::Fixed(3),
        tapped_and_attacking: false,
        tapped: true,
        attacking: false,
        sacrifice_at_end_of_combat: false,
        sacrifice_at_next_end_step: false,
        haste_until_end_of_turn: false,
        also: None,
        additional_tokens: Vec::new(),
        attach_source: None,
    };
    cx.run(game, d, &[e]);
    if d.stopped() {
        return None;
    }
    let made: Vec<ObjId> = (first..game.objs.len())
        .map(|i| ObjId(i as u32))
        .filter(|&o| game.obj(o).token && game.obj(o).zone == Zone::Battlefield)
        .collect();
    for t in made {
        if game.obj(t).zone == Zone::Battlefield {
            add_counters_by(game, t, "reach", 1, Some(you));
        }
    }
    Some(())
}
