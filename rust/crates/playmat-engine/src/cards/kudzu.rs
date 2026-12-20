//! Kudzu: "When enchanted land becomes tapped, destroy it. That land's controller attaches Kudzu to a land of their
//! choice."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Kudzu.KudzuEffect", apply)];

/// Destroys the enchanted land if still on the battlefield, then lets that land's controller attach Kudzu to a land
/// of their choice.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let kudzu = cx.source_id();
    let attached = {
        let o = game.obj(kudzu);
        if o.zcc == cx.source.1 {
            o.attached_to
        } else {
            o.lki_attached_to
        }
    };
    let Some((enchanted_land, _)) = attached else {
        return Some(());
    };
    let lands_controller = game.obj(enchanted_land).controller;
    if game.obj(enchanted_land).zone == Zone::Battlefield {
        destroy(game, enchanted_land);
    }
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.has_type(p, CardType::Land))
        .collect();
    if lands.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let Some(&chosen) = choose_cards(game, d, lands_controller, &lands, &lands, 1, 1, &rule)?.first() else {
        return Some(());
    };
    if cx.source_on_battlefield(game)
        && game.obj(chosen).zone == Zone::Battlefield
        && game.has_type(chosen, CardType::Land)
        && !game.protected_from(chosen, kudzu)
    {
        let zcc = game.obj(chosen).zcc;
        game.attach_to(kudzu, chosen, zcc);
    }
    Some(())
}
