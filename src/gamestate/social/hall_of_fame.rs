#[cfg(feature = "serde")]
extern crate serde;
use log::warn;
use num_traits::FromPrimitive;

use super::*;
use crate::{
    PlayerId,
    error::SFError,
    gamestate::{
        ServerTime,
        items::{ITEM_PARSE_LEN, Item},
        rewards::RewardType,
    },
    response::Vals,
};

impl Mail {
    pub(crate) fn update_news_inbox(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        self.news_inbox.clear();
        for record in data.iter() {
            if record.is_empty() {
                continue;
            }
            let values = Vals::by(record, ',');
            match NewsEntry::parse(&values, server_time) {
                Ok(entry) => self.news_inbox.push(entry),
                Err(err) => warn!("Invalid msg: {record} {err}"),
            }
        }
    }

    pub(crate) fn update_inbox(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        self.inbox.clear();
        for record in data.iter() {
            if record.is_empty() {
                continue;
            }
            match InboxEntry::parse(record, server_time) {
                Ok(entry) => self.inbox.push(entry),
                Err(err) => warn!("Invalid msg: {record} {err}"),
            }
        }
    }

    pub(crate) fn update_combat_log(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        self.combat_log.clear();
        for record in data.iter() {
            let values = Vals::by(record, ',');
            if values.values().iter().all(|value| value.is_empty()) {
                values.ignore_all("empty combat log record");
                continue;
            }
            match CombatLogEntry::parse(&values, server_time) {
                Ok(entry) => self.combat_log.push(entry),
                Err(err) => {
                    warn!(
                        "Unable to parse combat log entry: {values:?} - {err}"
                    );
                }
            }
        }
    }

    pub(crate) fn update_claimables(
        &mut self,
        data: &Vals<'_>,
        server_time: ServerTime,
    ) {
        self.claimables.clear();
        let complete_len = data.len() / 6 * 6;
        for record in data.window(0..complete_len).chunks(6) {
            if let Some(claimable) = ClaimableMail::parse(&record, server_time)
            {
                self.claimables.push(claimable);
            } else {
                warn!("Dropping malformed claimable mail record: {record}");
            }
        }
        data.ignore(complete_len..data.len(), "partial claimable mail record");
    }
}

/// Contains information about everything involving other players on the server.
/// This mainly revolves around the Hall of Fame
#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HallOfFames {
    /// The amount of accounts on the server
    pub players_total: u32,
    /// A list of hall of fame players fetched during the last command
    pub players: Vec<HallOfFamePlayer>,

    /// The amount of guilds on this server. Will only be set after querying
    /// the guild Hall of Fame, or looking at your own guild
    pub guilds_total: Option<u32>,
    /// A list of hall of fame guilds fetched during the last command
    pub guilds: Vec<HallOfFameGuild>,

    /// The amount of fortresses on this server. Will only be set after
    /// querying the fortress HOF
    pub fortresses_total: Option<u32>,
    /// A list of hall of fame fortresses fetched during the last command
    pub fortresses: Vec<HallOfFameFortress>,

    /// The amount of players with pets on this server. Will only be set after
    /// querying the pet HOF
    pub pets_total: Option<u32>,
    /// A list of hall of fame pet players fetched during the last command
    pub pets: Vec<HallOfFamePets>,

    /// The amount of players in the Hellevator ranking on this server, if
    /// queried
    pub hellevator_total: Option<u32>,
    /// The amount of players in the solo Hellevator ranking on this server, if
    /// queried.
    pub hellevator_player_total: Option<u32>,
    /// A list of Hellevator rankings fetched during the last command
    pub hellevator: Vec<HallOfFameHellevator>,

    /// The amount of players with underworlds on this server. Will only be set
    /// after querying the pet HOF
    pub underworlds_total: Option<u32>,
    /// A list of hall of fame pet players fetched during the last command
    pub underworlds: Vec<HallOfFameUnderworld>,
}

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// A Hellevator Hall of Fame ranking entry
pub struct HallOfFameHellevator {
    /// The rank in the Hellevator Hall of Fame
    pub rank: usize,
    /// The player's name
    pub name: String,
    /// The amount of tokens collected
    pub tokens: u64,
}

