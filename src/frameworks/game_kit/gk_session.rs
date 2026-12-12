/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `GKSession`, `GKMatchRequest` and `GKMatchmakerViewController`.
//!
//! A `GKSession` finds other copies of touchHLE on the same local network and
//! connects to them, in place of Bluetooth and Bonjour. See
//! `dev-docs/multiplayer.md` for the wire format. Matches over the internet
//! (`GKMatchmakerViewController`) are not available.
//!
//! Sessions that advertise themselves (server and peer mode) broadcast an
//! announcement on [DISCOVERY_PORT] every second and answer probes there.
//! Sessions that look for others (client and peer mode) broadcast a probe
//! every second and listen for announcements and answers. Nothing is sent
//! while no session is available, and nothing leaves the local network
//! except to the hosts given with `--nearby-peer=`.

use crate::frameworks::foundation::{ns_array, ns_data, ns_string, NSInteger, NSUInteger};
use crate::frameworks::uikit::ui_view::ui_alert_view::show_host_alert;
use crate::mem::MutVoidPtr;
use crate::objc::{
    id, msg, msg_class, msg_send, nil, objc_classes, release, retain, ClassExports, HostObject,
    NSZonePtr,
};
use crate::Environment;
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{
    Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, ToSocketAddrs, UdpSocket,
};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const NO_CONNECTIONS: &str =
    "touchHLE cannot connect devices over the internet, so this is not available.";

/// The UDP port on which sessions announce themselves and answer probes.
pub const DISCOVERY_PORT: u16 = 47_621;
const PROTOCOL: &str = "touchHLE-GK 1";
const INTERVAL: Duration = Duration::from_secs(1);
/// A peer that has not been heard from for this long is no longer available.
const UNAVAILABLE_AFTER: Duration = Duration::from_secs(4);
const MAX_FRAME: usize = 1 << 20;

type GKSessionMode = NSInteger;
const GKSessionModeServer: GKSessionMode = 0;
const GKSessionModeClient: GKSessionMode = 1;
const GKSessionModePeer: GKSessionMode = 2;

type GKPeerConnectionState = NSInteger;
const GKPeerStateAvailable: GKPeerConnectionState = 0;
const GKPeerStateUnavailable: GKPeerConnectionState = 1;
const GKPeerStateConnected: GKPeerConnectionState = 2;
const GKPeerStateDisconnected: GKPeerConnectionState = 3;
const GKPeerStateConnecting: GKPeerConnectionState = 4;

/// The sessions alive, not retained.
#[derive(Default)]
pub struct State {
    sessions: Vec<id>,
}

fn state(env: &mut Environment) -> &mut State {
    &mut env.framework_state.game_kit.sessions
}

#[derive(PartialEq, Clone, Copy, Debug)]
enum Phase {
    /// The other side has not said who it is yet.
    AwaitingHello,
    /// Asked to connect; waiting for the other side to accept.
    AwaitingAnswer,
    /// Asked by the other side; waiting for the app to accept.
    AwaitingDecision,
    Open,
}

struct Connection {
    stream: TcpStream,
    input: Vec<u8>,
    output: Vec<u8>,
    phase: Phase,
}

impl Connection {
    fn new(stream: TcpStream, phase: Phase) -> Option<Connection> {
        stream.set_nonblocking(true).ok()?;
        let _ = stream.set_nodelay(true);
        Some(Connection {
            stream,
            input: Vec::new(),
            output: Vec::new(),
            phase,
        })
    }

    fn send_line(&mut self, line: &str) {
        self.output.extend_from_slice(line.as_bytes());
        self.output.push(b'\n');
    }

    fn send_frame(&mut self, data: &[u8]) {
        self.output
            .extend_from_slice(&(data.len() as u32).to_be_bytes());
        self.output.extend_from_slice(data);
    }

