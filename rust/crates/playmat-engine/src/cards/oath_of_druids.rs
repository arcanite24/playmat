//! Oath of Druids: "At the beginning of each player's upkeep, that player chooses target player who controls more
//! creatures than they do and is their opponent. The first player may reveal cards from the top of their library until
//! they reveal a creature card. If the first player does, that player puts that card onto the battlefield and all other
//! cards revealed this way into their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OathOfDruids.OathOfDruidsEffect", apply)];

/// The active player may reveal cards from the top of their library until revealing a creature card, putting that
/// creature card onto the battlefield and all other revealed cards into their graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else {
        return Some(());
    };
    if !choose_use(game, d, active, "Use this ability?")? {
        return Some(());
    }
    let library = game.player(active).library.clone();
    let mut revealed: Vec<ObjId> = Vec::new();
    let mut found: Option<ObjId> = None;
    let mut rest: Vec<ObjId> = Vec::new();
    for card in library {
        revealed.push(card);
        if game.has_type(card, CardType::Creature) {
            found = Some(card);
            break;
        }
        rest.push(card);
    }
    if log::kept(game) && !revealed.is_empty() {
        let names: Vec<String> = revealed.iter().map(|c| game.obj(*c).name().to_string()).collect();
        log::inform(game, format!("{} reveals {}", log::player(active), names.join(", ")));
    }
    if let Some(card) = found {
        if game.obj(card).zone == Zone::Library {
            put_onto_battlefield(game, d, card, active);
        }
    }
    for card in rest {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Graveyard);
        }
    }
    (!d.stopped()).then_some(())
}
