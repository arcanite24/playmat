//! Rise of the Witch-king: "Each player sacrifices a creature. If you sacrificed a creature this way, you may return
//! another permanent card from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RiseOfTheWitchKing.RiseOfTheWitchKingEffect", apply)];

fn players_in_range(game: &Game, you: Seat) -> Vec<Seat> {
    let n = game.seats();
    (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect()
}

/// Each player chooses a creature they control to sacrifice. Other players' chosen creatures are sacrificed first,
/// then the controller's; if the controller sacrificed one, they may return a permanent card that was already in
/// their graveyard before their sacrifice to the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    let mut to_sacrifice: Vec<ObjId> = Vec::new();
    let mut yours: Option<ObjId> = None;
    for p in players_in_range(game, you) {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&o| game.obj(o).controller == p && game.has_type(o, CardType::Creature))
            .collect();
        if creatures.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &creatures, &creatures, 1, 1, &rule)?;
        if let Some(&perm) = chosen.first() {
            if p == you {
                yours = Some(perm);
            } else {
                to_sacrifice.push(perm);
            }
        }
    }
    for perm in to_sacrifice {
        sacrifice(game, perm);
    }
    // Snapshot your graveyard before sacrificing your creature (matching RiseOfTheWitchKing.java lines 105-107).
    let your_grave: Vec<ObjId> = game
        .player(you)
        .graveyard
        .iter()
        .copied()
        .filter(|c| game.obj(*c).def.is_permanent_card())
        .collect();
    let Some(y) = yours else {
        return Some(());
    };
    if game.obj(y).zone != Zone::Battlefield || game.obj(y).phased_out {
        return Some(());
    }
    let y_zcc = game.obj(y).zcc;
    sacrifice(game, y);
    if game.obj(y).zone == Zone::Battlefield && game.obj(y).zcc == y_zcc {
        return Some(());
    }
    if !your_grave.is_empty() {
        let chosen = choose_cards(game, d, you, &your_grave, &your_grave, 0, 1, &rule)?;
        if let Some(&card) = chosen.first() {
            if game.obj(card).zone == Zone::Graveyard {
                put_onto_battlefield(game, d, card, you);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
