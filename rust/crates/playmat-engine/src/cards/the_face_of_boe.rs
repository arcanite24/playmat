//! The Face of Boe: "{T}: You may cast a spell with suspend from your hand. If you do, pay its suspend cost rather than
//! its mana cost. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheFaceOfBoe.TheFaceOfBoeEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|c| game.obj(*c).def.abilities.iter().any(|a| matches!(a, AbilityDef::SuspendAbility { .. })))
        .collect();
    let chosen = choose_cards(game, d, you, &hand, &possible, 0, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else { return Some(()) };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    let mut cost = ManaCost::default();
    let mut has_suspend = false;
    for a in &game.obj(card).def.abilities {
        if let AbilityDef::SuspendAbility { cost: c, .. } = a {
            if let Ok(parsed) = ManaCost::parse(c) {
                cost = cost.plus(&parsed);
                has_suspend = true;
            }
        }
    }
    if !has_suspend {
        return Some(());
    }
    game.cast_permit = Some((card, PlayWay { mana: Some(cost), costs: Vec::new() }));
    let cast = cast_allowed(game, d, you, card);
    game.cast_permit = None;
    if !cast && d.stopped() {
        return None;
    }
    Some(())
}
