#[cfg(feature = "serde")]
extern crate serde;

use super::*;
use crate::{error::SFError, gamestate::ServerTime, response::Vals};

impl NewsEntry {
    pub(crate) fn parse(
        data: &Vals<'_>,
        server_time: ServerTime,
    ) -> Result<NewsEntry, SFError> {
        let read = data.str(0)? == "1";
        let title = from_sf_string(data.str(1)?);
        let raw_timestamp = data.get(2)?;
        let Ok(timestamp) = raw_timestamp.parse::<i64>() else {
            return Err(SFError::ParsingError(format!(
                "{}: {}",
                "invalid news ts",
                raw_timestamp.to_owned()
            )));
        };
        let published_at = server_time
            .convert_to_local(timestamp, "msg_date")
            .ok_or_else(|| {
                SFError::ParsingError(format!("{}: {}", "msg date", timestamp))
            })?;
        data.ignore(3..data.len(), "extra news values");
        Ok(Self {
            news_id: timestamp,
            date: published_at,
            title,
            read,
        })
    }
}

#[derive(Debug, Clone, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
/// Information about another guild
pub struct OtherGuild {
    /// The name of the guild
    pub name: String,

    /// The guild this guild is currently attacking, if any
    pub attacks: Option<String>,
    /// The guild defending against, if any
    pub defends_against: Option<String>,

    /// The rank of the guild in the Hall of Fame
    pub rank: u16,
    /// The cost to attack this guild
    pub attack_cost: u32,
    /// The guild's public description
    pub description: String,
    /// The guild's emblem
    pub emblem: Emblem,
    /// The guild's honor
    pub honor: u32,
    /// The number of finished guild raids
    pub finished_raids: u16,
    // should just be members.len(), right?
    pub(crate) member_count: u8,
    /// The members belonging to the guild
    pub members: Vec<OtherGuildMember>,
}

pub(crate) fn required_guild_i64(
    data: &Vals<'_>,
    pos: usize,
) -> Result<i64, SFError> {
    Ok(data.str(pos)?.parse().unwrap_or_default())
}
