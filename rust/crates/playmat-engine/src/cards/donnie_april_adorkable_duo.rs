//! Donnie & April, Adorkable Duo: "When Donnie & April enter, choose one or both. Each mode must target a different
//! player. - Target player draws two cards. - Target player returns an artifact, instant, or sorcery card from their
//! graveyard to their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "DonnieAndAprilAdorkableDuo.DonnieAndAprilAdorkableDuoEffect",
    apply,
)];

fn matches_card(game: &Game, c: ObjId) -> bool {
    let types = &game.obj(c).def.types;
    types.contains(&CardType::Artifact)
        || types.contains(&CardType::Instant)
        || types.contains(&CardType::Sorcery)
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else {
        return Some(());
    };
    let grave = game.player(p).graveyard.clone();
    let eligible: Vec<ObjId> = grave.iter().copied().filter(|&c| matches_card(game, c)).collect();
    if eligible.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(
        game,
        d,
        p,
        &grave,
        &eligible,
        1,
        1,
        "artifact, instant, or sorcery card to return to your hand",
    )?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Graveyard {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
