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
//! The protocol is HTTP with JSON bodies and is described in
//! `dev-docs/online.md`. A server on the local network is spoken to in the
//! clear (`http://`); a public one over TLS (`https://`), checked against
//! the certificate authorities that Mozilla trusts.

use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_REPLY_BYTES: usize = 1 << 20;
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

#[derive(Clone, Debug, PartialEq)]
pub struct Achievement {
    pub identifier: String,
    /// From 0 to 100.
    pub percent: u32,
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
    /// The top of a leaderboard, and this player's own score if it is not
    /// among them.
    Board {
        category: String,
        scope: Scope,
        limit: u32,
    },
    /// Report how far the player has got with an achievement.
    ReportAchievement {
        identifier: String,
        percent: u32,
    },
    /// This player's achievements in this game version.
    Achievements,
}

#[derive(Debug, PartialEq)]
pub enum Reply {
    Registered(Identity),
    Renamed,
    Submitted,
    Boards(Vec<String>),
    /// The listed scores, and the player's own if it is not one of them.
    /// That one has no rank.
    Board(Vec<Entry>, Option<Entry>),
    Achievements(Vec<Achievement>),
    Failed(String),
}

pub type Ticket = u64;

struct Server {
    secure: bool,
    host: String,
    port: u16,
    path_prefix: String,
}

fn parse_server(url: &str) -> Result<Server, String> {
    let (secure, rest) = if let Some(rest) = url.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = url.strip_prefix("http://") {
        (false, rest)
    } else {
        return Err("the score server address must start with http:// or https://".to_string());
    };
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (
            host,
            port.parse()
                .map_err(|_| format!("{port:?} is not a port number"))?,
        ),
        None => (authority, if secure { 443 } else { 80 }),
    };
    if host.is_empty() {
        return Err("the score server address has no host".to_string());
    }
    Ok(Server {
        secure,
        host: host.to_string(),
        port,
        path_prefix: format!("/{}", path).trim_end_matches('/').to_string(),
    })
}

/// A JSON value. Numbers keep their text, because scores can be larger than
/// a floating-point number holds exactly.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub(crate) fn parse(text: &str) -> Option<Json> {
        let mut parser = JsonParser {
            bytes: text.as_bytes(),
            position: 0,
        };
        let value = parser.value()?;
        parser.skip_whitespace();
        (parser.position == parser.bytes.len()).then_some(value)
    }

    pub(crate) fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    pub(crate) fn string(&self, key: &str) -> Option<&str> {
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

fn tls_configuration() -> Arc<rustls::ClientConfig> {
    static CONFIGURATION: OnceLock<Arc<rustls::ClientConfig>> = OnceLock::new();
    CONFIGURATION
        .get_or_init(|| {
            let roots = rustls::RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            };
            // Deprecated in favour of a provider with post-quantum key
            // exchange, which is much heavier to build for every platform.
            #[allow(deprecated)]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let configuration = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_root_certificates(roots)
                .with_no_client_auth();
            Arc::new(configuration)
        })
        .clone()
}

/// Undo the chunked transfer encoding of a reply's body.
fn decode_chunked(mut body: &[u8]) -> Option<Vec<u8>> {
    let mut decoded = Vec::new();
    loop {
        let line_end = body.windows(2).position(|window| window == b"\r\n")?;
        let size = std::str::from_utf8(&body[..line_end]).ok()?;
        let size = usize::from_str_radix(size.split(';').next()?.trim(), 16).ok()?;
        body = &body[line_end + 2..];
        if size == 0 {
            return Some(decoded);
        }
        decoded.extend_from_slice(body.get(..size)?);
        body = body.get(size + 2..)?;
    }
}

/// Split a whole HTTP reply into its status and its body.
fn parse_reply(reply: &[u8]) -> Result<(u16, Vec<u8>), String> {
    let header_end = reply
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or("the score server's reply is not HTTP")?;
    let head = std::str::from_utf8(&reply[..header_end])
        .map_err(|_| "the score server's reply is not HTTP")?;
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .ok_or("the score server's reply has no status")?;
    let body = &reply[header_end + 4..];
    let chunked = head.lines().any(|line| {
        let line = line.to_ascii_lowercase();
        line.starts_with("transfer-encoding:") && line.contains("chunked")
    });
    let body = if chunked {
        decode_chunked(body).ok_or("the score server's reply is cut short")?
    } else {
        body.to_vec()
    };
    Ok((status, body))
}

