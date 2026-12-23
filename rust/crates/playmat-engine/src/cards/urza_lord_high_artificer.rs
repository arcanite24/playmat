//! Urza, Lord High Artificer:
//! - "Tap an untapped artifact you control: Add {U}." (`UrzaLordHighArtificerManaEffect`)
//! - "{5}: Shuffle your library, then exile the top card. Until end of turn, you may play that card without
//!   paying its mana cost." (`UrzaLordHighArtificerEffect`)

use super::*;
use crate::card::{Color, Mana, ManaCost};
use crate::state::ResolvedStatic;

const CAST_HANDLER: &str = "UrzaLordHighArtificer.UrzaLordHighArtificerCastEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::mana("UrzaLordHighArtificer.UrzaLordHighArtificerManaEffect", net_mana, produce_mana),
    Handler::effect("UrzaLordHighArtificer.UrzaLordHighArtificerEffect", exile_top_and_play),
    Handler::as_though(CAST_HANDLER, AsThough::Play(may_play_free)),
];

fn net_mana(game: &Game, cx: &ManaCx) -> Mana {
    let count = game
        .battlefield
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            o.controller == cx.seat && !o.tapped && game.has_type(id, CardType::Artifact)
        })
        .count() as u32;
    Mana::of(Color::U, count)
}

fn produce_mana(_game: &mut Game, _d: &mut dyn Decider, _cx: &ManaCx) -> Option<Mana> {
    Some(Mana::of(Color::U, 1))
}

fn exile_top_and_play(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut lib = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    let Some(&top) = game.player(you).library.first() else { return Some(()) };
    game.move_to(top, Zone::Exile);
    if game.obj(top).zone != Zone::Exile {
        return Some(());
    }
    let zcc = game.obj(top).zcc;
    let Ok(effect) = serde_json::from_value::<EffectDef>(serde_json::json!({
        "class": "CardStatic",
        "handler": CAST_HANDLER,
    })) else {
        return Some(());
    };
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp,
        targets: vec![(Target::Obj(top), zcc)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn may_play_free(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let zcc = game.obj(id).zcc;
    if !cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == zcc) {
        return None;
    }
    Some(PlayWay { mana: Some(ManaCost::default()), costs: Vec::new() })
}
