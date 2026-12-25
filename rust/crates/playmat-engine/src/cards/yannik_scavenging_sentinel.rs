//! Yannik, Scavenging Sentinel: "When Yannik enters, exile another creature you control until Yannik leaves the
//! battlefield. When you do, distribute X +1/+1 counters among any number of target creatures, where X is the exiled
//! creature's power."

use super::*;
use crate::card::{Amount, Filter, Pred, TargetDef};
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("YannikScavengingSentinel.YannikScavengingSentinelEffect", apply)];

/// Exiles another creature the controller controls until Yannik leaves, then fires a reflexive trigger to distribute
/// X +1/+1 counters among any number of target creatures where X is the exiled creature's power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| o != src && game.obj(o).controller == you && game.has_type(o, CardType::Creature))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &possible, &possible, 1, 1, &rule)?;
    let Some(perm) = chosen.first().copied() else {
        return Some(());
    };
    let power = game.power_toughness(perm).0;
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).zone == Zone::Exile {
        game.obj_mut(perm).exiled_with = Some((src, zcc));
        game.exiled_until_leaves.push((src, zcc, perm));
    }
    if game.obj(perm).zone != Zone::Battlefield {
        let amount = power.max(0);
        // `TargetCreaturePermanentAmount(0, 0, 0)` has no targetable amount, so Java removes the reflexive trigger.
        if amount > 0 {
            let delayed = Delayed {
                rule: "distribute X +1/+1 counters among any number of target creatures, where X is the exiled creature's power.".into(),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![EffectDef::DistributeCountersEffect],
                source_zcc: zcc,
                fixed: Vec::new(),
                return_tapped: Vec::new(),
                targets: vec![TargetDef::TargetPermanent {
                    filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
                    min: 0,
                    max: amount as usize,
                    distribute: Some(Amount::Fixed(amount)),
                    x_count: false,
                    count: None,
                }],
                condition: None,
            };
            game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
        }
    }
    Some(())
}
