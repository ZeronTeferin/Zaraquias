//! FTB Ultimine native mod (.smod) for Starling / Sunrise.
mod ultimine;

use mod_api::{self, Hooks, PlayerLoggedInEvent, ServerHost, Text};

#[derive(Default)]
struct Mod;

#[mod_api::sunrise_mod]
impl Hooks for Mod {
    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        if let Some(player) = host.player(event.player) {
            let _ = player.tell(
                host,
                Text::literal(format!(
                    "FTB Ultimine carregado! Modo padrao: {}",
                    ultimine::Mode::Shapeless.label()
                )),
            );
        }
    }
}
