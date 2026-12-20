//! Elder Spawn: "At the beginning of your upkeep, unless you sacrifice an Island, sacrifice this creature and it
//! deals 6 damage to you. This creature can't be blocked by red creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElderSpawn.ElderSpawnEffect", apply)];

/// Asks whether to sacrifice an Island; if declined, impossible, or cancelled, sacrifices the source (if still on
/// the battlefield) and deals 6 damage from it to its controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let want_sac = choose_use(game, d, you, "Sacrifice an Island?")?;
    let islands: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == you && game.has_subtype(p, "Island"))
        .collect();
    if want_sac && !islands.is_empty() {
        let chosen = choose_cards_with(game, d, you, &islands, &islands, 1, 1, "an Island to sacrifice", true)?;
        if let Some(&island) = chosen.first().filter(|&&i| game.obj(i).zone == Zone::Battlefield) {
            sacrifice(game, island);
            return Some(());
        }
    }
    if cx.source_on_battlefield(game) {
        sacrifice(game, src);
    }
    deal_damage(game, src, Target::Player(you), 6, false);
    Some(())
}
