//! Scrap Mastery: "Each player exiles all artifact cards from their graveyard, then sacrifices all artifacts they
//! control, then puts all cards they exiled this way onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScrapMastery.ScrapMasteryEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let order: Vec<Seat> = (0..seats).map(|i| (you + i) % seats).filter(|&s| !game.player(s).lost).collect();

    // Exile all artifact cards from each player's graveyard.
    let mut exiled: Vec<(Seat, Vec<(ObjId, u32)>)> = Vec::new();
    for &p in &order {
        let cards: Vec<ObjId> = game
            .player(p)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| game.has_type(c, CardType::Artifact))
            .collect();
        let mut tracked: Vec<(ObjId, u32)> = Vec::new();
        for c in cards {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile && !game.obj(c).token {
                tracked.push((c, game.obj(c).zcc));
            }
        }
        exiled.push((p, tracked));
    }

    // Sacrifice all artifacts each player controls.
    for &p in &order {
        let artifacts: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == p && game.has_type(id, CardType::Artifact))
            .collect();
        for id in artifacts {
            if game.obj(id).zone == Zone::Battlefield {
                sacrifice(game, id);
            }
        }
    }

    // Put all cards each player exiled this way onto the battlefield under their control.
    for (p, cards) in exiled {
        for (c, zcc) in cards {
            let obj = game.obj(c);
            if obj.zone == Zone::Exile && obj.zcc == zcc && !obj.token {
                put_onto_battlefield(game, d, c, p);
            }
        }
    }
    Some(())
}
