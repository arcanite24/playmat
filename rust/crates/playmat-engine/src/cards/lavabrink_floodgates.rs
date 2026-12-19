//! Lavabrink Floodgates: "At the beginning of each player's upkeep, that player may put a doom counter on Lavabrink
//! Floodgates or remove a doom counter from it. Then if it has three or more doom counters on it, sacrifice it. When
//! you do, it deals 6 damage to each creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LavabrinkFloodgates.LavabrinkFloodgatesEffect", apply)];

/// Active player chooses to add a doom counter, remove one, or do nothing. If three or more remain, the controller
/// sacrifices Lavabrink Floodgates and fires the reflexive damage-all trigger.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let choices =
        vec!["Add a doom counter".into(), "Remove a doom counter".into(), "Do nothing".into()];
    let q = Query::Choice { message: "Choose one".into(), choices: choices.clone() };
    let picked = loop {
        match ask(game, d, player, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    match picked.as_str() {
        "Add a doom counter" => {
            add_counters_by(game, src, "doom", 1, Some(player));
        }
        "Remove a doom counter" if game.obj(src).counter("doom") > 0 => {
            game.obj_mut(src).add_counters("doom", -1);
        }
        _ => {}
    }
    if game.obj(src).counter("doom") < 3 {
        return Some(());
    }
    sacrifice(game, src);
    if game.obj(src).zone == Zone::Battlefield {
        return Some(());
    }
    let delayed = Delayed {
        rule: "It deals 6 damage to each creature..".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::DamageAllEffect {
            amount: crate::card::Amount::Fixed(6),
            filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
        }],
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