    /// Write what can be written and read what has arrived. [false] once the
    /// connection is closed.
    fn pump(&mut self) -> bool {
        while !self.output.is_empty() {
            match self.stream.write(&self.output) {
                Ok(0) => return false,
                Ok(written) => {
                    self.output.drain(..written);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => return false,
            }
        }
        let mut buffer = [0u8; 4096];
        loop {
            match self.stream.read(&mut buffer) {
                Ok(0) => return false,
                Ok(read) => self.input.extend_from_slice(&buffer[..read]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return true,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => return false,
            }
        }
    }

    fn take_line(&mut self) -> Option<String> {
        let end = self.input.iter().position(|&byte| byte == b'\n')?;
        let line = String::from_utf8_lossy(&self.input[..end]).into_owned();
        self.input.drain(..=end);
        Some(line)
    }

    /// The next frame, `Err` if the other side sent something too large.
    fn take_frame(&mut self) -> Result<Option<Vec<u8>>, ()> {
        if self.input.len() < 4 {
            return Ok(None);
        }
        let length = u32::from_be_bytes(self.input[..4].try_into().unwrap()) as usize;
        if length > MAX_FRAME {
            return Err(());
        }
        if self.input.len() < 4 + length {
            return Ok(None);
        }
        let frame = self.input[4..4 + length].to_vec();
        self.input.drain(..4 + length);
        Ok(Some(frame))
    }
}

struct Peer {
    name: String,
    /// Where it accepts connections, if it advertises itself.
    address: Option<SocketAddr>,
    last_seen: Option<Instant>,
    available: bool,
    connection: Option<Connection>,
    /// A connection being made on another thread.
    connecting: Option<Receiver<std::io::Result<TcpStream>>>,
}

struct Network {
    udp: UdpSocket,
    listener: Option<TcpListener>,
    /// Hosts given with `--nearby-peer=`, which are probed directly.
    extra_hosts: Vec<SocketAddr>,
    last_sent: Option<Instant>,
}

enum Event {
    State(String, GKPeerConnectionState),
    ConnectionRequest(String),
    ConnectionFailed(String, &'static str),
    Data(String, Vec<u8>),
}

struct GKSessionHostObject {
    session_id: String,
    display_name: String,
    peer_id: String,
    mode: GKSessionMode,
    /// Weak reference
    delegate: id,
    /// Weak reference
    handler: id,
    context: MutVoidPtr,
    available: bool,
    disconnect_timeout: f64,
    peers: HashMap<String, Peer>,
    network: Option<Network>,
    events: Vec<Event>,
}
impl HostObject for GKSessionHostObject {}

fn host(env: &mut Environment, session: id) -> &mut GKSessionHostObject {
    env.objc.borrow_mut(session)
}

fn advertises(mode: GKSessionMode) -> bool {
    mode == GKSessionModeServer || mode == GKSessionModePeer
}
fn browses(mode: GKSessionMode) -> bool {
    mode == GKSessionModeClient || mode == GKSessionModePeer
}

fn open_network(env: &mut Environment, mode: GKSessionMode) -> Result<Network, String> {
    let udp = if advertises(mode) {
        UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, DISCOVERY_PORT))
    } else {
        UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))
    }
    .map_err(|e| format!("discovery port: {e}"))?;
    udp.set_broadcast(true).map_err(|e| e.to_string())?;
    udp.set_nonblocking(true).map_err(|e| e.to_string())?;
    let listener = if advertises(mode) {
        let listener = TcpListener::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))
            .map_err(|e| format!("listening: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        Some(listener)
    } else {
        None
    };
    let extra_hosts = env
        .options
        .nearby_peers
        .iter()
        .filter_map(|host| (host.as_str(), DISCOVERY_PORT).to_socket_addrs().ok())
        .flatten()
        .filter(SocketAddr::is_ipv4)
        .collect();
    Ok(Network {
        udp,
        listener,
        extra_hosts,
        last_sent: None,
    })
}