/// Send a request and read the reply until the server closes the connection.
fn exchange_over(mut stream: impl Read + Write, request: &[u8]) -> Result<Vec<u8>, String> {
    stream.write_all(request).map_err(|e| e.to_string())?;
    let mut reply = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => reply.extend_from_slice(&buffer[..count]),
            // Servers often close a TLS connection without saying goodbye.
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof && !reply.is_empty() => break,
            Err(e) => return Err(e.to_string()),
        }
        if reply.len() > MAX_REPLY_BYTES {
            return Err("the score server's reply is too large".to_string());
        }
    }
    Ok(reply)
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
        .map_err(|e| format!("the score server's address could not be found: {e}"))?
        .next()
        .ok_or("the score server's address could not be found")?;
    let stream = TcpStream::connect_timeout(&address, TIMEOUT)
        .map_err(|e| format!("the score server could not be reached: {e}"))?;
    stream.set_read_timeout(Some(TIMEOUT)).ok();
    stream.set_write_timeout(Some(TIMEOUT)).ok();

    let mut request = format!(
        "{method} {}{path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\nUser-Agent: touchHLE_MJ\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        server.path_prefix,
        server.host,
        body.len()
    );
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    let mut request = request.into_bytes();
    request.extend_from_slice(body);

    let reply = if server.secure {
        let name = rustls::pki_types::ServerName::try_from(server.host.clone())
            .map_err(|_| "the score server's name is not valid for https")?;
        let connection =
            rustls::ClientConnection::new(tls_configuration(), name).map_err(|e| e.to_string())?;
        exchange_over(rustls::StreamOwned::new(connection, stream), &request)
            .map_err(|e| format!("the secure connection to the score server failed: {e}"))?
    } else {
        exchange_over(stream, &request)?
    };
    parse_reply(&reply)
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

