//! Nettlevine Blight: "Enchant creature or land. Enchanted permanent has \"At the beginning of your end step,
//! sacrifice this permanent and attach Nettlevine Blight to a creature or land you control.\""

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("NettlevineBlight.NettlevineBlightEffect", apply)];

/// Sacrifices the enchanted permanent and has its controller attach Nettlevine Blight to a creature or land they
/// control that it can enchant (without targeting).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Battlefield || game.obj(src).zcc != cx.source.1 {
        return Some(());
    }
    let Some((enchanted, ench_zcc)) = game.obj(src).attached_to else {
        return Some(());
    };
    let mut new_ctrl = None;
    if game.obj(enchanted).zone == Zone::Battlefield && game.obj(enchanted).zcc == ench_zcc {
        new_ctrl = Some(game.obj(enchanted).controller);
        sacrifice(game, enchanted);
    }
    let Some(new_ctrl) = new_ctrl else {
        return Some(());
    };
    let possible: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            o != src
                && game.obj(o).controller == new_ctrl
                && (game.has_type(o, CardType::Creature) || game.has_type(o, CardType::Land))
                && !game.protected_from(o, src)
        })
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, new_ctrl, &possible, &possible, 1, 1, &rule)?;
    if let Some(&to) = chosen.first() {
        if game.obj(to).zone == Zone::Battlefield && game.obj(src).zone == Zone::Battlefield {
            let z = game.obj(to).zcc;
            game.attach_to(src, to, z);
            refresh_becomes(game);
        }
    }
    Some(())
}