fn announcement(session: &GKSessionHostObject) -> String {
    let port = session
        .network
        .as_ref()
        .and_then(|network| network.listener.as_ref())
        .and_then(|listener| listener.local_addr().ok())
        .map_or(0, |address| address.port());
    format!(
        "{PROTOCOL}\tANNOUNCE\t{}\t{}\t{}\t{}\t{}",
        session.session_id, session.peer_id, session.mode, port, session.display_name
    )
}

/// Send, receive and connect as needed. Called by the main run loop.
pub fn poll(env: &mut Environment) {
    if state(env).sessions.is_empty() {
        return;
    }
    for session in state(env).sessions.clone() {
        poll_session(host(env, session));
        deliver_events(env, session);
    }
}

fn poll_session(session: &mut GKSessionHostObject) {
    let Some(network) = session.network.as_ref() else {
        return;
    };
    let now = Instant::now();

    if session.available && network.last_sent.is_none_or(|last| now - last >= INTERVAL) {
        let broadcast = SocketAddr::from((Ipv4Addr::BROADCAST, DISCOVERY_PORT));
        let message = if advertises(session.mode) {
            announcement(session)
        } else {
            format!("{PROTOCOL}\tPROBE\t{}", session.session_id)
        };
        session.network.as_mut().unwrap().last_sent = Some(now);
        let network = session.network.as_ref().unwrap();
        let _ = network.udp.send_to(message.as_bytes(), broadcast);
        for &address in &network.extra_hosts {
            let _ = network.udp.send_to(message.as_bytes(), address);
            if browses(session.mode) {
                let probe = format!("{PROTOCOL}\tPROBE\t{}", session.session_id);
                let _ = network.udp.send_to(probe.as_bytes(), address);
            }
        }
    }

    let mut buffer = [0u8; 2048];
    loop {
        let network = session.network.as_ref().unwrap();
        let (length, from) = match network.udp.recv_from(&mut buffer) {
            Ok(received) => received,
            Err(_) => break,
        };
        let text = String::from_utf8_lossy(&buffer[..length]).into_owned();
        let fields: Vec<&str> = text.splitn(8, '\t').collect();
        if fields.len() < 3 || fields[0] != PROTOCOL || fields[2] != session.session_id {
            continue;
        }
        match fields[1] {
            "PROBE" if session.available && advertises(session.mode) => {
                let reply = announcement(session);
                let _ = network.udp.send_to(reply.as_bytes(), from);
            }
            "ANNOUNCE" if fields.len() == 7 && session.available && browses(session.mode) => {
                let (peer_id, mode, port, name) = (fields[3], fields[4], fields[5], fields[6]);
                let mode: GKSessionMode = mode.parse().unwrap_or(-1);
                let port: u16 = port.parse().unwrap_or(0);
                if peer_id == session.peer_id || !advertises(mode) || port == 0 {
                    continue;
                }
                let address = SocketAddr::new(from.ip(), port);
                let peer = session
                    .peers
                    .entry(peer_id.to_string())
                    .or_insert_with(|| Peer {
                        name: name.to_string(),
                        address: None,
                        last_seen: None,
                        available: false,
                        connection: None,
                        connecting: None,
                    });
                peer.name = name.to_string();
                peer.address = Some(address);
                peer.last_seen = Some(now);
                if !peer.available && peer.connection.is_none() && peer.connecting.is_none() {
                    peer.available = true;
                    session
                        .events
                        .push(Event::State(peer_id.to_string(), GKPeerStateAvailable));
                }
            }
            _ => (),
        }
    }

    for (peer_id, peer) in session.peers.iter_mut() {
        if peer.available
            && peer.connection.is_none()
            && peer
                .last_seen
                .is_some_and(|seen| now - seen > UNAVAILABLE_AFTER)
        {
            peer.available = false;
            session
                .events
                .push(Event::State(peer_id.clone(), GKPeerStateUnavailable));
        }
    }

    if let Some(listener) = &session.network.as_ref().unwrap().listener {
        while let Ok((stream, _)) = listener.accept() {
            if let Some(connection) = Connection::new(stream, Phase::AwaitingHello) {
                let id = format!("incoming-{}", session.peers.len());
                session.peers.insert(
                    id,
                    Peer {
                        name: String::new(),
                        address: None,
                        last_seen: None,
                        available: false,
                        connection: Some(connection),
                        connecting: None,
                    },
                );
            }
        }
    }

    let mut renamed = Vec::new();
    let mut closed = Vec::new();
    for (peer_id, peer) in session.peers.iter_mut() {
        if let Some(receiver) = &peer.connecting {
            match receiver.try_recv() {
                Ok(Ok(stream)) => {
                    peer.connecting = None;
                    if let Some(mut connection) = Connection::new(stream, Phase::AwaitingAnswer) {
                        connection.send_line(&format!(
                            "{PROTOCOL}\tHELLO\t{}\t{}\t{}",
                            session.session_id, session.peer_id, session.display_name
                        ));
                        peer.connection = Some(connection);
                    } else {
                        session.events.push(Event::ConnectionFailed(
                            peer_id.clone(),
                            "The connection could not be set up.",
                        ));
                    }
                }
                Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    peer.connecting = None;
                    session.events.push(Event::ConnectionFailed(
                        peer_id.clone(),
                        "The peer could not be reached.",
                    ));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => (),
            }
        }
        let Some(connection) = &mut peer.connection else {
            continue;
        };
        let open = connection.pump();
        loop {
            match connection.phase {
                Phase::AwaitingHello => {
                    let Some(line) = connection.take_line() else {
                        break;
                    };
                    let fields: Vec<&str> = line.splitn(6, '\t').collect();
                    if fields.len() == 5
                        && fields[0] == PROTOCOL
                        && fields[1] == "HELLO"
                        && fields[2] == session.session_id
                    {
                        connection.phase = Phase::AwaitingDecision;
                        peer.name = fields[4].to_string();
                        renamed.push((peer_id.clone(), fields[3].to_string()));
                    } else {
                        closed.push((peer_id.clone(), false));
                    }
                    break;
                }
                Phase::AwaitingAnswer => {
                    let Some(line) = connection.take_line() else {
                        break;
                    };
                    if line == format!("{PROTOCOL}\tACCEPT") {
                        connection.phase = Phase::Open;
                        peer.available = false;
                        session
                            .events
                            .push(Event::State(peer_id.clone(), GKPeerStateConnected));
                    } else {
                        session.events.push(Event::ConnectionFailed(
                            peer_id.clone(),
                            "The peer declined the connection.",
                        ));
                        closed.push((peer_id.clone(), false));
                        break;
                    }
                }
                Phase::AwaitingDecision => break,
                Phase::Open => match connection.take_frame() {
                    Ok(Some(frame)) => session.events.push(Event::Data(peer_id.clone(), frame)),
                    Ok(None) => break,
                    Err(()) => {
                        closed.push((peer_id.clone(), true));
                        break;
                    }
                },
            }
        }
        if !open {
            closed.push((peer_id.clone(), connection.phase == Phase::Open));
        }
    }
    for (temporary, peer_id) in renamed {
        let mut peer = session.peers.remove(&temporary).unwrap();
        if let Some(known) = session.peers.remove(&peer_id) {
            peer.address = known.address;
        }
        session.peers.insert(peer_id.clone(), peer);
        session.events.push(Event::ConnectionRequest(peer_id));
    }
    closed.dedup();
    for (peer_id, was_open) in closed {
        let Some(peer) = session.peers.get_mut(&peer_id) else {
            continue;
        };
        peer.connection = None;
        if peer_id.starts_with("incoming-") {
            session.peers.remove(&peer_id);
        } else if was_open {
            session
                .events
                .push(Event::State(peer_id, GKPeerStateDisconnected));
        }
    }
}

