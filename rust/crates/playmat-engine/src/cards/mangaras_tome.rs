//! Mangara's Tome: "{2}: The next time you would draw a card this turn, instead put the top card of the exiled
//! pile into its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MangarasTome.MangarasTomeSearchEffect", search),
    Handler::replacement("MangarasTome.MangarasTomeReplacementEffect", &[EventType::DrawCard], applies, replace),
];

fn search(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let can_search = !cards::cant_search_library(game, you, you, src);
    let selected = if can_search {
        let limit = cards::search_limit(game, you, you).unwrap_or(usize::MAX);
        let library: Vec<ObjId> = game.player(you).library.iter().copied().take(limit).collect();
        let count = library.len().min(5);
        if count == 0 {
            Vec::new()
        } else {
            choose_cards_rounds_rule(game, d, you, &library, count, count, "search your library")?
        }
    } else {
        Vec::new()
    };

    let mut pile = Vec::new();
    for card in selected {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                let object = game.obj_mut(card);
                object.face_down = true;
                object.exiled_face_down = true;
                object.exiled_with = Some((src, zcc));
                pile.push(card);
            }
        }
    }
    game.rng.shuffle(&mut pile);
    game.exiled_for_source.extend(pile.iter().copied().map(|card| (src, zcc, card)));
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.left(game, 1) > 0 && ev.player == cx.controller
}

fn replace(game: &mut Game, cx: &StaticCx, _ev: &mut Event) -> bool {
    let zcc = game.obj(cx.source).zcc;
    let pile: Vec<ObjId> = game
        .exiled_for_source
        .iter()
        .filter(|(source, source_zcc, card)| {
            *source == cx.source && *source_zcc == zcc && game.obj(*card).zone == Zone::Exile
        })
        .map(|(_, _, card)| *card)
        .collect();
    if !pile.is_empty() {
        let idx = game.rng.next_int_bound(pile.len() as i32) as usize;
        let card = pile[idx];
        game.move_to(card, Zone::Hand);
    }
    cx.set_left(game, 0);
    true
}
