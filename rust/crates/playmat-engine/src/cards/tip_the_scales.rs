//! Tip the Scales: "Sacrifice a creature. When you do, all creatures get -X/-X until end of turn, where X is the
//! sacrificed creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TipTheScales.TipTheScalesEffect", apply)];

/// Sacrifices a creature you control, then queues a reflexive trigger giving all creatures -X/-X until end of turn,
/// where X is the sacrificed creature's toughness.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 1, 1, &item_rule(game, cx.item))?;
    let Some(&perm) = chosen.first() else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let value = game.power_toughness(perm).1;
    sacrifice(game, perm);
    if game.obj(perm).zone == Zone::Battlefield || value < 1 {
        return Some(());
    }
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "BoostAllEffect",
        "power": -value,
        "toughness": -value,
        "duration": "EndOfTurn",
        "exclude_source": false,
        "filter": [{"p": "type", "t": "CREATURE"}]
    }))
    .ok()?;
    let delayed = Delayed {
        rule: format!("all creatures get -{value}/-{value} until end of turn."),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![effect],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