fn deliver_events(env: &mut Environment, session: id) {
    let events = std::mem::take(&mut host(env, session).events);
    if events.is_empty() {
        return;
    }
    retain(env, session);
    for event in events {
        let &mut GKSessionHostObject {
            delegate,
            handler,
            context,
            ..
        } = host(env, session);
        match event {
            Event::State(peer_id, peer_state) => {
                log!(
                    "GKSession {:?}: peer {} is now in state {}",
                    session,
                    peer_id,
                    peer_state
                );
                if delegate == nil {
                    continue;
                }
                let peer = ns_string::from_rust_string(env, peer_id);
                () = msg![env; delegate session:session peer:peer didChangeState:peer_state];
                release(env, peer);
            }
            Event::ConnectionRequest(peer_id) => {
                log!("GKSession {:?}: peer {} asks to connect", session, peer_id);
                let peer = ns_string::from_rust_string(env, peer_id);
                let selector = env
                    .objc
                    .lookup_selector("session:didReceiveConnectionRequestFromPeer:");
                let responds = delegate != nil
                    && selector
                        .is_some_and(|selector| msg![env; delegate respondsToSelector:selector]);
                if responds {
                    () = msg![env; delegate session:session didReceiveConnectionRequestFromPeer:peer];
                } else {
                    () = msg![env; session denyConnectionFromPeer:peer];
                }
                release(env, peer);
            }
            Event::ConnectionFailed(peer_id, reason) => {
                log!(
                    "GKSession {:?}: connecting to {} failed: {}",
                    session,
                    peer_id,
                    reason
                );
                let selector = env
                    .objc
                    .lookup_selector("session:connectionWithPeerFailed:withError:");
                let responds = delegate != nil
                    && selector
                        .is_some_and(|selector| msg![env; delegate respondsToSelector:selector]);
                if responds {
                    let peer = ns_string::from_rust_string(env, peer_id);
                    let error = session_error(env, reason);
                    () = msg![env; delegate session:session connectionWithPeerFailed:peer withError:error];
                    release(env, error);
                    release(env, peer);
                }
            }
            Event::Data(peer_id, bytes) => {
                if handler == nil {
                    continue;
                }
                let data = data_from_bytes(env, &bytes);
                let peer = ns_string::from_rust_string(env, peer_id);
                let selector = env.objc.register_host_selector(
                    "receiveData:fromPeer:inSession:context:".to_string(),
                    &mut env.mem,
                );
                () = msg_send(env, (handler, selector, data, peer, session, context));
                release(env, peer);
                release(env, data);
            }
        }
    }
    release(env, session);
}

