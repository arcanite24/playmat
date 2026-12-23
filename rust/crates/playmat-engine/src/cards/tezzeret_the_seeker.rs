//! Tezzeret the Seeker: "-X: Search your library for an artifact card with mana value X or less, put it onto the
//! battlefield, then shuffle."

use super::*;
use crate::card::{Cmp, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TezzeretTheSeeker.TezzeretTheSeekerEffect2", apply),
    Handler::continuous("TezzeretTheSeeker.TezzeretTheSeekerEffect3", affects_your_artifacts, Layer::CardType(artifact_creature))
        .and_layers(&[Layer::SetPt(five_five)]),
];

fn affects_your_artifacts(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.controller == cx.controller && game.has_type(id, CardType::Artifact)
}

fn artifact_creature(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

fn five_five(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (5, 5)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cmc = cx.item.x;
    let filter = Filter(vec![
        Pred::Type { t: CardType::Artifact },
        Pred::Mv { cmp: Cmp::FewerThan, n: cmc + 1 },
    ]);
    let found = search_library(game, d, you, &filter, 1, 1, cx.source_id())?;
    if !found.is_empty() && !put_cards(game, d, you, &found, crate::card::PutCards::Battlefield) {
        return None;
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
