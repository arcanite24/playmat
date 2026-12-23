//! Hargilde, Kindly Runechanter: "{T}: Add {C}{C}. Spend this mana only to cast artifact spells or activate
//! abilities of artifacts." (`HargildeKindlyRunechanterManaBuilder`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::spend(
    "HargildeKindlyRunechanter.HargildeKindlyRunechanterManaBuilder",
    spend,
)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    game.has_type(cx.on, CardType::Artifact)
}
