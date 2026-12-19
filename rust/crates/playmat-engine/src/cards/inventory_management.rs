//! Inventory Management: "Split second. For each Aura and Equipment you control, you may attach it to a creature you
//! control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InventoryManagement.InventoryManagementEffect", apply)];

/// Lets the controller choose any number of Auras and Equipment they control, then for each chosen attachment
/// optionally choose a creature they control and attach it to that creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let attachments: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out
                && game.obj(id).controller == you
                && (game.has_subtype(id, "Aura") || game.has_subtype(id, "Equipment"))
        })
        .collect();
    let has_creature = game
        .battlefield
        .iter()
        .any(|&id| !game.obj(id).phased_out && game.obj(id).controller == you && game.has_type(id, CardType::Creature));
    if attachments.is_empty() || !has_creature {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &attachments, &attachments, 0, usize::MAX, &rule)?;
    for att in chosen {
        if game.obj(att).zone != Zone::Battlefield {
            continue;
        }
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| {
                !game.obj(id).phased_out && game.obj(id).controller == you && game.has_type(id, CardType::Creature)
            })
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let picked = choose_cards(game, d, you, &creatures, &creatures, 0, 1, &rule)?;
        if let Some(&creature) = picked.first() {
            if game.obj(creature).zone == Zone::Battlefield {
                let zcc = game.obj(creature).zcc;
                game.attach_to(att, creature, zcc);
            }
        }
    }
    Some(())
}
