#[cfg(feature = "serde")]
extern crate serde;
use chrono::{DateTime, Local};
use log::{error, warn};

use super::*;

impl CurrentAction {
    pub(crate) fn parse(
        id: i64,
        sec: i64,
        busy_until: Option<DateTime<Local>>,
    ) -> Self {
        // XXX: Sometimes the game "forgets" when an action was supposed to end.
        // This only happens when the action is very old, so falling back to a
        // busy_until that is super old is fine here
        let busy_until = busy_until.unwrap_or_default();
        match id {
            0 => CurrentAction::Idle,
            1 => CurrentAction::CityGuard {
                hours: u8::try_from(sec).unwrap_or_else(|_| {
                    warn!(
                        "Invalid value for city guard time in server \
                         response: {sec}"
                    );
                    10
                }),
                busy_until,
            },
            2 => CurrentAction::Quest {
                quest_idx: u8::try_from(sec).unwrap_or_else(|_| {
                    warn!(
                        "Invalid value for quest index in server response: \
                         {sec}"
                    );
                    0
                }),
                busy_until,
            },
            4 => CurrentAction::Expedition,
            _ => {
                error!("Unknown action id combination: {id}, {busy_until:?}");
                CurrentAction::Unknown(Some(busy_until))
            }
        }
    }
}

/// The unlocked toilet, that you can throw items into
#[derive(Debug, Clone, Default, Copy)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Toilet {
    /// The level the aura is at currently
    pub aura: u32,
    /// The amount of mana currently in the toilet
    pub mana_currently: u32,
    /// The total amount of mana you have to collect to flush the toilet
    pub mana_total: u32,
    // The amount of sacrifices you have left today
    /// The amount of sacrifices you have left today
    pub sacrifices_left: u32,
}
