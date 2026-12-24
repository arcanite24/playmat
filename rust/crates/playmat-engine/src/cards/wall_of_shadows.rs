//! Wall of Shadows: "Defender. Prevent all damage that would be dealt to Wall of Shadows by creatures it's blocking.
//! Wall of Shadows can't be the target of spells that can target only Walls or of abilities that can target only Walls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "WallOfShadows.CanTargetOnlyWallsPredicate",
    can_target_only_walls,
)];

/// Matches spells on the stack whose selected modes' targets all filter for permanents and include Wall (and no other
/// subtype predicate).
fn can_target_only_walls(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(item) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == id && i.ability.is_none() && i.delayed.is_none())
    else {
        return false;
    };
    let def = game.item_def(item);
    let mode_indices: Vec<usize> = if item.modes.is_empty() { vec![0] } else { item.modes.clone() };
    let mut saw_wall = false;
    for m in mode_indices {
        let (_, targets) = def.spell.mode(m);
        for t in targets {
            let TargetDef::TargetPermanent { filter, .. } = t else {
                return false;
            };
            for pred in &filter.0 {
                if let Pred::Subtype { s } = pred {
                    if s == "Wall" {
                        saw_wall = true;
                    } else {
                        return false;
                    }
                }
            }
        }
    }
    saw_wall
}
