//! Junk Jet: "When Junk Jet enters, create a Junk token. {3}, Sacrifice another artifact: Double equipped
//! creature's power until end of turn. Equip {1}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JunkJet.JunkJetAbility", apply)];

/// Doubles the equipped creature's power until end of turn using the equipment or its LKI attachment.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let attached = if cx.source_on_battlefield(game) { src.attached_to } else { src.lki_attached_to };
    let Some((equipped, eq_zcc)) = attached else { return Some(()) };
    if game.obj(equipped).zone != Zone::Battlefield || game.obj(equipped).zcc != eq_zcc {
        return Some(());
    }
    let (power, _) = game.power_toughness(equipped);
    boost(game, equipped, power, 0, Duration::EndOfTurn);
    Some(())
}
