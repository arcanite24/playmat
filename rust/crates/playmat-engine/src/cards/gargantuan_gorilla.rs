//! Gargantuan Gorilla: "At the beginning of your upkeep, you may sacrifice a Forest. If you sacrifice a snow Forest
//! this way, Gargantuan Gorilla gains trample until end of turn. If you don't sacrifice a Forest, sacrifice Gargantuan
//! Gorilla and it deals 7 damage to you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GargantuanGorilla.GargantuanGorillaSacrificeEffect", apply)];

/// Offers to sacrifice a Forest you control. If a snow Forest is sacrificed, grants trample until end of turn.
/// Otherwise, sacrifices Gargantuan Gorilla and deals 7 damage to you.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let forests: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && !game.obj(p).phased_out && game.has_subtype(p, "Forest"))
        .collect();
    let wants = choose_use(game, d, you, "Sacrifice a Forest?")?;
    let mut paid = false;
    let mut was_snow = false;
    if wants && !forests.is_empty() {
        let rule = item_rule(game, cx.item);
        let picked = choose_cards(game, d, you, &forests, &forests, 1, 1, &rule)?;
        if let Some(&forest) = picked.first() {
            was_snow = game.is_snow(forest);
            sacrifice(game, forest);
            paid = true;
        }
    }
    if !paid {
        if cx.source_on_battlefield(game) {
            sacrifice(game, src);
        }
        deal_damage(game, src, Target::Player(you), 7, false);
    } else if was_snow && cx.source_on_battlefield(game) {
        grant(game, src, &AbilityDef::TrampleAbility);
    }
    Some(())
}
