//! Sisay, Weatherlight Captain: "Sisay, Weatherlight Captain gets +1/+1 for each color among other legendary
//! permanents you control. {W}{U}{B}{R}{G}: Search your library for a legendary permanent card with mana value less
//! than Sisay's power, put that card onto the battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("ColorsAmongControlledPermanentsCount.OTHER_LEGENDARY", other_legendary),
    Handler::effect("SisayWeatherlightCaptain.SisayWeatherlightCaptainEffect", apply),
];

/// Counts distinct colors among other legendary permanents the controller controls.
fn other_legendary(game: &Game, you: Seat, source: ObjId, _x: i32) -> i32 {
    let mut seen: Vec<Color> = Vec::new();
    for b in game.battlefield.iter().copied() {
        if b == source || game.obj(b).controller != you || !game.has_supertype(b, "LEGENDARY") {
            continue;
        }
        for c in game.colors(b) {
            if !seen.contains(&c) {
                seen.push(c);
            }
        }
    }
    seen.len() as i32
}

/// Searches the controller's library for a legendary permanent card with mana value less than Sisay's power, puts
/// it onto the battlefield, and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let power = game.power_toughness(src).0;
    let filter: crate::card::Filter = serde_json::from_value(serde_json::json!([
        {"p": "supertype", "s": "LEGENDARY"},
        {"p": "mv", "cmp": "FEWER_THAN", "n": power},
        {"p": "or", "xs": [
            {"p": "type", "t": "ARTIFACT"},
            {"p": "type", "t": "BATTLE"},
            {"p": "type", "t": "CREATURE"},
            {"p": "type", "t": "ENCHANTMENT"},
            {"p": "type", "t": "LAND"},
            {"p": "type", "t": "PLANESWALKER"}
        ]}
    ]))
    .ok()?;
    let found = search_library(game, d, you, &filter, 0, 1, src)?;
    if let Some(&card) = found.first() {
        if game.obj(card).zone == Zone::Library {
            put_onto_battlefield(game, d, card, you);
            if d.stopped() {
                return None;
            }
        }
    }
    let mut lib = game.player(you).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}
