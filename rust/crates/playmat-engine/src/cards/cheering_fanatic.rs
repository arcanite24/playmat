//! Cheering Fanatic: "Whenever Cheering Fanatic attacks, choose a card name. Spells with the chosen name cost {1}
//! less to cast this turn."

use super::*;
use crate::card::ManaCost;
use crate::state::ResolvedStatic;

const REDUCE_HANDLER: &str = "CheeringFanatic.SpellsCostReduction";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CheeringFanatic.CheeringFanaticEffect", apply)
        .effects(&["new ChooseACardNameEffect(ChooseACardNameEffect.TypeOfName.ALL)"]),
    Handler::cost(REDUCE_HANDLER, CostKind::Reduce, has_chosen_name, one_less),
];

/// Prompts for a card name, then installs an end-of-turn cost reduction static for spells with that name.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let before = game.names_chosen.len();
    cx.run(game, d, cx.effects);
    if d.stopped() {
        return None;
    }
    let name = game.names_chosen.get(before).map(|(_, n)| n.clone())?;
    let handler: StaticHandler = serde_json::from_value(serde_json::json!(REDUCE_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: vec![name],
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp,
        targets: Vec::new(),
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

/// True when casting a spell whose name matches the chosen name saved in `args[0]`.
fn has_chosen_name(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() {
        return false;
    }
    let Some(name) = cx.args.first() else {
        return false;
    };
    game.obj(of.card).name() == name.as_str() || of.face.name == name.as_str()
}

/// Reduces the generic mana cost by 1.
fn one_less(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(1);
}
