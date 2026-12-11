/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Client for the touchHLE_MJ score server (`score-server/score_server.py`).
//!
//! Requests run on threads of their own, so that a slow or missing server
//! never stalls the app. Replies are collected with [Client::poll].
//!
//! The protocol is plain HTTP with JSON bodies and is described in
//! `dev-docs/online.md`. There is no TLS: this is for a server on the local
//! network.

use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_REPLY_BYTES: u64 = 1 << 20;
const IDENTITY_FILE: &str = "touchHLE_scores.json";

/// What the server knows this install as.
#[derive(Clone, Debug, PartialEq)]
pub struct Identity {
    pub player_id: String,
    /// Hexadecimal. Signs score submissions.
    pub key: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub rank: i64,
    pub player_id: String,
    pub name: String,
    pub value: i64,
    pub context: u64,
    /// Seconds since 1970.
    pub time: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scope {
    Today,
    Week,
    All,
}

pub enum Request {
    Register,
    Rename,
    Submit {
        category: String,
        value: i64,
        context: u64,
    },
    /// The categories of this game version that have scores.
    Boards,
    /// Without a category, the server lists the leaderboard of this game
    /// version that was posted to most recently.
    Board {
        category: Option<String>,
        scope: Scope,
        limit: u32,
    },
}

#[derive(Debug, PartialEq)]
pub enum Reply {
    Registered(Identity),
    Renamed,
    Submitted,
    Boards(Vec<String>),
    Board(Vec<Entry>),
    Failed(String),
}

pub type Ticket = u64;

struct Server {
    host: String,
    port: u16,
    path_prefix: String,
}

fn parse_server(url: &str) -> Result<Server, String> {
    let rest = url
        .strip_prefix("http://")
        .ok_or("the score server address must start with http://")?;
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (
            host,
            port.parse()
                .map_err(|_| format!("{port:?} is not a port number"))?,
        ),
        None => (authority, 80),
    };
    if host.is_empty() {
        return Err("the score server address has no host".to_string());
    }
    Ok(Server {
        host: host.to_string(),
        port,
        path_prefix: format!("/{}", path).trim_end_matches('/').to_string(),
    })
}

/// A JSON value. Numbers keep their text, because scores can be larger than
/// a floating-point number holds exactly.
#[derive(Clone, Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    fn parse(text: &str) -> Option<Json> {
        let mut parser = JsonParser {
            bytes: text.as_bytes(),
            position: 0,
        };
        let value = parser.value()?;
        parser.skip_whitespace();
        (parser.position == parser.bytes.len()).then_some(value)
    }

    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    fn string(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Json::String(string) => Some(string),
            _ => None,
        }
    }

    fn number<T: std::str::FromStr>(&self, key: &str) -> Option<T> {
        match self.get(key)? {
            Json::Number(number) => number.parse().ok(),
            _ => None,
        }
    }

    fn encode(&self) -> String {
        match self {
            Json::Null => "null".to_string(),
            Json::Bool(value) => value.to_string(),
            Json::Number(number) => number.clone(),
            Json::String(string) => encode_json_string(string),
            Json::Array(items) => {
                let items: Vec<String> = items.iter().map(Json::encode).collect();
                format!("[{}]", items.join(","))
            }
            Json::Object(members) => {
                let members: Vec<String> = members
                    .iter()
                    .map(|(name, value)| format!("{}:{}", encode_json_string(name), value.encode()))
                    .collect();
                format!("{{{}}}", members.join(","))
            }
        }
    }
}

fn encode_json_string(string: &str) -> String {
    let mut encoded = String::from("\"");
    for character in string.chars() {
        match character {
            '"' => encoded.push_str("\\\""),
            '\\' => encoded.push_str("\\\\"),
            character if (character as u32) < 0x20 => {
                encoded.push_str(&format!("\\u{:04x}", character as u32))
            }
            character => encoded.push(character),
        }
    }
    encoded.push('"');
    encoded
}