fn data_from_bytes(env: &mut Environment, bytes: &[u8]) -> id {
    let length = bytes.len() as NSUInteger;
    let buffer = env.mem.alloc(length.max(1));
    env.mem
        .bytes_at_mut(buffer.cast(), length)
        .copy_from_slice(bytes);
    let data: id = msg_class![env; NSData alloc];
    msg![env; data initWithBytesNoCopy:buffer length:length]
}

fn session_error(env: &mut Environment, description: &'static str) -> id {
    let description = ns_string::get_static_str(env, description);
    let key = ns_string::get_static_str(env, "NSLocalizedDescription");
    let user_info: id = msg_class![env; NSMutableDictionary dictionary];
    () = msg![env; user_info setObject:description forKey:key];
    let domain = ns_string::get_static_str(env, "GKErrorDomain");
    let error: id = msg_class![env; NSError alloc];
    let code: NSInteger = 30500;
    msg![env; error initWithDomain:domain code:code userInfo:user_info]
}

fn peer_ids(env: &mut Environment, session: id, wanted: GKPeerConnectionState) -> id {
    let ids: Vec<String> = host(env, session)
        .peers
        .iter()
        .filter(|(peer_id, peer)| {
            !peer_id.starts_with("incoming-")
                && match wanted {
                    GKPeerStateAvailable => peer.available,
                    GKPeerStateConnected => peer
                        .connection
                        .as_ref()
                        .is_some_and(|connection| connection.phase == Phase::Open),
                    _ => false,
                }
        })
        .map(|(peer_id, _)| peer_id.clone())
        .collect();
    let ids: Vec<id> = ids
        .into_iter()
        .map(|peer_id| ns_string::from_rust_string(env, peer_id))
        .collect();
    let array = ns_array::from_vec(env, ids);
    crate::objc::autorelease(env, array)
}

