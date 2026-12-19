//! The Ring Goes South: "The Ring tempts you. Then reveal cards from the top of your library until you reveal X land
//! cards, where X is the number of legendary creatures you control. Put those land cards onto the battlefield tapped
//! and the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheRingGoesSouth.TheRingGoesSouthEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game
        .battlefield
        .iter()
        .filter(|id| {
            game.obj(**id).controller == you
                && game.has_type(**id, CardType::Creature)
                && game.has_supertype(**id, "LEGENDARY")
        })
        .count();
    if count == 0 {
        return Some(());
    }
    let mut revealed = Vec::new();
    let mut lands = Vec::new();
    let lib = game.player(you).library.clone();
    for c in lib {
        revealed.push(c);
        if game.has_type(c, CardType::Land) {
            lands.push(c);
        }
        if lands.len() >= count {
            break;
        }
    }
    if log::kept(game) && !revealed.is_empty() {
        let names = revealed.iter().map(|c| log::object(game, *c)).collect::<Vec<_>>().join(", ");
        log::inform(
            game,
            format!("{} reveals {names} ({})", log::player(you), log::object(game, cx.source_id())),
        );
    }
    if !lands.is_empty() && !put_cards(game, d, you, &lands, crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    let rest: Vec<ObjId> = revealed.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();
    if !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    Some(())
}
