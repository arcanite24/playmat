//! Bound // Determined (Bound): "Sacrifice a creature. Return up to X cards from your graveyard to your hand, where X
//! is the number of colors that creature was. Exile this card."
//! Determined: "Other spells you control can't be countered this turn. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BoundDetermined.BoundEffect", apply),
    Handler::rule("BoundDetermined.DeterminedEffect", Rule::CantBeCountered(other_your_spell)),
];

/// Other spells controlled by Determined's controller can't be countered this turn.
fn other_your_spell(game: &Game, cx: &StaticCx, spell: ObjId) -> bool {
    spell != cx.source
        && game
            .resolving_item
            .iter()
            .chain(game.stack.iter())
            .any(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none() && i.controller == cx.controller)
}

/// Sacrifices a creature you control, then returns up to X cards from your graveyard to your hand where X is the
/// sacrificed creature's color count.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            !game.obj(p).phased_out
                && game.obj(p).controller == you
                && game.has_type(p, CardType::Creature)
                && !cant_be_sacrificed(game, p)
        })
        .collect();
    if creatures.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let Some(&sac) = choose_cards(game, d, you, &creatures, &creatures, 1, 1, &rule)?.first() else {
        return Some(());
    };
    let color_count = game.colors(sac).len();
    sacrifice(game, sac);
    if color_count == 0 {
        return Some(());
    }
    let gy = game.player(you).graveyard.clone();
    if gy.is_empty() {
        return Some(());
    }
    let label = if color_count > 1 {
        format!("up to {color_count} cards from your graveyard")
    } else {
        "up to 1 card from your graveyard".into()
    };
    let chosen = choose_cards(game, d, you, &gy, &gy, 0, color_count, &label)?;
    for c in chosen {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
