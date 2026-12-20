//! Psychomancer: "Flying. Harbinger of Despair: Whenever Psychomancer or another nontoken artifact you control is
//! put into a graveyard from the battlefield or is put into exile from the battlefield, target opponent loses 1 life
//! and you gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Psychomancer.PsychomancerTriggeredAbility",
    "new LeavesBattlefieldAllTriggeredAbility(new LoseLifeTargetEffect(1), StaticFilters.FILTER_PERMANENT)",
    left_to_grave_or_exile,
)];

/// Matches `PsychomancerTriggeredAbility.checkTrigger`: this permanent or another nontoken artifact you controlled
/// left the battlefield to a graveyard or exile. Checked as it triggers only, since it is not an intervening "if".
fn left_to_grave_or_exile(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(left) = item.left else { return false };
    let o = game.obj(left);
    let Some(seen) = game.watch.left_battlefield.iter().rev().find(|l| l.id == left && l.zcc + 1 == o.zcc) else {
        return matches!(o.zone, Zone::Graveyard | Zone::Exile)
            && (left == item.card
                || (!o.token && o.controller == item.controller && game.has_type(left, CardType::Artifact)));
    };
    if !matches!(seen.to, Zone::Graveyard | Zone::Exile) {
        return false;
    }
    left == item.card || (!seen.token && seen.controller == item.controller && game.has_type(left, CardType::Artifact))
}
