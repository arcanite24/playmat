//! Pit of Offerings: "Pit of Offerings enters tapped. When Pit of Offerings enters, exile up to three target cards
//! from graveyards. {T}: Add {C}. {T}: Add one mana of any of the exiled cards' colors."

use super::*;
use crate::card::Mana;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("PitOfOfferings.PitOfOfferingsEffect", exile_targets),
    Handler::mana("PitOfOfferings.PitOfOfferingsManaEffect", net_mana, produce_mana),
];

/// Exiles up to three target cards from graveyards into this permanent's linked exile zone.
fn exile_targets(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    for o in cx.objs(0) {
        if game.obj(o).zone == Zone::Graveyard {
            game.move_to(o, Zone::Exile);
            if game.obj(o).zone == Zone::Exile {
                game.exiled_for_source.push((src, zcc, o));
            }
        }
    }
    Some(())
}

/// Colors present among cards currently in exile linked to this instance of Pit of Offerings.
fn exiled_colors(game: &Game, source: ObjId) -> Vec<Color> {
    let zcc = game.obj(source).zcc;
    let mut colors = Vec::new();
    for &(s, z, c) in &game.exiled_for_source {
        if s == source && z == zcc && game.obj(c).zone == Zone::Exile {
            let cs = game.colors(c);
            for color in Color::ALL {
                if cs.contains(&color) && !colors.contains(&color) {
                    colors.push(color);
                }
            }
        }
    }
    colors
}

fn net_mana(game: &Game, cx: &ManaCx) -> Mana {
    let mut m = Mana::default();
    for c in exiled_colors(game, cx.source) {
        m.colored[c.index()] = 1;
    }
    m
}

fn produce_mana(game: &mut Game, d: &mut dyn Decider, cx: &ManaCx) -> Option<Mana> {
    let colors = exiled_colors(game, cx.source);
    if colors.is_empty() {
        return Some(Mana::default());
    }
    let unpaid = cx.unpaid.clone();
    let chosen = mana_type_among(game, d, cx.seat, &unpaid, &colors, false, false)?;
    Some(match chosen {
        Some(c) => Mana::of(c, 1),
        None => Mana::default(),
    })
}