pub(crate) fn update_hall_of_fame_list<T>(
    data: &Vals<'_>,
    entries: &mut Vec<T>,
    parse: impl Fn(&Vals<'_>) -> Result<T, SFError>,
) {
    entries.clear();
    for record in data.iter() {
        if record.is_empty() {
            continue;
        }
        let values = Vals::by(record, ',');
        match parse(&values) {
            Ok(entry) => entries.push(entry),
            Err(err) => warn!("{err}"),
        }
    }
}

impl Lookup {
    pub(crate) fn insert_lookup(&mut self, other: OtherPlayer) {
        if other.name.is_empty() || other.player_id == 0 {
            warn!("Skipping invalid player insert");
            return;
        }
        self.name_to_id.insert(other.name.clone(), other.player_id);
        self.players.insert(other.player_id, other);
    }

    /// Checks to see if we have queried a player with that player id
    #[must_use]
    pub fn lookup_pid(&self, pid: PlayerId) -> Option<&OtherPlayer> {
        self.players.get(&pid)
    }

    /// Checks to see if we have queried a player with the given name
    #[must_use]
    pub fn lookup_name(&self, name: &str) -> Option<&OtherPlayer> {
        let other_pos = self.name_to_id.get(name)?;
        self.players.get(other_pos)
    }

    /// Removes the information about another player based on their id
    #[allow(clippy::must_use_unit)]
    pub fn remove_pid(&mut self, pid: PlayerId) -> Option<OtherPlayer> {
        self.players.remove(&pid)
    }

    /// Removes the information about another player based on their name
    #[allow(clippy::must_use_unit)]
    pub fn remove_name(&mut self, name: &str) -> Option<OtherPlayer> {
        let other_pos = self.name_to_id.remove(name)?;
        self.players.remove(&other_pos)
    }

    /// Clears out all players, that have previously been queried
    pub fn reset_lookups(&mut self) {
        self.players = HashMap::default();
        self.name_to_id = HashMap::default();
    }
}

/// Basic information about one character on the server. To get more
/// information, you need to query this player via the `ViewPlayer` command
#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HallOfFamePlayer {
    /// The rank of this player
    pub rank: u32,
    /// The name of this player. Used to query more information
    pub name: String,
    /// The guild this player is currently in. If this is None, the player is
    /// not in a guild
    pub guild: Option<String>,
    /// The level of this player
    pub level: u32,
    /// The amount of fame this player has
    pub honor: u32,
    /// The class of this player
    pub class: Class,
    /// The Flag of this player, if they have set any
    pub flag: Option<Flag>,
}

impl HallOfFamePlayer {
    pub(crate) fn parse(data: &Vals<'_>) -> Result<Self, SFError> {
        let rank = data.u32(0)?;
        let name = data.str(1)?.to_owned();
        let guild = Some(data.str(2)?.to_owned()).filter(|g| !g.is_empty());
        let level = data.u32(3)?;
        let honor = data.u32(4)?;
        let raw_class = data.i64(5)?;
        let mapped_class = raw_class.wrapping_sub(1);
        let Some(class) = FromPrimitive::from_i64(mapped_class) else {
            warn!("Invalid hof class: {raw_class} - {data:?}");
            return Err(SFError::ParsingError(format!(
                "{}: {}",
                "hof player class", mapped_class
            )));
        };

        let raw_flag = data.get_str(6).unwrap_or_default();
        let flag = Flag::parse(raw_flag);
        data.ignore(7..data.len(), "extra hall of fame player values");

        Ok(Self {
            rank,
            name,
            guild,
            level,
            honor,
            class,
            flag,
        })
    }
}

/// Basic information about one guild on the server. To get more information,
/// you need to query this player via the `ViewGuild` command
#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HallOfFameGuild {
    /// The name of the guild
    pub name: String,
    /// The rank of the guild
    pub rank: u32,
    /// The leader of the guild
    pub leader: String,
    /// The amount of members this guild has
    pub member_count: u32,
    /// The amount of honor this guild has
    pub honor: u32,
    /// Whether or not this guild is already being attacked
    pub is_attacked: bool,
}

