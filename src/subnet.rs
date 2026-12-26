// subnet.rs
//
// Copyright 2026 Vladimir Kosolapov
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.
//
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cmp::Reverse;
use std::net::{Ipv4Addr, Ipv6Addr};

use gettextrs::gettext;

#[derive(Clone, Copy, PartialEq)]
pub enum Field {
    Address,
    Netmask,
    Wildcard,
    Network,
    Broadcast,
    FirstHost,
    LastHost,
    RequiredHosts,
    TotalHosts,
    Category,
    PtrRecord,
    MappedAddress,
    SixToFour,
}

impl Field {
    pub fn label(self) -> String {
        match self {
            Self::Address => gettext("Address"),
            Self::Netmask => gettext("Netmask"),
            Self::Wildcard => gettext("Wildcard"),
            Self::Network => gettext("Network"),
            Self::Broadcast => gettext("Broadcast"),
            Self::FirstHost => gettext("First Host"),
            Self::LastHost => gettext("Last Host"),
            Self::RequiredHosts => gettext("Required Hosts"),
            Self::TotalHosts => gettext("Total Hosts"),
            Self::Category => gettext("Category"),
            Self::PtrRecord => gettext("PTR Record"),
            Self::MappedAddress => gettext("IPv4 Mapped Address"),
            Self::SixToFour => gettext("6to4 Prefix"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Address => "Address",
            Self::Netmask => "Netmask",
            Self::Wildcard => "Wildcard",
            Self::Network => "Network",
            Self::Broadcast => "Broadcast",
            Self::FirstHost => "First Host",
            Self::LastHost => "Last Host",
            Self::RequiredHosts => "Required Hosts",
            Self::TotalHosts => "Total Hosts",
            Self::Category => "Category",
            Self::PtrRecord => "PTR Record",
            Self::MappedAddress => "IPv4 Mapped Address",
            Self::SixToFour => "6to4 Prefix",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Category {
    PrivateA,
    PrivateB,
    PrivateC,
    Loopback,
    LinkLocal,
    Multicast,
    Reserved,
    Public,
}

impl Category {
    pub fn label(self) -> String {
        match self {
            Self::PrivateA => gettext("Private (Class A)"),
            Self::PrivateB => gettext("Private (Class B)"),
            Self::PrivateC => gettext("Private (Class C)"),
            Self::Loopback => gettext("Loopback"),
            Self::LinkLocal => gettext("Link-Local (APIPA)"),
            Self::Multicast => gettext("Multicast"),
            Self::Reserved => gettext("Reserved"),
            Self::Public => gettext("Public"),
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::PrivateA => "Private (Class A)",
            Self::PrivateB => "Private (Class B)",
            Self::PrivateC => "Private (Class C)",
            Self::Loopback => "Loopback",
            Self::LinkLocal => "Link-Local (APIPA)",
            Self::Multicast => "Multicast",
            Self::Reserved => "Reserved",
            Self::Public => "Public",
        }
    }

    fn of(ip: Ipv4Addr) -> Self {
        match ip.octets() {
            [10, ..] => Self::PrivateA,
            [172, 16..=31, ..] => Self::PrivateB,
            [192, 168, ..] => Self::PrivateC,
            [127, ..] => Self::Loopback,
            [169, 254, ..] => Self::LinkLocal,
            [224..=239, ..] => Self::Multicast,
            [240..=255, ..] => Self::Reserved,
            _ => Self::Public,
        }
    }
}

pub enum Value {
    Address(Ipv4Addr),
    Hosts { count: u64, prefix: u8 },
    Category(Category),
    Text(String),
}

pub type Row = (Field, Value);

pub struct PlannedSubnet {
    pub name: String,
    pub rows: Vec<Row>,
}

#[derive(Debug, PartialEq)]
pub enum PlanError {
    InvalidHosts,
    DoesNotFit,
}

impl PlanError {
    pub fn message(&self) -> String {
        match self {
            Self::InvalidHosts => gettext("Invalid number of hosts"),
            Self::DoesNotFit => gettext("Subnets do not fit in the network"),
        }
    }
}

pub fn netmask(prefix: u8) -> Ipv4Addr {
    let host_bits = 32 - u32::from(prefix);
    Ipv4Addr::from_bits(u32::MAX.checked_shl(host_bits).unwrap_or(0))
}

pub fn subnet_name(name: &str, number: usize) -> String {
    if name.is_empty() {
        gettext("Subnet {number}").replace("{number}", &number.to_string())
    } else {
        name.to_owned()
    }
}

fn digits(text: &str, count: usize) -> String {
    text.chars()
        .filter(char::is_ascii_digit)
        .take(count)
        .collect()
}

pub fn validate_ip_input(text: &str) -> String {
    let (address, prefix) = match text.split_once('/') {
        Some((address, prefix)) => (address, Some(prefix)),
        None => (text, None),
    };
    let octets: Vec<_> = address
        .split('.')
        .take(4)
        .filter_map(|part| digits(part, 3).parse::<u16>().ok())
        .map(|octet| octet.min(255).to_string())
        .collect();
    let mut result = octets.join(".");
    if octets.len() < 4 {
        if address.ends_with('.') {
            result.push('.');
        }
    } else if let Some(prefix) = prefix {
        result.push('/');
        if let Ok(prefix) = digits(prefix, 2).parse::<u8>() {
            result += &prefix.min(32).to_string();
        }
    }
    result
}

pub fn parse_cidr(text: &str) -> Option<(Ipv4Addr, u8)> {
    let (address, prefix) = text.split_once('/')?;
    if prefix.len() > 2 || !prefix.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let prefix = prefix.parse().ok().filter(|&prefix| prefix <= 32)?;
    Some((address.parse().ok()?, prefix))
}

pub fn calculate(ip: Ipv4Addr, prefix: u8) -> Vec<Row> {
    let mask = netmask(prefix);
    let network = ip.to_bits() & mask.to_bits();
    let broadcast = network | !mask.to_bits();
    let reserved = u32::from(prefix < 31);
    let size = 1u64 << (32 - prefix);
    let [a, b, c, d] = ip.octets();
    let (high, low) = (u16::from_be_bytes([a, b]), u16::from_be_bytes([c, d]));
    let six_to_four = Ipv6Addr::new(0x2002, high, low, 0, 0, 0, 0, 0);
    let address = |bits| Value::Address(Ipv4Addr::from_bits(bits));

    let mut rows = vec![
        (Field::Address, Value::Address(ip)),
        (Field::Netmask, Value::Address(mask)),
        (Field::Wildcard, address(!mask.to_bits())),
        (Field::Network, address(network)),
    ];
    if prefix < 31 {
        rows.push((Field::Broadcast, address(broadcast)));
    }
    rows.extend([
        (Field::FirstHost, address(network + reserved)),
        (Field::LastHost, address(broadcast - reserved)),
        (
            Field::TotalHosts,
            Value::Hosts {
                count: size - 2 * u64::from(reserved),
                prefix,
            },
        ),
        (Field::Category, Value::Category(Category::of(ip))),
        (
            Field::PtrRecord,
            Value::Text(format!("{d}.{c}.{b}.{a}.in-addr.arpa")),
        ),
        (
            Field::MappedAddress,
            Value::Text(format!("::ffff:{high:x}:{low:x}")),
        ),
        (Field::SixToFour, Value::Text(format!("{six_to_four}/48"))),
    ]);
    rows
}

pub fn plan(
    ip: Ipv4Addr,
    prefix: u8,
    subnets: &[(String, u64)],
) -> Result<Vec<PlannedSubnet>, PlanError> {
    if subnets.iter().any(|&(_, hosts)| hosts == 0) {
        return Err(PlanError::InvalidHosts);
    }
    let mut address = u64::from(ip.to_bits() & netmask(prefix).to_bits());
    let end = address + (1u64 << (32 - prefix));

    let mut largest_first: Vec<_> = subnets.iter().collect();
    largest_first.sort_by_key(|&&(_, hosts)| Reverse(hosts));

    largest_first
        .into_iter()
        .map(|(name, hosts)| {
            let host_bits = (u64::BITS - hosts.saturating_add(1).leading_zeros()).max(2);
            if host_bits > 32 || address + (1u64 << host_bits) > end {
                return Err(PlanError::DoesNotFit);
            }
            let size = 1u64 << host_bits;
            let subnet_prefix = (32 - host_bits) as u8;
            let at = |offset: u64| {
                let bits = u32::try_from(address + offset).expect("subnet lies inside IPv4");
                Ipv4Addr::from_bits(bits)
            };
            let text = |offset| Value::Text(at(offset).to_string());
            let rows = vec![
                (
                    Field::Network,
                    Value::Text(format!("{}/{subnet_prefix}", at(0))),
                ),
                (
                    Field::Netmask,
                    Value::Text(netmask(subnet_prefix).to_string()),
                ),
                (Field::FirstHost, text(1)),
                (Field::LastHost, text(size - 2)),
                (Field::Broadcast, text(size - 1)),
                (Field::RequiredHosts, Value::Text(hosts.to_string())),
                (
                    Field::TotalHosts,
                    Value::Hosts {
                        count: size - 2,
                        prefix: subnet_prefix,
                    },
                ),
            ];
            address += size;
            Ok(PlannedSubnet {
                name: name.clone(),
                rows,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn networks(prefix: u8, hosts: &[u64]) -> Result<Vec<String>, PlanError> {
        let subnets: Vec<_> = hosts.iter().map(|&hosts| (String::new(), hosts)).collect();
        let plan = plan(Ipv4Addr::new(10, 0, 0, 0), prefix, &subnets)?;
        Ok(plan
            .into_iter()
            .map(|subnet| match subnet.rows.into_iter().next() {
                Some((Field::Network, Value::Text(network))) => network,
                _ => panic!("the first row is the network"),
            })
            .collect())
    }

    #[test]
    fn ip_input() {
        for (typed, expected) in [
            ("192.", "192."),
            ("192..1", "192.1"),
            ("999.1a.07.1234", "255.1.7.123"),
            ("1.2.3.4.5", "1.2.3.4"),
            ("1.2.3/24", "1.2.3"),
            ("1.2.3.4/", "1.2.3.4/"),
            ("1.2.3.4/24", "1.2.3.4/24"),
            ("1.2.3.4/33", "1.2.3.4/32"),
        ] {
            assert_eq!(validate_ip_input(typed), expected);
        }
    }

    #[test]
    fn subnet_planning() {
        assert_eq!(
            networks(24, &[10, 100, 50]).unwrap(),
            ["10.0.0.0/25", "10.0.0.128/26", "10.0.0.192/28"]
        );
        assert!(networks(24, &[254]).is_ok());
        assert_eq!(networks(24, &[255]), Err(PlanError::DoesNotFit));
        assert_eq!(networks(0, &[u64::MAX]), Err(PlanError::DoesNotFit));
        assert_eq!(networks(24, &[0]), Err(PlanError::InvalidHosts));
    }
}
