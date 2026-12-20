//! Azula, Cunning Usurper: "Firebending 2. When Azula enters, target opponent exiles a nontoken creature they control,
//! then they exile a nonland card from their graveyard. During your turn, you may cast cards exiled with Azula and you
//! may cast them as though they had flash. Mana of any type can be spent to cast those spells."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("AzulaCunningUsurper.AzulaCunningUsurperExileEffect", exile_cards),
    Handler::as_though("AzulaCunningUsurper.AzulaCunningUsurperCastEffect", AsThough::Play(cast_exiled)),
    Handler::as_though("AzulaCunningUsurper.AzulaCunningUsurperFlashEffect", AsThough::Flash(flash_exiled)),
    // Mana-of-any-type is enforced via `o.any_mana = true` when Azula exiles each card (cleared on zone change).
    // This registration keeps the transpiler mapped with the same condition as the flash effect.
    Handler::as_though("AzulaCunningUsurper.AzulaCunningUsurperManaEffect", AsThough::Flash(flash_exiled)),
];

/// Target opponent chooses a nontoken creature they control and a nonland card from their graveyard, then both are
/// exiled into Azula's exile zone with `any_mana` enabled.
fn exile_cards(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let mut to_exile = Vec::new();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == opp && game.has_type(o, CardType::Creature) && !game.obj(o).token)
        .collect();
    if !creatures.is_empty() {
        let picked = choose_cards(game, d, opp, &creatures, &creatures, 1, 1, "nontoken creature you control to exile")?;
        to_exile.extend(picked);
    }
    let gy_cards: Vec<ObjId> = game
        .player(opp)
        .graveyard
        .iter()
        .copied()
        .filter(|&c| !game.has_type(c, CardType::Land))
        .collect();
    if !gy_cards.is_empty() {
        let picked = choose_cards(game, d, opp, &gy_cards, &gy_cards, 1, 1, "nonland card from your graveyard to exile")?;
        to_exile.extend(picked);
    }
    let (src, zcc) = cx.source;
    for c in to_exile {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.exiled_with = Some((src, zcc));
            o.any_mana = true;
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    Some(())
}

fn exiled_by_azula_your_turn(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    if seat != cx.controller || game.active != Some(seat) {
        return false;
    }
    if game.obj(id).zone != Zone::Exile || game.has_type(id, CardType::Land) {
        return false;
    }
    let zcc = game.obj(cx.source).zcc;
    game.exiled_for_source.iter().any(|(s, z, c)| *s == cx.source && *z == zcc && *c == id)
}

fn cast_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    exiled_by_azula_your_turn(game, cx, seat, id).then(PlayWay::default)
}

fn flash_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> bool {
    exiled_by_azula_your_turn(game, cx, seat, id)
}
