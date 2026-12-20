//! Serendib Djinn: "At the beginning of your upkeep, sacrifice a land. If you sacrifice an Island this way, Serendib
//! Djinn deals 3 damage to you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SerendibDjinn.SerendibDjinnEffect", apply)];

/// Controller sacrifices a land; if it was an Island, the source deals 3 damage to the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.obj(*p).controller == you && game.has_type(*p, CardType::Land))
        .collect();
    if lands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &lands, &lands, 1, 1, &item_rule(game, cx.item))?;
    if let Some(&land) = chosen.first() {
        let is_island = game.has_subtype(land, "Island");
        sacrifice(game, land);
        if is_island {
            deal_damage(game, cx.source_id(), Target::Player(you), 3, false);
        }
    }
    Some(())
}