fn object(members: &[(&str, Json)]) -> Json {
    Json::Object(
        members
            .iter()
            .map(|(name, value)| (name.to_string(), value.clone()))
            .collect(),
    )
}

fn text(string: &str) -> Json {
    Json::String(string.to_string())
}

fn number(value: impl std::fmt::Display) -> Json {
    Json::Number(value.to_string())
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    position: usize,
}

impl JsonParser<'_> {
    fn skip_whitespace(&mut self) {
        while self
            .bytes
            .get(self.position)
            .is_some_and(|byte| byte.is_ascii_whitespace())
        {
            self.position += 1;
        }
    }

    fn eat(&mut self, expected: &[u8]) -> bool {
        let matches = self.bytes[self.position..].starts_with(expected);
        if matches {
            self.position += expected.len();
        }
        matches
    }

    fn value(&mut self) -> Option<Json> {
        self.skip_whitespace();
        match *self.bytes.get(self.position)? {
            b'n' => self.eat(b"null").then_some(Json::Null),
            b't' => self.eat(b"true").then_some(Json::Bool(true)),
            b'f' => self.eat(b"false").then_some(Json::Bool(false)),
            b'"' => self.string().map(Json::String),
            b'[' => {
                self.position += 1;
                let mut items = Vec::new();
                loop {
                    self.skip_whitespace();
                    if self.eat(b"]") {
                        return Some(Json::Array(items));
                    }
                    if !items.is_empty() && !self.eat(b",") {
                        return None;
                    }
                    items.push(self.value()?);
                }
            }
            b'{' => {
                self.position += 1;
                let mut members = Vec::new();
                loop {
                    self.skip_whitespace();
                    if self.eat(b"}") {
                        return Some(Json::Object(members));
                    }
                    if !members.is_empty() && !self.eat(b",") {
                        return None;
                    }
                    self.skip_whitespace();
                    let name = self.string()?;
                    self.skip_whitespace();
                    if !self.eat(b":") {
                        return None;
                    }
                    members.push((name, self.value()?));
                }
            }
            _ => {
                let start = self.position;
                while self
                    .bytes
                    .get(self.position)
                    .is_some_and(|byte| b"+-.eE0123456789".contains(byte))
                {
                    self.position += 1;
                }
                let number = std::str::from_utf8(&self.bytes[start..self.position]).ok()?;
                number
                    .parse::<f64>()
                    .ok()
                    .map(|_| Json::Number(number.to_string()))
            }
        }
    }

    fn string(&mut self) -> Option<String> {
        if !self.eat(b"\"") {
            return None;
        }
        let mut string = Vec::new();
        loop {
            let byte = *self.bytes.get(self.position)?;
            self.position += 1;
            match byte {
                b'"' => return String::from_utf8(string).ok(),
                b'\\' => {
                    let escape = *self.bytes.get(self.position)?;
                    self.position += 1;
                    let character = match escape {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let digits = self.bytes.get(self.position..self.position + 4)?;
                            self.position += 4;
                            let code =
                                u32::from_str_radix(std::str::from_utf8(digits).ok()?, 16).ok()?;
                            char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER)
                        }
                        other => other as char,
                    };
                    string.extend(character.to_string().bytes());
                }
                byte => string.push(byte),
            }
        }
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok())
        .collect()
}

fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut key_block = [0u8; BLOCK];
    if key.len() > BLOCK {
        key_block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let inner = Sha256::new()
        .chain_update(key_block.map(|byte| byte ^ 0x36))
        .chain_update(message)
        .finalize();
    Sha256::new()
        .chain_update(key_block.map(|byte| byte ^ 0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64())
}

fn percent_encode(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                (byte as char).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// One HTTP exchange. Returns the status and the body.
fn exchange(
    server: &Server,
    method: &str,
    path: &str,
    headers: &[(&str, String)],
    body: &[u8],
) -> Result<(u16, Vec<u8>), String> {
    let address = (server.host.as_str(), server.port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or("the score server's address could not be found")?;
    let mut stream = TcpStream::connect_timeout(&address, TIMEOUT)
        .map_err(|e| format!("the score server could not be reached: {e}"))?;
    stream.set_read_timeout(Some(TIMEOUT)).ok();
    stream.set_write_timeout(Some(TIMEOUT)).ok();

    let mut request = format!(
        "{method} {}{path} HTTP/1.0\r\nHost: {}:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        server.path_prefix,
        server.host,
        server.port,
        body.len()
    );
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    stream
        .write_all(request.as_bytes())
        .and_then(|_| stream.write_all(body))
        .map_err(|e| e.to_string())?;

    let mut reply = Vec::new();
    stream
        .take(MAX_REPLY_BYTES)
        .read_to_end(&mut reply)
        .map_err(|e| e.to_string())?;
    let header_end = reply
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or("the score server's reply is not HTTP")?;
    let status = std::str::from_utf8(&reply[..header_end])
        .ok()
        .and_then(|head| head.split_whitespace().nth(1))
        .and_then(|status| status.parse().ok())
        .ok_or("the score server's reply has no status")?;
    Ok((status, reply.split_off(header_end + 4)))
}

fn json_exchange(
    server: &Server,
    method: &str,
    path: &str,
    headers: &[(&str, String)],
    body: &[u8],
) -> Result<Json, String> {
    let (status, reply) = exchange(server, method, path, headers, body)?;
    let reply = std::str::from_utf8(&reply)
        .ok()
        .and_then(Json::parse)
        .ok_or(format!(
            "the score server's reply (status {status}) is not JSON"
        ))?;
    if status == 200 {
        Ok(reply)
    } else {
        Err(format!(
            "the score server refused the request ({status}): {}",
            reply.string("error").unwrap_or("no reason given")
        ))
    }
}

fn signed_exchange(
    server: &Server,
    identity: &Identity,
    path: &str,
    mut body: Vec<(&str, Json)>,
    nonce: String,
) -> Result<Json, String> {
    body.push(("nonce", text(&nonce)));
    body.push(("sent", number(now())));
    let body = object(&body).encode().into_bytes();
    let key = unhex(&identity.key).ok_or("the stored key for the score server is damaged")?;
    let headers = [
        ("X-Player", identity.player_id.clone()),
        ("X-Signature", hex(&hmac_sha256(&key, &body))),
    ];
    json_exchange(server, "POST", path, &headers, &body)
}

fn parse_board(reply: &Json) -> Option<Vec<Entry>> {
    let Json::Array(scores) = reply.get("scores")? else {
        return None;
    };
    scores
        .iter()
        .map(|entry| {
            Some(Entry {
                rank: entry.number("rank")?,
                player_id: entry.string("player_id")?.to_string(),
                name: entry.string("name")?.to_string(),
                value: entry.number("value")?,
                context: entry.number("context").unwrap_or(0),
                time: entry.number("time").unwrap_or(0.0),
            })
        })
        .collect()
}

fn parse_identity(identity: &Json) -> Option<Identity> {
    Some(Identity {
        player_id: identity.string("player_id")?.to_string(),
        key: identity.string("key")?.to_string(),
        name: identity.string("name")?.to_string(),
    })
}

pub struct Client {
    server_url: String,
    game: String,
    version: String,
    player_name: String,
    identity_path: PathBuf,
    identity: Option<Identity>,
    next_ticket: Ticket,
    sender: Sender<(Ticket, Reply)>,
    receiver: Receiver<(Ticket, Reply)>,
}

impl Client {
    /// `data_directory` is where the identity given by each server is kept.
    pub fn new(
        server_url: &str,
        player_name: &str,
        game: &str,
        version: &str,
        data_directory: PathBuf,
    ) -> Result<Client, String> {
        parse_server(server_url)?;
        let (sender, receiver) = channel();
        let mut client = Client {
            server_url: server_url.trim_end_matches('/').to_string(),
            game: game.to_string(),
            version: version.to_string(),
            player_name: player_name.to_string(),
            identity_path: data_directory.join(IDENTITY_FILE),
            identity: None,
            next_ticket: 1,
            sender,
            receiver,
        };
        client.identity = client.stored_identities().remove(&client.server_url);
        Ok(client)
    }

    pub fn identity(&self) -> Option<&Identity> {
        self.identity.as_ref()
    }

    pub fn player_name(&self) -> &str {
        &self.player_name
    }

    fn stored_identities(&self) -> HashMap<String, Identity> {
        let Some(Json::Object(servers)) = std::fs::read_to_string(&self.identity_path)
            .ok()
            .and_then(|stored| Json::parse(&stored))
        else {
            return HashMap::new();
        };
        servers
            .iter()
            .filter_map(|(server, identity)| Some((server.clone(), parse_identity(identity)?)))
            .collect()
    }

    /// Remember the identity a [Reply::Registered] carried, or a new name.
    pub fn set_identity(&mut self, identity: Identity) {
        let mut identities = self.stored_identities();
        identities.insert(self.server_url.clone(), identity.clone());
        let stored = Json::Object(
            identities
                .into_iter()
                .map(|(server, identity)| {
                    let identity = object(&[
                        ("player_id", text(&identity.player_id)),
                        ("key", text(&identity.key)),
                        ("name", text(&identity.name)),
                    ]);
                    (server, identity)
                })
                .collect(),
        );
        if let Err(e) = std::fs::write(&self.identity_path, stored.encode()) {
            log!(
                "Warning: could not save {}: {}",
                self.identity_path.display(),
                e
            );
        }
        self.identity = Some(identity);
    }

    /// Start a request. Its reply comes from [Client::poll] with the ticket
    /// returned here.
    pub fn start(&mut self, request: Request) -> Ticket {
        let ticket = self.next_ticket;
        self.next_ticket += 1;

        let server_url = self.server_url.clone();
        let identity = self.identity.clone();
        let game = self.game.clone();
        let version = self.version.clone();
        let player_name = self.player_name.clone();
        let nonce = hex(&Sha256::digest(format!("{ticket} {} {server_url}", now()))[..12]);
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let reply = perform(
                &server_url,
                identity,
                &game,
                &version,
                &player_name,
                nonce,
                request,
            )
            .unwrap_or_else(Reply::Failed);
            let _ = sender.send((ticket, reply));
        });
        ticket
    }

    /// The replies that have arrived since the last call.
    pub fn poll(&mut self) -> Vec<(Ticket, Reply)> {
        self.receiver.try_iter().collect()
    }
}

fn perform(
    server_url: &str,
    identity: Option<Identity>,
    game: &str,
    version: &str,
    player_name: &str,
    nonce: String,
    request: Request,
) -> Result<Reply, String> {
    let server = parse_server(server_url)?;
    let identity = || identity.ok_or("this install is not registered with the score server");
    match request {
        Request::Register => {
            let body = object(&[("name", text(player_name)), ("game", text(game))]).encode();
            let reply = json_exchange(&server, "POST", "/v1/players", &[], body.as_bytes())?;
            parse_identity(&reply)
                .map(Reply::Registered)
                .ok_or("the score server's reply to registering could not be read".to_string())
        }
        Request::Rename => {
            let body = vec![("name", text(player_name))];
            signed_exchange(&server, &identity()?, "/v1/players/name", body, nonce)?;
            Ok(Reply::Renamed)
        }
        Request::Submit {
            category,
            value,
            context,
        } => {
            let body = vec![
                ("game", text(game)),
                ("version", text(version)),
                ("category", text(&category)),
                ("value", number(value)),
                ("context", number(context)),
            ];
            signed_exchange(&server, &identity()?, "/v1/scores", body, nonce)?;
            Ok(Reply::Submitted)
        }
        Request::Boards => {
            let path = format!(
                "/v1/boards?game={}&version={}",
                percent_encode(game),
                percent_encode(version),
            );
            let reply = json_exchange(&server, "GET", &path, &[], &[])?;
            let Some(Json::Array(boards)) = reply.get("boards") else {
                return Err("the score server's list of leaderboards could not be read".to_string());
            };
            Ok(Reply::Boards(
                boards
                    .iter()
                    .filter_map(|board| board.string("category").map(str::to_string))
                    .collect(),
            ))
        }
        Request::Board {
            category,
            scope,
            limit,
        } => {
            let scope = match scope {
                Scope::Today => "today",
                Scope::Week => "week",
                Scope::All => "all",
            };
            let mut path = format!(
                "/v1/scores?game={}&version={}&scope={scope}&limit={limit}",
                percent_encode(game),
                percent_encode(version),
            );
            if let Some(category) = category {
                path.push_str(&format!("&category={}", percent_encode(&category)));
            }
            let reply = json_exchange(&server, "GET", &path, &[], &[])?;
            parse_board(&reply)
                .map(Reply::Board)
                .ok_or("the score server's list of scores could not be read".to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hmac_sha256() {
        // Test case 2 of RFC 4231.
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn test_parse_server() {
        let server = parse_server("http://192.168.1.5:8787").unwrap();
        assert_eq!(
            (
                server.host.as_str(),
                server.port,
                server.path_prefix.as_str()
            ),
            ("192.168.1.5", 8787, "")
        );
        let server = parse_server("http://scores.example/mj/").unwrap();
        assert_eq!(
            (
                server.host.as_str(),
                server.port,
                server.path_prefix.as_str()
            ),
            ("scores.example", 80, "/mj")
        );
        assert!(parse_server("https://scores.example").is_err());
        assert!(parse_server("http://host:port").is_err());
    }

    #[test]
    fn test_hex() {
        assert_eq!(unhex("00ff10"), Some(vec![0, 255, 16]));
        assert_eq!(unhex("0g"), None);
        assert_eq!(hex(&[0, 255, 16]), "00ff10");
    }

    #[test]
    fn test_parse_board() {
        let reply = Json::parse(
            r#"{"scores": [{"rank": 1, "player_id": "a", "name": "Ann \"A\"",
                "value": 2026500000000012345, "context": 3, "time": 1.5}]}"#,
        )
        .unwrap();
        assert_eq!(
            parse_board(&reply),
            Some(vec![Entry {
                rank: 1,
                player_id: "a".to_string(),
                name: "Ann \"A\"".to_string(),
                value: 2026500000000012345,
                context: 3,
                time: 1.5,
            }])
        );
        let incomplete = Json::parse(r#"{"scores": [{"rank": 1}]}"#).unwrap();
        assert_eq!(parse_board(&incomplete), None);
    }

    #[test]
    fn test_json() {
        let value = object(&[
            ("name", text("a \"b\"\n\\")),
            ("value", number(-5)),
            ("list", Json::Array(vec![Json::Null, Json::Bool(true)])),
        ]);
        let encoded = value.encode();
        assert_eq!(
            encoded,
            r#"{"name":"a \"b\"\u000a\\","value":-5,"list":[null,true]}"#
        );
        assert_eq!(Json::parse(&encoded), Some(value));
        assert_eq!(
            Json::parse(" [1, 2 ] "),
            Some(Json::Array(vec![number(1), number(2)]))
        );
        assert_eq!(Json::parse(r#""\u00e9""#), Some(text("é")));
        assert_eq!(Json::parse("{\"a\": 1,}"), None);
        assert_eq!(Json::parse("[1 2]"), None);
        assert_eq!(Json::parse("nul"), None);
    }
}
