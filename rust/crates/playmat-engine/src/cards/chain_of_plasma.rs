//! Chain of Plasma: "Chain of Plasma deals 3 damage to any target. Then that player or that permanent's controller
//! may discard a card. If the player does, they may copy this spell and may choose a new target for that copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChainOfPlasma.ChainOfPlasmaEffect", apply)];

/// Deals 3 damage to the target, then lets the targeted player or targeted permanent's controller discard a card to
/// copy this spell and choose a new target for the copy.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.target(0) else { return Some(()) };
    let affected = match target {
        Target::Player(p) => {
            deal_damage(game, cx.source_id(), Target::Player(p), 3, false);
            Some(p)
        }
        Target::Obj(o) => {
            if game.obj(o).zone == Zone::Battlefield {
                let ctrl = game.obj(o).controller;
                deal_damage(game, cx.source_id(), Target::Obj(o), 3, false);
                Some(ctrl)
            } else {
                None
            }
        }
    };
    let Some(affected) = affected else { return Some(()) };
    if choose_use(game, d, affected, "Discard a card to copy the spell?")? {
        let hand = game.player(affected).hand.clone();
        if !hand.is_empty() {
            let chosen = choose_cards(game, d, affected, &hand, &hand, 1, 1, "discard")?;
            if let Some(&c) = chosen.first() {
                discard_card(game, affected, c);
                game.discarded_cards();
                if let Some(original) = game
                    .stack
                    .iter()
                    .rev()
                    .find(|i| i.card == cx.source_id() && i.ability.is_none() && i.delayed.is_none())
                    .cloned()
                    .or_else(|| {
                        game.resolving_item
                            .as_ref()
                            .filter(|i| i.card == cx.source_id() && i.ability.is_none() && i.delayed.is_none())
                            .cloned()
                    })
                {
                    copy_spell_with(game, d, &original, affected, true, false)?;
                }
            }
        }
    }
    Some(())
}