fn send(env: &mut Environment, session: id, data: id, peers: Option<Vec<String>>) -> bool {
    let length: NSUInteger = msg![env; data length];
    let bytes = if length == 0 {
        Vec::new()
    } else {
        ns_data::to_rust_slice(env, data).to_vec()
    };
    let session = host(env, session);
    let mut sent = false;
    for (peer_id, peer) in session.peers.iter_mut() {
        if peers.as_ref().is_some_and(|peers| !peers.contains(peer_id)) {
            continue;
        }
        if let Some(connection) = &mut peer.connection {
            if connection.phase == Phase::Open {
                connection.send_frame(&bytes);
                sent = true;
            }
        }
    }
    poll_session(session);
    sent
}

fn disconnect(env: &mut Environment, session: id, only: Option<String>) {
    let session = host(env, session);
    for (peer_id, peer) in session.peers.iter_mut() {
        if only.as_ref().is_some_and(|only| only != peer_id) {
            continue;
        }
        if let Some(connection) = peer.connection.take() {
            let _ = connection.stream.shutdown(std::net::Shutdown::Both);
            if connection.phase == Phase::Open {
                session
                    .events
                    .push(Event::State(peer_id.clone(), GKPeerStateDisconnected));
            }
        }
        peer.connecting = None;
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation GKSession: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let peer_id = format!("{}", 1_000_000_000 + rand_u32() % 1_000_000_000);
    let host_object = Box::new(GKSessionHostObject {
        session_id: String::new(),
        display_name: String::new(),
        peer_id,
        mode: GKSessionModePeer,
        delegate: nil,
        handler: nil,
        context: MutVoidPtr::null(),
        available: false,
        disconnect_timeout: 20.0,
        peers: HashMap::new(),
        network: None,
        events: Vec::new(),
    });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

- (id)initWithSessionID:(id)session_id // NSString *
            displayName:(id)name // NSString *
            sessionMode:(GKSessionMode)mode {
    let session_id = if session_id == nil {
        let bundle_id = env.bundle.bundle_identifier().to_string();
        bundle_id
    } else {
        ns_string::to_rust_string(env, session_id).into_owned()
    };
    let display_name = if name == nil {
        "touchHLE_MJ".to_string()
    } else {
        ns_string::to_rust_string(env, name).into_owned()
    };
    let network = match open_network(env, mode) {
        Ok(network) => network,
        Err(error) => {
            log!("GKSession: the local network cannot be used: {}", error);
            show_host_alert(env, "Two devices", "touchHLE could not use the local network to find other devices.");
            release(env, this);
            return nil;
        }
    };
    log!(
        "GKSession {:?}: session {:?} as {:?} ({}) in mode {}",
        this,
        session_id,
        display_name,
        host(env, this).peer_id,
        mode
    );
    let host = host(env, this);
    host.session_id = session_id;
    host.display_name = display_name;
    host.mode = mode;
    host.network = Some(network);
    state(env).sessions.push(this);
    crate::window::set_nearby_discovery(env, true);
    this
}

- (())dealloc {
    state(env).sessions.retain(|&session| session != this);
    if state(env).sessions.is_empty() {
        crate::window::set_nearby_discovery(env, false);
    }
    env.objc.dealloc_object(this, &mut env.mem)
}

- (id)delegate {
    host(env, this).delegate
}
- (())setDelegate:(id)delegate {
    host(env, this).delegate = delegate;
}

- (())setDataReceiveHandler:(id)handler withContext:(MutVoidPtr)context {
    let host = host(env, this);
    host.handler = handler;
    host.context = context;
}

- (id)sessionID {
    let session_id = host(env, this).session_id.clone();
    let string = ns_string::from_rust_string(env, session_id);
    crate::objc::autorelease(env, string)
}
- (id)displayName {
    let name = host(env, this).display_name.clone();
    let string = ns_string::from_rust_string(env, name);
    crate::objc::autorelease(env, string)
}
- (id)peerID {
    let peer_id = host(env, this).peer_id.clone();
    let string = ns_string::from_rust_string(env, peer_id);
    crate::objc::autorelease(env, string)
}
- (GKSessionMode)sessionMode {
    host(env, this).mode
}

- (bool)isAvailable {
    host(env, this).available
}
- (())setAvailable:(bool)available {
    log!("GKSession {:?}: available: {}", this, available);
    let host = host(env, this);
    host.available = available;
    if let Some(network) = &mut host.network {
        network.last_sent = None;
    }
}

- (f64)disconnectTimeout {
    host(env, this).disconnect_timeout
}
- (())setDisconnectTimeout:(f64)timeout {
    host(env, this).disconnect_timeout = timeout;
}

- (id)displayNameForPeer:(id)peer_id {
    let peer_id = ns_string::to_rust_string(env, peer_id).into_owned();
    let host = host(env, this);
    let name = if peer_id == host.peer_id {
        Some(host.display_name.clone())
    } else {
        host.peers.get(&peer_id).map(|peer| peer.name.clone())
    };
    match name {
        Some(name) => {
            let string = ns_string::from_rust_string(env, name);
            crate::objc::autorelease(env, string)
        }
        None => nil,
    }
}

- (id)peersWithConnectionState:(GKPeerConnectionState)peer_state {
    peer_ids(env, this, peer_state)
}

- (())connectToPeer:(id)peer_id withTimeout:(f64)timeout {
    let peer_id = ns_string::to_rust_string(env, peer_id).into_owned();
    let host = host(env, this);
    let Some(peer) = host.peers.get_mut(&peer_id) else {
        host.events.push(Event::ConnectionFailed(peer_id, "The peer is not known."));
        return;
    };
    let Some(address) = peer.address else {
        host.events.push(Event::ConnectionFailed(peer_id, "The peer does not accept connections."));
        return;
    };
    if peer.connection.is_some() || peer.connecting.is_some() {
        return;
    }
    log!("GKSession {:?}: connecting to {} at {}", this, peer_id, address);
    let timeout = Duration::from_secs_f64(timeout.clamp(1.0, 60.0));
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        let _ = sender.send(TcpStream::connect_timeout(&address, timeout));
    });
    peer.connecting = Some(receiver);
    host.events.push(Event::State(peer_id, GKPeerStateConnecting));
}

