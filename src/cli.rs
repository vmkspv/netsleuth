// cli.rs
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

use std::io::{self, Write};
use std::net::Ipv4Addr;
use std::process::ExitCode;

use gettextrs::gettext;
use lexopt::{Arg, Parser};

use crate::subnet::{self, Field, Row, Value};

struct Options {
    ip: Option<Ipv4Addr>,
    mask: u8,
    subnets: Vec<(String, u64)>,
    binary: bool,
    hex: bool,
    version: bool,
}

enum Command {
    Help,
    Run(Options),
}

pub fn run() -> ExitCode {
    let output = match parse() {
        Some(Command::Help) => Ok(help()),
        Some(Command::Run(options)) => execute(&options),
        None => Err(invalid_input()),
    };
    match output {
        Ok(text) if io::stdout().write_all(text.as_bytes()).is_ok() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("{}: {message}", gettext("Error"));
            ExitCode::FAILURE
        }
    }
}

fn invalid_input() -> String {
    gettext("Invalid IP address or mask")
}

fn parse() -> Option<Command> {
    let mut options = Options {
        ip: None,
        mask: 24,
        subnets: Vec::new(),
        binary: false,
        hex: false,
        version: false,
    };
    let mut parser = Parser::from_env();
    while let Some(arg) = parser.next().ok()? {
        let name = match arg {
            Arg::Short('m') => "mask",
            Arg::Short('s') => "subnet",
            Arg::Short('h') => "help",
            Arg::Short('v') => "version",
            Arg::Short(_) => return None,
            Arg::Long(prefix) => long_option(prefix)?,
            Arg::Value(value) if options.ip.is_none() => {
                options.ip = Some(value.to_str()?.parse().ok()?);
                continue;
            }
            Arg::Value(_) => return None,
        };
        match name {
            "mask" => options.mask = parse_mask(parser.value().ok()?.to_str()?)?,
            "subnet" => options
                .subnets
                .push(parse_subnet(parser.value().ok()?.to_str()?)),
            "binary" => options.binary = true,
            "hex" => options.hex = true,
            "help" => return Some(Command::Help),
            _ => options.version = true,
        }
    }
    Some(Command::Run(options))
}

fn long_option(prefix: &str) -> Option<&'static str> {
    let mut matches = ["mask", "subnet", "binary", "hex", "help", "version"]
        .into_iter()
        .filter(|name| name.starts_with(prefix));
    matches.next().filter(|_| matches.next().is_none())
}

fn parse_mask(value: &str) -> Option<u8> {
    if let Ok(prefix) = value.trim().parse::<u8>() {
        return (prefix <= 32).then_some(prefix);
    }
    let bits = value.parse::<Ipv4Addr>().ok()?.to_bits();
    (bits.leading_ones() + bits.trailing_zeros() >= 32).then_some(bits.leading_ones() as u8)
}

fn parse_subnet(value: &str) -> (String, u64) {
    let (name, hosts) = value.rsplit_once(':').unwrap_or(("", value));
    let decimal = !hosts.is_empty() && hosts.bytes().all(|b| b.is_ascii_digit());
    let hosts = if decimal {
        hosts.parse().unwrap_or(u64::MAX)
    } else {
        0
    };
    (name.to_owned(), hosts)
}

fn execute(options: &Options) -> Result<String, String> {
    if options.version {
        let version = gettext(
            "netsleuth {version}
Copyright (C) 2024-2026 Vladimir Kosolapov
License GPLv3+: GNU GPL version 3 or later <https://gnu.org/licenses/gpl.html>.
This is free software: you are free to change and redistribute it.
There is NO WARRANTY, to the extent permitted by law.

Please report bugs to: <https://github.com/vmkspv/netsleuth/issues>.",
        );
        return Ok(version.replace("{version}", env!("VERSION")) + "\n");
    }

    let ip = options.ip.ok_or_else(invalid_input)?;
    if options.subnets.is_empty() {
        let rows = subnet::calculate(ip, options.mask);
        return Ok(format_rows(&rows, options.binary, options.hex));
    }

    let subnets: Vec<_> = (1..)
        .zip(&options.subnets)
        .map(|(number, (name, hosts))| (subnet::subnet_name(name, number), *hosts))
        .collect();
    let planned = subnet::plan(ip, options.mask, &subnets).map_err(|error| error.message())?;
    let blocks: Vec<_> = planned
        .iter()
        .map(|subnet| {
            let rows = format_rows(&subnet.rows, false, false);
            format!("{}\n{rows}", subnet.name)
        })
        .collect();
    Ok(blocks.join("\n"))
}

fn format_rows(rows: &[Row], binary: bool, hex: bool) -> String {
    let labels: Vec<_> = rows.iter().map(|(field, _)| field.label()).collect();
    // Broadcast is absent for /31 and /32, but the column keeps its width.
    let width = labels
        .iter()
        .chain([&Field::Broadcast.label()])
        .map(|label| label.chars().count())
        .max()
        .unwrap_or(0)
        + 1;

    let mut output = String::new();
    for (label, (_, value)) in labels.iter().zip(rows) {
        let text = match value {
            Value::Address(address) => address.to_string(),
            Value::Hosts { count, .. } => count.to_string(),
            Value::Category(category) => category.label(),
            Value::Text(text) => text.clone(),
        };
        output += &format!("{label:width$}: {text}\n");
        if let Value::Address(address) = value {
            let [a, b, c, d] = address.octets();
            if binary {
                let line = format!("{a:08b}.{b:08b}.{c:08b}.{d:08b}");
                output += &format!("{:width$}  {line}\n", "");
            }
            if hex {
                let line = format!("{a:02X}.{b:02X}.{c:02X}.{d:02X}");
                output += &format!("{:width$}  {line}\n", "");
            }
        }
    }
    output
}

fn help() -> String {
    const WIDTH: usize = 78;
    const HELP_COLUMN: usize = 29;

    let mut output = format!(
        "{} netsleuth [-m MASK] [-s [NAME:]HOSTS] [--binary] [--hex] [-h] [-v]
                 [ip_address]\n\n",
        gettext("usage:")
    );
    let description = gettext(
        "A simple utility for the calculation and analysis of IP subnet values, designed to simplify network configuration tasks.",
    );
    for line in wrap(&description, WIDTH) {
        output += &format!("{line}\n");
    }

    let sections = [
        (
            gettext("positional arguments"),
            vec![("ip_address", gettext("ip for calculation"))],
        ),
        (
            gettext("options"),
            vec![
                ("-m, --mask MASK", gettext("subnet mask (default: 24)")),
                (
                    "-s, --subnet [NAME:]HOSTS",
                    gettext("subnet to plan, can be repeated"),
                ),
                ("--binary", gettext("show binary values")),
                ("--hex", gettext("show hexadecimal values")),
            ],
        ),
        (
            gettext("general"),
            vec![
                ("-h, --help", gettext("show this help message and exit")),
                (
                    "-v, --version",
                    gettext("show version information and exit"),
                ),
            ],
        ),
    ];
    for (heading, entries) in sections {
        output += &format!("\n{heading}:\n");
        for (invocation, text) in entries {
            let mut left = format!("  {invocation}");
            for line in wrap(&text, WIDTH - HELP_COLUMN) {
                output += &format!("{left:HELP_COLUMN$}{line}\n");
                left.clear();
            }
        }
    }
    output
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("starts with one line");
        if line.is_empty() {
            line.push_str(word);
        } else if line.chars().count() + 1 + word.chars().count() <= width {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(word.to_owned());
        }
    }
    lines
}