impl HallOfFameGuild {
    pub(crate) fn parse(data: &Vals<'_>) -> Result<Self, SFError> {
        let rank = data.u32(0)?;
        let name = data.str(1)?.to_owned();
        let leader = data.str(2)?.to_owned();
        let member_count = data.u32(3)?;
        let honor = data.u32(4)?;
        let attack_status = data.u8(5)?;
        data.ignore(6..data.len(), "extra hall of fame guild values");

        Ok(Self {
            rank,
            name,
            leader,
            member_count,
            honor,
            is_attacked: attack_status == 1,
        })
    }
}

impl HallOfFamePets {
    pub(crate) fn parse(data: &Vals<'_>) -> Result<Self, SFError> {
        let rank = data.u32(0)?;
        let name = data.str(1)?.to_owned();
        let guild = Some(data.str(2)?.to_owned()).filter(|g| !g.is_empty());
        let collected = data.u32(3)?;
        let honor = data.u32(4)?;
        let unknown = data.i64(5)?;
        data.ignore(6..data.len(), "extra hall of fame pet values");

        Ok(Self {
            name,
            rank,
            guild,
            collected,
            honor,
            unknown,
        })
    }
}

impl HallOfFameFortress {
    pub(crate) fn parse(data: &Vals<'_>) -> Result<Self, SFError> {
        let rank = data.u32(0)?;
        let name = data.str(1)?.to_owned();
        let guild = Some(data.str(2)?.to_owned()).filter(|g| !g.is_empty());
        let upgrade = data.u32(3)?;
        let honor = data.u32(4)?;
        data.ignore(5..data.len(), "extra hall of fame fortress values");

        Ok(Self {
            name,
            rank,
            guild,
            upgrade,
            honor,
        })
    }
}

impl HallOfFameUnderworld {
    pub(crate) fn parse(data: &Vals<'_>) -> Result<Self, SFError> {
        let rank = data.u32(0)?;
        let name = data.str(1)?.to_owned();
        let guild = Some(data.str(2)?.to_owned()).filter(|g| !g.is_empty());
        let upgrade = data.u32(3)?;
        let honor = data.u32(4)?;
        let unknown = data.i64(5)?;
        data.ignore(6..data.len(), "extra hall of fame underworld values");

        Ok(Self {
            rank,
            name,
            guild,
            upgrade,
            honor,
            unknown,
        })
    }
}

/// Basic information about one guild on the server
#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HallOfFameFortress {
    /// The name of the person, that owns this fort
    pub name: String,
    /// The rank of this fortress in the fortress Hall of Fame
    pub rank: u32,
    /// If the player, that owns this fort is in a guild, this will contain the
    /// guild name
    pub guild: Option<String>,
    /// The amount of upgrades, that have been built in this fortress
    pub upgrade: u32,
    /// The amount of honor this fortress has gained
    pub honor: u32,
}

/// Basic information about one players pet collection on the server
#[derive(Debug, Default, Clone)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HallOfFamePets {
    /// The name of the player, that has these pets
    pub name: String,
    /// The rank of this players pet collection
    pub rank: u32,
    /// If the player, that owns these pets is in a guild, this will contain
    /// the guild name
    pub guild: Option<String>,
    /// The amount of pets collected
    pub collected: u32,
    /// The amount of honro this pet collection has gained
    pub honor: u32,
    /// For guilds the value at this position is the attacked status, but no
    /// idea, what it means here
    pub unknown: i64,
}

impl ClaimablePreview {
    pub(crate) fn update_resources(&mut self, data: &Vals<'_>) {
        self.resources.clear();
        let complete_len = data.len() / 2 * 2;
        self.resources = data
            .window(0..complete_len)
            .chunks(2)
            .map(|chunk| Reward {
                typ: RewardType::parse(chunk.i64_or(0, 0)),
                amount: u64::try_from(chunk.i64_or(1, 1)).unwrap_or(1),
            })
            .collect();
        data.ignore(complete_len..data.len(), "partial claimable resource");
    }

    pub(crate) fn update_items(&mut self, data: &Vals<'_>) {
        self.items.clear();
        let complete_len = data.len() / ITEM_PARSE_LEN * ITEM_PARSE_LEN;
        self.items = data
            .window(0..complete_len)
            .chunks(ITEM_PARSE_LEN)
            .filter_map(|chunk| Item::parse(&chunk).ok().flatten())
            .collect();
        data.ignore(complete_len..data.len(), "partial claimable item");
    }
}
