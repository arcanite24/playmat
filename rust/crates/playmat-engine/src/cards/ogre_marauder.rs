//! Ogre Marauder: "Whenever Ogre Marauder attacks, it gains 'Ogre Marauder can't be blocked' until end of turn unless
//! defending player sacrifices a creature."

use super::*;
use crate::state::Grant;

pub const HANDLERS: &[Handler] = &[Handler::effect("OgreMarauder.OgreMarauderEffect", apply)];

/// Offers the defending player the choice to sacrifice a creature; if they do not, grants Ogre Marauder "can't be
/// blocked" until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(defender) = game.obj(src).attacking else { return Some(()) };
    if game.player(defender).lost {
        return Some(());
    }
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            !game.obj(p).phased_out && game.obj(p).controller == defender && game.has_type(p, CardType::Creature)
        })
        .collect();
    let mut paid = false;
    if !creatures.is_empty() {
        let name = game.obj(src).name().to_string();
        let msg = format!("Sacrifice a creature to prevent {name} from gaining \"{name} can't be blocked\"?");
        if choose_use(game, d, defender, &msg)? {
            let rule = item_rule(game, cx.item);
            let picked = choose_cards(game, d, defender, &creatures, &creatures, 1, 1, &rule)?;
            if let Some(&c) = picked.first() {
                if game.obj(c).zone == Zone::Battlefield {
                    sacrifice(game, c);
                    paid = true;
                }
            }
        }
    }
    if !paid && cx.source_on_battlefield(game) {
        Arc::make_mut(&mut game.grants).push(Grant {
            target: src,
            zcc: cx.source.1,
            ability: AbilityDef::CantBeBlockedSourceAbility,
            until_end_of_turn: true,
            until_turn_of: None,
        });
    }
    Some(())
}
