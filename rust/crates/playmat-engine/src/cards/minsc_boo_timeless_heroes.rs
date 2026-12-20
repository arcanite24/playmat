//! Minsc & Boo, Timeless Heroes: "-2: Sacrifice a creature. When you do, Minsc & Boo, Timeless Heroes deals X
//! damage to any target, where X is that creature's power. If the sacrificed creature was a Hamster, draw X cards."

use super::*;
use crate::card::Amount;

pub const HANDLERS: &[Handler] = &[Handler::effect("MinscBooTimelessHeroes.MinscBooTimelessHeroesEffect", apply)];

/// Sacrifices a creature you control and fires a reflexive trigger dealing damage equal to its power to any target,
/// also drawing that many cards if the sacrificed creature was a Hamster.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures = controlled_creatures(game, you);
    if creatures.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &creatures, &creatures, 1, 1, &rule)?;
    let Some(perm) = chosen.first().copied() else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(perm).0;
    let is_hamster = game.has_subtype(perm, "Hamster");
    sacrifice(game, perm);
    let mut effects = vec![EffectDef::DamageTargetEffect { amount: Amount::Fixed(power) }];
    if is_hamster {
        effects.push(EffectDef::DrawCardSourceControllerEffect { amount: Amount::Fixed(power) });
    }
    let target = TargetDef::TargetAnyTarget {
        min: 1,
        max: 1,
        another: false,
        not_first: false,
        distribute: None,
        x_count: false,
        count: None,
    };
    let delayed = Delayed {
        rule: "Deals X damage to any target, where X is that creature's power. If the sacrificed creature was a Hamster, draw X cards.".into(),
        sacrifice: Vec::new(),
        warp_exile: Vec::new(),
        effects,
        source_zcc: cx.source.1,
        fixed: Vec::new(),
        return_tapped: Vec::new(),
        targets: vec![target],
        condition: None,
    };
    game.pending
        .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(cx.source_id(), you) });
    Some(())
}
