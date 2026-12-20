//! Avacyn's Collar: "Equipped creature gets +1/+0 and has vigilance. Whenever equipped creature dies, if it was a
//! Human, create a 1/1 white Spirit creature token with flying. Equip {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "AvacynsCollar.AvacynsCollarTriggeredAbility",
    "new DiesAttachedTriggeredAbility(new CreateTokenEffect(new SpiritWhiteToken()), \"equipped creature\")",
    human,
)];

/// `checkTrigger`: the creature that died with Avacyn's Collar attached (using last known attachments) was a Human.
/// Returns true on resolution because the subtype check looks back to when it died.
fn human(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let (collar, zcc) = (item.card, item.ability.map_or(game.obj(item.card).zcc, |(_, z)| z));
    (0..game.objs.len() as u32)
        .map(ObjId)
        .filter(|o| {
            let c = game.obj(*o);
            c.zone != Zone::Battlefield && c.lki_attachments.contains(&(collar, zcc))
        })
        .min_by_key(|o| {
            let c = game.obj(*o);
            let yard = &game.player(c.owner).graveyard;
            let from_top = yard.iter().rev().position(|g| g == o).unwrap_or(if c.token { 0 } else { usize::MAX });
            (from_top, std::cmp::Reverse(o.0))
        })
        .is_some_and(|o| game.has_subtype(o, "Human"))
}
