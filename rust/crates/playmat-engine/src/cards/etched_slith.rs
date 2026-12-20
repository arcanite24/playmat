//! Etched Slith: "Whenever Etched Slith deals combat damage to a player, put a +1/+1 counter on it. When you do, you
//! may remove a counter from another target permanent or opponent."

use super::*;

const REFLEXIVE_HANDLER: &str = "EtchedSlith.EtchedSlithEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EtchedSlith.EtchedSlithPutWhenDoEffect", apply),
    Handler::effect(REFLEXIVE_HANDLER, remove_counter),
];

/// Puts a +1/+1 counter on Etched Slith and fires a reflexive trigger for each counter added.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let before = game.obj(src).counter("+1/+1");
    add_counters_by(game, src, "+1/+1", 1, Some(you));
    let after = game.obj(src).counter("+1/+1");
    let added = (after - before).max(0);
    if added == 0 {
        return Some(());
    }
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardEffect",
        "handler": REFLEXIVE_HANDLER,
    }))
    .ok()?;
    let target = TargetDef::TargetPermanentOrPlayer {
        filter: Filter(vec![Pred::Another]),
        opponents: true,
        min: 1,
        max: 1,
    };
    for _ in 0..added {
        let delayed = Delayed {
            rule: "you may remove a counter from another target permanent or opponent.".into(),
            sacrifice: Vec::new(),
            warp_exile: Vec::new(),
            effects: vec![effect.clone()],
            source_zcc: cx.source.1,
            fixed: Vec::new(),
            return_tapped: Vec::new(),
            targets: vec![target.clone()],
            condition: None,
        };
        game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    }
    Some(())
}

/// Offers to remove one counter of each type from the targeted permanent or opponent, stopping after the first removed.
fn remove_counter(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.target(0) else { return Some(()) };
    match target {
        Target::Obj(o) => {
            if game.obj(o).zone != Zone::Battlefield {
                return Some(());
            }
            let kinds = java_hash_order(
                game.obj(o).counters.iter().filter(|(_, n)| *n > 0).map(|(k, _)| k.clone()).collect(),
            );
            for name in kinds {
                if choose_use(game, d, you, &format!("Remove a {name} counter?"))? {
                    let ob = game.obj_mut(o);
                    if ob.counter(&name) > 0 {
                        ob.add_counters(&name, -1);
                        ob.counters.retain(|(_, k)| *k > 0);
                    }
                    break;
                }
            }
        }
        Target::Player(seat) => {
            if game.player(seat).lost {
                return Some(());
            }
            let kinds = java_hash_order(
                game.player(seat).counters.iter().filter(|(_, n)| *n > 0).map(|(k, _)| k.clone()).collect(),
            );
            for name in kinds {
                if choose_use(game, d, you, &format!("Remove a {name} counter?"))? {
                    let counters = &mut game.player_mut(seat).counters;
                    if let Some((_, count)) = counters.iter_mut().find(|(k, _)| *k == name) {
                        *count -= 1;
                    }
                    counters.retain(|(_, k)| *k > 0);
                    break;
                }
            }
        }
    }
    Some(())
}
