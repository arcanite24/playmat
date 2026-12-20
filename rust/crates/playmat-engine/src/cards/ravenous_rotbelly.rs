//! Ravenous Rotbelly: "When Ravenous Rotbelly enters the battlefield, you may sacrifice up to three Zombies. When you
//! sacrifice one or more Zombies this way, each opponent sacrifices that many creatures."

use super::*;
use crate::card::Amount;
use crate::state::Delayed;

pub const HANDLERS: &[Handler] = &[Handler::effect("RavenousRotbelly.RavenousRotbellyEffect", apply)];

/// Lets you sacrifice up to three Zombies you control; if at least one is sacrificed, fires a reflexive trigger
/// making each opponent sacrifice that many creatures.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let zombies: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_subtype(p, "Zombie"))
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &zombies, &zombies, 0, 3, &rule)?;
    let mut amount = 0i32;
    for p in chosen {
        let before_zone = game.obj(p).zone;
        let before_zcc = game.obj(p).zcc;
        if before_zone == Zone::Battlefield {
            sacrifice(game, p);
            if game.obj(p).zone != Zone::Battlefield || game.obj(p).zcc != before_zcc {
                amount += 1;
            }
        }
    }
    if amount < 1 {
        return Some(());
    }
    let delayed = Delayed {
        rule: "Each opponent sacrifices that many creatures.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects: vec![EffectDef::SacrificeOpponentsEffect {
            filter: Filter(vec![Pred::Type { t: CardType::Creature }]),
            amount: Amount::Fixed(amount),
        }],
        source_zcc: zcc,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: Vec::new(),
        condition: None,
    };
    game.pending.push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
    Some(())
}
