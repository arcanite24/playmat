//! Grinning Totem: "{2}, {T}, Sacrifice Grinning Totem: Search target opponent's library for a card and exile it.
//! Then that player shuffles. Until the beginning of your next upkeep, you may play that card. At the beginning of
//! your next upkeep, if you haven't played it, put it into its owner's graveyard."

use super::*;

const PUT_IN_GRAVEYARD: &str = "GrinningTotem.GrinningTotemPutIntoGraveyardEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GrinningTotem.GrinningTotemSearchAndExileEffect", apply),
    Handler::effect(PUT_IN_GRAVEYARD, put_in_graveyard),
];

/// Searches target opponent's library for a card, exiles it playable by you until the beginning of your next upkeep,
/// schedules putting it into its owner's graveyard at your next upkeep if still exiled, and shuffles that library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(opp) = cx.player(0) else { return Some(()) };

    let mut chosen = None;
    if !cards::cant_search_library(game, you, opp, src) {
        let mut library = game.player(opp).library.clone();
        if let Some(n) = cards::search_limit(game, you, opp) {
            library.truncate(n);
        }
        let mut shown = library.clone();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        game.searching = Some((shown, Vec::new()));
        let picked = search_library_cards_opp(game, d, you, &library)?;
        game.searching = None;
        chosen = picked.first().copied();
        if opp != you {
            let sources = game.trigger_sources();
            let fired = game.triggers(sources, |_, _, seat, t| {
                matches!(t, Trigger::OpponentSearchesLibrary) && seat != you
            });
            game.pending.extend(fired);
        }
    }

    if let Some(card) = chosen {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let seats = game.seats() as u32;
            let last_turn = match game.active {
                Some(active) if active == you => game.turn + seats.saturating_sub(1),
                Some(active) => {
                    let offset = ((you as u32 + seats - active as u32) % seats).max(1);
                    game.turn + offset - 1
                }
                None => game.turn,
            };
            let card_zcc = game.obj(card).zcc;
            let o = game.obj_mut(card);
            o.exiled_with = Some(cx.source);
            o.may_play = Some((you, last_turn));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.cast_only = false;

            let effect: EffectDef = serde_json::from_value(serde_json::json!({
                "class": "CardEffect",
                "handler": PUT_IN_GRAVEYARD
            }))
            .ok()?;
            let delayed = Delayed {
                rule: "At the beginning of your next upkeep, if you haven't played it, put it into its owner's graveyard."
                    .into(),
                sacrifice: Vec::new(),
                warp_exile: Vec::new(),
                effects: vec![effect],
                source_zcc: cx.source.1,
                fixed: vec![(card, card_zcc)],
                return_tapped: Vec::new(),
                targets: Vec::new(),
                condition: None,
            };
            game.at_first_upkeep
                .push(StackItem { delayed: Some(Arc::new(delayed)), ..StackItem::spell(src, you) });
        }
    }

    let mut library = game.player(opp).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(opp).library = library;
    Some(())
}

/// Prompts `seat` to pick one card from `candidates` during a library search.
fn search_library_cards_opp(
    game: &mut Game,
    d: &mut dyn Decider,
    seat: Seat,
    candidates: &[ObjId],
) -> Option<Vec<ObjId>> {
    if candidates.is_empty() {
        return Some(Vec::new());
    }
    let mut chosen = Vec::new();
    loop {
        match ask(game, d, seat, &Query::Cards { objs: candidates.to_vec(), required: false }) {
            Answer::Obj(o) if candidates.contains(&o) => {
                chosen.push(o);
                return Some(chosen);
            }
            Answer::Bool(_) => return Some(chosen),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
}

/// Delayed trigger: if the exiled card has not been played (still in exile with matching zcc), moves it to graveyard.
fn put_in_graveyard(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    for c in cx.objs(0) {
        if game.obj(c).zone == Zone::Exile && !game.obj(c).token {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