type SignatureHeaders = [(&'static str, String); 2];

/// The body and headers of a request signed by `identity`.
fn signed_request(
    identity: &Identity,
    mut body: Vec<(&str, Json)>,
) -> Result<(Vec<u8>, SignatureHeaders), String> {
    body.push(("sent", number(now())));
    let body = object(&body).encode().into_bytes();
    let key = unhex(&identity.key).ok_or("the stored key for the score server is damaged")?;
    let headers = [
        ("X-Player", identity.player_id.clone()),
        ("X-Signature", hex(&hmac_sha256(&key, &body))),
    ];
    Ok((body, headers))
}

fn signed_exchange(
    server: &Server,
    identity: &Identity,
    path: &str,
    body: Vec<(&str, Json)>,
) -> Result<Json, String> {
    let (body, headers) = signed_request(identity, body)?;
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

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
#[derive(Debug, PartialEq)]
pub enum Forgotten {
    /// This install had no identity on the server, so there was nothing to
    /// delete.
    NotRegistered,
    Deleted,
    /// The server no longer knew the identity, for example because its
    /// operator had already deleted it.
    AlreadyUnknown,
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

    fn store_identities(&self, identities: HashMap<String, Identity>) -> std::io::Result<()> {
        if identities.is_empty() {
            return match std::fs::remove_file(&self.identity_path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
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
        std::fs::write(&self.identity_path, stored.encode())
    }

    /// Remember the identity a [Reply::Registered] carried, or a new name.
    pub fn set_identity(&mut self, identity: Identity) {
        let mut identities = self.stored_identities();
        identities.insert(self.server_url.clone(), identity.clone());
        if let Err(e) = self.store_identities(identities) {
            log!(
                "Warning: could not save {}: {}",
                self.identity_path.display(),
                e
            );
        }
        self.identity = Some(identity);
    }

    /// Ask the server to delete this install's player and scores, and then
    /// drop the identity it gave. The identity is also dropped when the server
    /// no longer knows it. This blocks until the server replies.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub fn forget(&mut self) -> Result<Forgotten, String> {
        let Some(identity) = self.identity.clone() else {
            return Ok(Forgotten::NotRegistered);
        };
        let server = parse_server(&self.server_url)?;
        let (body, headers) = signed_request(&identity, Vec::new())?;
        let (status, reply) = exchange(&server, "POST", "/v1/players/forget", &headers, &body)?;
        let reply = std::str::from_utf8(&reply).ok().and_then(Json::parse);
        let error = reply.as_ref().and_then(|reply| reply.string("error"));
        let outcome = match (status, error) {
            (200, _) => Forgotten::Deleted,
            (401, Some("unknown player")) => Forgotten::AlreadyUnknown,
            (_, error) => {
                return Err(format!(
                    "the score server refused the request ({status}): {}",
                    error.unwrap_or("no reason given")
                ))
            }
        };
        let mut identities = self.stored_identities();
        identities.remove(&self.server_url);
        self.store_identities(identities).map_err(|e| {
            format!(
                "the server forgot this install, but {} could not be updated: {e}",
                IDENTITY_FILE
            )
        })?;
        self.identity = None;
        Ok(outcome)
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
        let sender = self.sender.clone();
        std::thread::spawn(move || {
            let reply = perform(
                &server_url,
                identity,
                &game,
                &version,
                &player_name,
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
    request: Request,
) -> Result<Reply, String> {
    let server = parse_server(server_url)?;
    let registered = || {
        identity
            .clone()
            .ok_or("this install is not registered with the score server")
    };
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
            signed_exchange(&server, &registered()?, "/v1/players/name", body)?;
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
            signed_exchange(&server, &registered()?, "/v1/scores", body)?;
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
                "/v1/scores?game={}&version={}&category={}&scope={scope}&limit={limit}",
                percent_encode(game),
                percent_encode(version),
                percent_encode(&category),
            );
            if let Some(identity) = &identity {
                path.push_str(&format!("&player={}", percent_encode(&identity.player_id)));
            }
            let reply = json_exchange(&server, "GET", &path, &[], &[])?;
            let own = reply.get("own").and_then(|own| {
                Some(Entry {
                    rank: 0,
                    player_id: own.string("player_id")?.to_string(),
                    name: identity.as_ref()?.name.clone(),
                    value: own.number("value")?,
                    context: own.number("context").unwrap_or(0),
                    time: own.number("time").unwrap_or(0.0),
                })
            });
            parse_board(&reply)
                .map(|entries| Reply::Board(entries, own))
                .ok_or("the score server's list of scores could not be read".to_string())
        }
        Request::ReportAchievement {
            identifier,
            percent,
        } => {
            let body = vec![
                ("game", text(game)),
                ("version", text(version)),
                ("achievement", text(&identifier)),
                ("percent", number(percent)),
            ];
            signed_exchange(&server, &registered()?, "/v1/achievements", body)?;
            Ok(Reply::Submitted)
        }
        Request::Achievements => {
            let path = format!(
                "/v1/achievements?game={}&version={}&player={}",
                percent_encode(game),
                percent_encode(version),
                percent_encode(&registered()?.player_id),
            );
            let reply = json_exchange(&server, "GET", &path, &[], &[])?;
            parse_achievements(&reply)
                .map(Reply::Achievements)
                .ok_or("the score server's list of achievements could not be read".to_string())
        }
    }
}

fn parse_achievements(reply: &Json) -> Option<Vec<Achievement>> {
    let Some(Json::Array(achievements)) = reply.get("achievements") else {
        return None;
    };
    achievements
        .iter()
        .map(|achievement| {
            Some(Achievement {
                identifier: achievement.string("achievement")?.to_string(),
                percent: achievement.number("percent")?,
                time: achievement.number("time").unwrap_or(0.0),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Answer one HTTP request with `status` and `body`, and return the
    /// request.
    fn serve_once(status: &str, body: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let status = status.to_string();
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buffer = [0u8; 4096];
            loop {
                let read = stream.read(&mut buffer).unwrap();
                request.extend_from_slice(&buffer[..read]);
                let text = String::from_utf8_lossy(&request);
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let length: usize = head
                        .lines()
                        .find_map(|line| line.strip_prefix("Content-Length: "))
                        .map_or(0, |length| length.parse().unwrap());
                    if body.len() >= length {
                        break;
                    }
                }
            }
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            String::from_utf8(request).unwrap()
        });
        (address, handle)
    }

    fn client_with_identities(directory: &std::path::Path, servers: &[&str]) -> Vec<Client> {
        std::fs::create_dir_all(directory).unwrap();
        let clients: Vec<Client> = servers
            .iter()
            .map(|server| Client::new(server, "Ann", "g", "1", directory.to_path_buf()).unwrap())
            .collect();
        for (index, mut client) in clients.into_iter().enumerate() {
            client.set_identity(Identity {
                player_id: format!("p{index}"),
                key: "00".repeat(32),
                name: "Ann".to_string(),
            });
        }
        servers
            .iter()
            .map(|server| Client::new(server, "Ann", "g", "1", directory.to_path_buf()).unwrap())
            .collect()
    }

    #[test]
    fn test_forget() {
        let directory =
            std::env::temp_dir().join(format!("touchHLE-test-forget-{}", std::process::id()));
        let identity_file = directory.join(IDENTITY_FILE);

        let (deleting, request) = serve_once("200 OK", r#"{"forgotten": true}"#);
        let (refusing, refused) = serve_once(
            "409 Conflict",
            r#"{"error": "this request was already received"}"#,
        );
        let mut clients = client_with_identities(&directory, &[&deleting, &refusing]);

        assert_eq!(clients[0].forget(), Ok(Forgotten::Deleted));
        let request = request.join().unwrap();
        assert!(request.starts_with("POST /v1/players/forget HTTP/1.1\r\n"));
        assert!(request.contains("\r\nX-Player: p0\r\n"));
        assert!(clients[0].identity().is_none());
        assert_eq!(clients[0].forget(), Ok(Forgotten::NotRegistered));

        assert!(clients[1].forget().unwrap_err().contains("409"));
        refused.join().unwrap();
        assert!(clients[1].identity().is_some());
        let stored = std::fs::read_to_string(&identity_file).unwrap();
        assert!(stored.contains(&refusing) && !stored.contains(&deleting));

        let (unknown, request) = serve_once("401 Unauthorized", r#"{"error": "unknown player"}"#);
        let mut client = client_with_identities(&directory, &[&unknown]).remove(0);
        let mut identities = client.stored_identities();
        identities.retain(|server, _| server == &unknown);
        client.store_identities(identities).unwrap();
        assert_eq!(client.forget(), Ok(Forgotten::AlreadyUnknown));
        request.join().unwrap();
        assert!(
            !identity_file.exists(),
            "the file goes with its last identity"
        );

        std::fs::remove_dir_all(&directory).unwrap();
    }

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
        let server = parse_server("https://scores.example").unwrap();
        assert_eq!((server.secure, server.port), (true, 443));
        assert!(parse_server("ftp://scores.example").is_err());
        assert!(parse_server("http://host:port").is_err());
    }

    #[test]
    fn test_parse_reply() {
        let plain = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}";
        assert_eq!(parse_reply(plain), Ok((200, b"{}".to_vec())));
        let chunked =
            b"HTTP/1.1 429 Too Many\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n{\"a\r\n4;x=y\r\n\":1}\r\n0\r\n\r\n";
        assert_eq!(parse_reply(chunked), Ok((429, b"{\"a\":1}".to_vec())));
        let cut_short = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n9\r\n{}";
        assert!(parse_reply(cut_short).is_err());
        assert!(parse_reply(b"not http").is_err());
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
    fn test_parse_achievements() {
        let reply = Json::parse(
            r#"{"achievements": [{"achievement": "ach.kissthesky", "percent": 100, "time": 2.5}]}"#,
        )
        .unwrap();
        assert_eq!(
            parse_achievements(&reply),
            Some(vec![Achievement {
                identifier: "ach.kissthesky".to_string(),
                percent: 100,
                time: 2.5,
            }])
        );
        let incomplete = Json::parse(r#"{"achievements": [{"percent": 1}]}"#).unwrap();
        assert_eq!(parse_achievements(&incomplete), None);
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