- (())cancelConnectToPeer:(id)peer_id {
    let peer_id = ns_string::to_rust_string(env, peer_id).into_owned();
    disconnect(env, this, Some(peer_id));
}

- (bool)acceptConnectionFromPeer:(id)peer_id error:(MutVoidPtr)error {
    let peer_id = ns_string::to_rust_string(env, peer_id).into_owned();
    if !error.is_null() {
        env.mem.write(error.cast::<id>(), nil);
    }
    let host = host(env, this);
    let Some(connection) = host
        .peers
        .get_mut(&peer_id)
        .and_then(|peer| peer.connection.as_mut())
        .filter(|connection| connection.phase == Phase::AwaitingDecision)
    else {
        return false;
    };
    log!("GKSession {:?}: accepting {}", this, peer_id);
    connection.send_line(&format!("{PROTOCOL}\tACCEPT"));
    connection.phase = Phase::Open;
    if let Some(peer) = host.peers.get_mut(&peer_id) {
        peer.available = false;
    }
    host.events.push(Event::State(peer_id, GKPeerStateConnected));
    poll_session(host);
    true
}

- (())denyConnectionFromPeer:(id)peer_id {
    let peer_id = ns_string::to_rust_string(env, peer_id).into_owned();
    let host = host(env, this);
    if let Some(connection) = host
        .peers
        .get_mut(&peer_id)
        .and_then(|peer| peer.connection.as_mut())
    {
        connection.send_line(&format!("{PROTOCOL}\tDENY"));
        let _ = connection.pump();
    }
    if let Some(peer) = host.peers.get_mut(&peer_id) {
        peer.connection = None;
    }
}

