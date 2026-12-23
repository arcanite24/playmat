//! Rohirrim Chargers: "Whenever you exert a creature, reveal cards from the top of your library until you reveal
//! an Equipment card. Put that card onto the battlefield attached to that creature, then put the rest on the
//! bottom of your library in a random order." (`RohirrimChargersEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RohirrimChargers.RohirrimChargersEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lib = game.player(you).library.clone();
    if lib.is_empty() {
        return Some(());
    }
    let mut revealed: Vec<ObjId> = Vec::new();
    let mut found: Option<ObjId> = None;
    for &card in lib.iter().rev() {
        revealed.push(card);
        if game.obj(card).def.subtypes.iter().any(|s| s == "Equipment") {
            found = Some(card);
            break;
        }
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let shown = revealed.iter().map(|&c| (c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    if let Some(eq) = found {
        put_onto_battlefield(game, d, eq, you);
        if d.stopped() {
            return None;
        }
        if let Some(target) = cx.obj(0) {
            if game.obj(eq).zone == Zone::Battlefield && game.obj(target).zone == Zone::Battlefield {
                let target_zcc = game.obj(target).zcc;
                game.attach_to(eq, target, target_zcc);
            }
        }
        revealed.retain(|&c| c != eq);
    }
    if !revealed.is_empty() && !put_cards(game, d, you, &revealed, crate::card::PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
