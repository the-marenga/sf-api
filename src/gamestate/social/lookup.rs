#[cfg(feature = "serde")]
extern crate serde;
use log::warn;

use super::*;
use crate::{PlayerId, response::Vals};

impl HallOfFames {
    pub(crate) fn update_players(&mut self, data: &Vals<'_>) {
        self.players.clear();
        for record in data.iter() {
            if record.is_empty() {
                continue;
            }
            if record.ends_with(",,,0,0,0,") {
                data.ignore_all("unused hall of fame player records");
                break;
            }
            let values = Vals::by(record, ',');
            match HallOfFamePlayer::parse(&values) {
                Ok(entry) => self.players.push(entry),
                Err(err) => warn!("{err}"),
            }
        }
    }

    pub(crate) fn update_guilds(&mut self, data: &Vals<'_>) {
        update_hall_of_fame_list(
            data,
            &mut self.guilds,
            HallOfFameGuild::parse,
        );
    }

    pub(crate) fn update_pets(&mut self, data: &Vals<'_>) {
        update_hall_of_fame_list(data, &mut self.pets, HallOfFamePets::parse);
    }

    pub(crate) fn update_fortresses(&mut self, data: &Vals<'_>) {
        update_hall_of_fame_list(
            data,
            &mut self.fortresses,
            HallOfFameFortress::parse,
        );
    }

    pub(crate) fn update_underworlds(&mut self, data: &Vals<'_>) {
        update_hall_of_fame_list(
            data,
            &mut self.underworlds,
            HallOfFameUnderworld::parse,
        );
    }

    pub(crate) fn update_hellevator(&mut self, data: &Vals<'_>) {
        self.hellevator.clear();
        for record in data.iter() {
            if record.is_empty() {
                continue;
            }
            if record.starts_with(',') {
                warn!(
                    "Dropping malformed hellevator hall of fame record: \
                     {record}"
                );
                continue;
            }
            let values = Vals::by(record, ',');
            if let Some(entry) = HallOfFameHellevator::parse(&values) {
                self.hellevator.push(entry);
            } else {
                warn!(
                    "Dropping malformed hellevator hall of fame record: \
                     {record}"
                );
            }
        }
    }
}

/// Contains the results of `ViewGuild` & `ViewPlayer` commands. You can access
/// the player info via functions and the guild data directly
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Lookup {
    /// This can be accessed by using the `lookup_pid()`/`lookup_name()`
    /// methods on `Lookup`
    pub(crate) players: HashMap<PlayerId, OtherPlayer>,
    pub(crate) name_to_id: HashMap<String, PlayerId>,

    /// Guild that the character has looked at
    pub guilds: HashMap<String, OtherGuild>,
}
