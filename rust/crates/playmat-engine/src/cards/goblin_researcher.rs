//! Goblin Researcher: "When Goblin Researcher enters, exile the top card of your library. During any turn you
//! attacked with Goblin Researcher, you may play that card."

use super::*;
use crate::state::ResolvedStatic;

const PLAY_HANDLER: &str = "GoblinResearcher.GoblinResearcherPlayEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GoblinResearcher.GoblinResearcherEffect", apply),
    Handler::as_though(PLAY_HANDLER, AsThough::Play(play_exiled)).lasting(),
];

/// Exiles the top card of the controller's library and registers a lasting `AsThough::Play` static allowing it to be
/// played during any turn the controller attacked with this Goblin Researcher.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&card) = game.player(you).library.first() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone != Zone::Exile {
        return Some(());
    }
    game.obj_mut(card).exiled_with = Some(cx.source);
    let card_zcc = game.obj(card).zcc;
    let handler = serde_json::from_value(serde_json::json!(PLAY_HANDLER)).ok()?;
    let effect = EffectDef::CardStatic {
        handler,
        args: vec![cx.source.0.0.to_string(), cx.source.1.to_string()],
        effects: Vec::new(),
        filters: Vec::new(),
        abilities: Vec::new(),
    };
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp,
        targets: vec![(Target::Obj(card), card_zcc)],
        until_turn_of: None,
        lasting: true,
    });
    Some(())
}

/// Allows playing the exiled card during any turn its controller attacked with the source Goblin Researcher.
fn play_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Exile || !cx.targets.iter().any(|(t, z)| *t == Target::Obj(id) && *z == o.zcc) {
        return None;
    }
    let (Some(src_raw), Some(src_zcc_s)) = (cx.args.first(), cx.args.get(1)) else {
        return None;
    };
    let (Ok(src_raw), Ok(src_zcc)) = (src_raw.parse::<u32>(), src_zcc_s.parse::<u32>()) else {
        return None;
    };
    if game.active == Some(seat) && game.attacked_this_turn.contains(&(ObjId(src_raw), src_zcc)) {
        Some(PlayWay::default())
    } else {
        None
    }
}