- (bool)sendData:(id)data
         toPeers:(id)peers // NSArray *
    withDataMode:(NSInteger)_mode
           error:(MutVoidPtr)error {
    if !error.is_null() {
        env.mem.write(error.cast::<id>(), nil);
    }
    let count: NSUInteger = msg![env; peers count];
    let peers: Vec<String> = (0..count)
        .map(|index| {
            let peer: id = msg![env; peers objectAtIndex:index];
            ns_string::to_rust_string(env, peer).into_owned()
        })
        .collect();
    send(env, this, data, Some(peers))
}

- (bool)sendDataToAllPeers:(id)data
              withDataMode:(NSInteger)_mode
                     error:(MutVoidPtr)error {
    if !error.is_null() {
        env.mem.write(error.cast::<id>(), nil);
    }
    send(env, this, data, None)
}

- (())disconnectFromAllPeers {
    disconnect(env, this, None);
}
- (())disconnectPeerFromAllPeers:(id)peer_id {
    let peer_id = ns_string::to_rust_string(env, peer_id).into_owned();
    disconnect(env, this, Some(peer_id));
}

@end

@implementation GKMatchRequest: NSObject

- (())setMinPlayers:(NSUInteger)_count {
}
- (())setMaxPlayers:(NSUInteger)_count {
}
- (())setPlayerGroup:(NSUInteger)_group {
}
- (())setPlayerAttributes:(u32)_attributes {
}
- (())setPlayersToInvite:(id)_players {
}
- (())setInviteMessage:(id)_message {
}

@end

@implementation GKMatchmakerViewController: UIViewController

- (id)initWithMatchRequest:(id)_request {
    log!("[(GKMatchmakerViewController*){:?} initWithMatchRequest:] -> nil", this);
    show_host_alert(env, "Multiplayer", NO_CONNECTIONS);
    release(env, this);
    nil
}
- (id)initWithInvite:(id)_invite {
    show_host_alert(env, "Multiplayer", NO_CONNECTIONS);
    release(env, this);
    nil
}

@end

};

fn rand_u32() -> u32 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.subsec_nanos());
    nanos ^ std::process::id().rotate_left(16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_frames_cross_a_connection() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        let mut client = Connection::new(client, Phase::AwaitingAnswer).unwrap();
        let mut server = Connection::new(server, Phase::AwaitingHello).unwrap();

        client.send_line("hello");
        client.send_frame(&[1, 2, 3]);
        client.send_frame(&[]);
        let deadline = Instant::now() + Duration::from_secs(5);
        while server.input.len() < 6 + 4 + 3 + 4 && Instant::now() < deadline {
            assert!(client.pump());
            assert!(server.pump());
        }
        assert_eq!(server.take_line().as_deref(), Some("hello"));
        assert_eq!(server.take_frame(), Ok(Some(vec![1, 2, 3])));
        assert_eq!(server.take_frame(), Ok(Some(vec![])));
        assert_eq!(server.take_frame(), Ok(None));

        drop(client);
        let deadline = Instant::now() + Duration::from_secs(5);
        while server.pump() && Instant::now() < deadline {}
        assert!(!server.pump());
    }

    #[test]
    fn oversized_frames_are_refused() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        let _client = client;
        let mut server = Connection::new(server, Phase::Open).unwrap();
        server
            .input
            .extend_from_slice(&((MAX_FRAME as u32) + 1).to_be_bytes());
        assert_eq!(server.take_frame(), Err(()));
    }
}
