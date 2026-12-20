//! White Plume Adventurer: "When White Plume Adventurer enters, you take the initiative. At the beginning of each
//! opponent's upkeep, untap a creature you control. If you've completed a dungeon, untap all creatures you control
//! instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WhitePlumeAdventurer.WhitePlumeAdventurerEffect", apply)];

/// If you control a tapped creature, untaps all creatures you control if you've completed a dungeon, or lets you
/// choose a tapped creature you control to untap otherwise.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let tapped: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.obj(p).controller == you && game.obj(p).tapped && game.has_type(p, CardType::Creature)
        })
        .collect();
    if tapped.is_empty() {
        return Some(());
    }
    if !game.player(you).completed_dungeons.is_empty() {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| game.obj(p).controller == you && game.has_type(p, CardType::Creature))
            .collect();
        for c in creatures {
            if game.obj(c).zone == Zone::Battlefield {
                untap_permanent(game, c);
            }
        }
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &tapped, &tapped, 1, 1, "Choose tapped creature you control")?;
    if let Some(&c) = chosen.first() {
        if game.obj(c).zone == Zone::Battlefield {
            untap_permanent(game, c);
        }
    }
    Some(())
}
