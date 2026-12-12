/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! GameKit framework.
//!
//! Some features of this framework are only in iOS 4.1+, but some games (like
//! "Cut the Rope") may use it to check for game center availability with
//! a `respondsToSelector:` call to some objects of this framework.
//! Thus, we need to provide some stubs in order to not crash on that call.
//!
//! Game Center itself is gone for these apps. When the `--score-server=`
//! option names a touchHLE_MJ score server, the leaderboard classes work
//! against it: the local player is whoever that server registered this
//! install as, and every player on the server counts as a friend. Without the
//! option there is no local player, which apps take to mean that Game Center
//! is not available.

mod gk_achievement;
mod gk_leaderboard;
mod gk_local_player;
mod gk_score;
pub mod gk_session;
mod gk_view_controllers;
pub mod openfeint;
pub mod score_service;

use crate::frameworks::foundation::ns_string::{from_rust_string, get_static_str, to_rust_string};
use crate::frameworks::foundation::NSInteger;
use crate::libc::blocks;
use crate::mem::MutVoidPtr;
use crate::objc::{id, msg, msg_class, nil, release, retain};
use crate::Environment;
use score_service::{Client, Reply, Request, Ticket};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const DYLIB: crate::dyld::HostDylib = crate::dyld::HostDylib {
    path: "/System/Library/Frameworks/GameKit.framework/GameKit",
    aliases: &[],
    class_exports: &[
        gk_achievement::CLASSES,
        gk_leaderboard::CLASSES,
        gk_local_player::CLASSES,
        gk_score::CLASSES,
        gk_session::CLASSES,
        gk_view_controllers::CLASSES,
    ],
    constant_exports: &[gk_local_player::CONSTANTS],
    function_exports: &[],
};

const GKErrorDomain: &str = "GKErrorDomain";
const GKErrorCommunicationsFailure: NSInteger = 3;
const GKErrorNotAuthenticated: NSInteger = 6;

const DEFAULT_PLAYER_NAME: &str = "Player";
const REPEATED_REPORT_WINDOW: Duration = Duration::from_secs(5);

/// What to do when the reply to a request arrives.
enum Pending {
    Register,
    Rename,
    /// The handler is a copied block taking an `NSError*`.
    Report {
        handler: MutVoidPtr,
    },
    /// The leaderboard is retained. The handler is a copied block taking an
    /// `NSArray*` and an `NSError*`.
    Load {
        leaderboard: id,
        handler: MutVoidPtr,
    },
    /// The view controller is retained.
    ListBoards {
        view_controller: id,
    },
    /// The view controller is retained.
    Show {
        view_controller: id,
    },
    /// The view controller is retained.
    ShowAchievements {
        view_controller: id,
    },
}

/// A completion handler to call on the next turn of the run loop: a copied
/// block and the retained objects to call it with.
struct Deferred {
    handler: MutVoidPtr,
    objects: Vec<id>,
}

#[derive(Default)]
pub struct State {
    /// `None` until first needed, `Some(None)` without a score server.
    client: Option<Option<Client>>,
    authenticated: bool,
    authenticating: bool,
    /// `GKLocalPlayer*`, kept for as long as the app runs.
    local_player: id,
    /// Copied blocks taking an `NSError*`.
    authentication_handlers: Vec<MutVoidPtr>,
    /// The app's `OpenFeintDelegate`, retained.
    openfeint_delegate: id,
    pending: HashMap<Ticket, Pending>,
    deferred: Vec<Deferred>,
    player_names: HashMap<String, String>,
    /// The category the app last posted to or loaded.
    last_category: Option<String>,
    /// The category and value last posted, and when.
    last_report: Option<((String, i64), Instant)>,
    view_controllers: HashMap<id, gk_view_controllers::ViewControllerState>,
    /// The view controller shown in place of OpenFeint's dashboard,
    /// retained while it is on screen.
    dashboard: id,
    /// The highest percentage reported for each achievement in this run.
    reported_achievements: HashMap<String, u32>,
    sessions: gk_session::State,
}

fn state(env: &mut Environment) -> &mut State {
    &mut env.framework_state.game_kit
}

fn client(env: &mut Environment) -> Option<&mut Client> {
    if env.framework_state.game_kit.client.is_none() {
        let client = env.options.score_server.clone().and_then(|server| {
            let name = env
                .options
                .player_name
                .clone()
                .unwrap_or(DEFAULT_PLAYER_NAME.to_string());
            let game = env.bundle.bundle_identifier().to_string();
            let version = env.bundle.display_version().unwrap_or_default().to_string();
            let directory = crate::paths::user_data_base_path().to_path_buf();
            match Client::new(&server, &name, &game, &version, directory) {
                Ok(client) => {
                    log!("Scores go to the score server at {}", server);
                    Some(client)
                }
                Err(e) => {
                    log!("Warning: not using the score server: {}", e);
                    None
                }
            }
        });
        env.framework_state.game_kit.client = Some(client);
    }
    env.framework_state
        .game_kit
        .client
        .as_mut()
        .unwrap()
        .as_mut()
}

fn start(env: &mut Environment, request: Request, pending: Pending) {
    let ticket = client(env).unwrap().start(request);
    state(env).pending.insert(ticket, pending);
}

fn make_error(env: &mut Environment, code: NSInteger) -> id {
    let domain = get_static_str(env, GKErrorDomain);
    msg_class![env; NSError errorWithDomain:domain code:code userInfo:nil]
}

/// Call a completion handler on the next turn of the run loop, as GameKit
/// does: never before the method that took the handler has returned.
fn defer(env: &mut Environment, handler: MutVoidPtr, objects: Vec<id>) {
    if handler.is_null() {
        return;
    }
    let handler = blocks::block_copy(env, handler);
    for &object in &objects {
        retain(env, object);
    }
    state(env).deferred.push(Deferred { handler, objects });
}

fn call_handler(env: &mut Environment, handler: MutVoidPtr, objects: &[id]) {
    if handler.is_null() {
        return;
    }
    match *objects {
        [object] => blocks::invoke_block_with_object(env, handler, object),
        [first, second] => blocks::invoke_block_with_objects(env, handler, first, second),
        _ => unreachable!(),
    }
}

/// The local player, or `nil` when there is no score server.
fn local_player(env: &mut Environment) -> id {
    if client(env).is_none() {
        return nil;
    }
    if state(env).local_player == nil {
        let player: id = msg_class![env; GKLocalPlayer new];
        state(env).local_player = player;
    }
    state(env).local_player
}

fn is_authenticated(env: &mut Environment) -> bool {
    state(env).authenticated
}

fn local_player_id(env: &mut Environment) -> Option<String> {
    if !state(env).authenticated {
        return None;
    }
    Some(client(env)?.identity()?.player_id.clone())
}

fn player_name(env: &mut Environment, player_id: &str) -> String {
    state(env)
        .player_names
        .get(player_id)
        .cloned()
        .unwrap_or(DEFAULT_PLAYER_NAME.to_string())
}

/// Sign the local player in, registering this install with the server the
/// first time. `handler` is a block taking an `NSError*`, or null.
fn authenticate(env: &mut Environment, handler: MutVoidPtr) {
    let Some(client) = client(env) else {
        let error = make_error(env, GKErrorCommunicationsFailure);
        defer(env, handler, vec![error]);
        return;
    };
    let identity = client.identity().cloned();
    let wanted_name = client.player_name().to_string();
    if state(env).authenticated {
        defer(env, handler, vec![nil]);
        return;
    }
    if !handler.is_null() {
        let handler = blocks::block_copy(env, handler);
        state(env).authentication_handlers.push(handler);
    }
    if state(env).authenticating {
        return;
    }
    state(env).authenticating = true;
    match identity {
        Some(identity) => {
            if identity.name != wanted_name {
                start(env, Request::Rename, Pending::Rename);
            }
            finish_authentication(env, true);
        }
        None => start(env, Request::Register, Pending::Register),
    }
}

fn finish_authentication(env: &mut Environment, succeeded: bool) {
    state(env).authenticating = false;
    state(env).authenticated = succeeded;
    let error = if succeeded {
        let identity = client(env).unwrap().identity().unwrap().clone();
        log!(
            "Signed in to the score server as {:?} ({})",
            identity.name,
            identity.player_id
        );
        let player = local_player(env);
        gk_local_player::set_player(env, player, &identity.player_id, &identity.name);
        state(env)
            .player_names
            .insert(identity.player_id, identity.name);
        nil
    } else {
        make_error(env, GKErrorCommunicationsFailure)
    };

    for handler in std::mem::take(&mut state(env).authentication_handlers) {
        call_handler(env, handler, &[error]);
        blocks::block_release(env, handler);
    }
    if !succeeded {
        return;
    }

    let name = get_static_str(
        env,
        gk_local_player::GKPlayerAuthenticationDidChangeNotificationName,
    );
    let center: id = msg_class![env; NSNotificationCenter defaultCenter];
    let player = local_player(env);
    () = msg![env; center postNotificationName:name object:player];

    openfeint::notify_logged_in(env);
}

fn report_score(
    env: &mut Environment,
    category: Option<String>,
    value: i64,
    context: u64,
    handler: MutVoidPtr,
) {
    let Some(category) = category.filter(|_| is_authenticated(env)) else {
        let error = make_error(env, GKErrorNotAuthenticated);
        defer(env, handler, vec![error]);
        return;
    };
    state(env).last_category = Some(category.clone());

    // An app can post one score both through OpenFeint and to Game Center.
    let report = (category.clone(), value);
    let repeated = state(env)
        .last_report
        .as_ref()
        .is_some_and(|(last, when)| *last == report && when.elapsed() < REPEATED_REPORT_WINDOW);
    if repeated {
        defer(env, handler, vec![nil]);
        return;
    }
    state(env).last_report = Some((report, Instant::now()));

    log!("Posting score {} to {:?}", value, category);
    let handler = blocks::block_copy(env, handler);
    start(
        env,
        Request::Submit {
            category,
            value,
            context,
        },
        Pending::Report { handler },
    );
}

/// Report how far the player has got with an achievement, unless as much was
/// already reported while the app has been running. `handler` is a block
/// taking an `NSError*`, or null.
fn report_achievement(
    env: &mut Environment,
    identifier: String,
    percent: f64,
    handler: MutVoidPtr,
) {
    if !is_authenticated(env) {
        let error = make_error(env, GKErrorNotAuthenticated);
        defer(env, handler, vec![error]);
        return;
    }
    let percent = percent.clamp(0.0, 100.0).floor() as u32;
    let reported = state(env).reported_achievements.get(&identifier).copied();
    if reported.is_some_and(|reported| reported >= percent) {
        defer(env, handler, vec![nil]);
        return;
    }
    state(env)
        .reported_achievements
        .insert(identifier.clone(), percent);
    log!("Reporting achievement {:?} at {}%", identifier, percent);
    let handler = blocks::block_copy(env, handler);
    start(
        env,
        Request::ReportAchievement {
            identifier,
            percent,
        },
        Pending::Report { handler },
    );
}

/// Run the completion handlers that are due and deal with the replies that
/// have arrived from the score server. To be called on the main thread by
/// its run loop.
pub fn handle_replies(env: &mut Environment) {
    if matches!(state(env).client, None | Some(None)) && state(env).deferred.is_empty() {
        return;
    }

    for Deferred { handler, objects } in std::mem::take(&mut state(env).deferred) {
        call_handler(env, handler, &objects);
        blocks::block_release(env, handler);
        for object in objects {
            release(env, object);
        }
    }

    let Some(client) = client(env) else {
        return;
    };
    for (ticket, reply) in client.poll() {
        let Some(pending) = state(env).pending.remove(&ticket) else {
            continue;
        };
        if let Reply::Failed(message) = &reply {
            log!("Warning: {}", message);
        }
        match (pending, reply) {
            (Pending::Register, Reply::Registered(identity)) => {
                client_mut(env).set_identity(identity);
                finish_authentication(env, true);
            }
            (Pending::Register, _) => finish_authentication(env, false),
            (Pending::Rename, Reply::Renamed) => {
                let client = client_mut(env);
                let mut identity = client.identity().unwrap().clone();
                identity.name = client.player_name().to_string();
                client.set_identity(identity.clone());
                let player = local_player(env);
                gk_local_player::set_player(env, player, &identity.player_id, &identity.name);
                state(env)
                    .player_names
                    .insert(identity.player_id, identity.name);
            }
            (Pending::Rename, _) => {}
            (Pending::Report { handler }, reply) => {
                let error = if reply == Reply::Submitted {
                    nil
                } else {
                    make_error(env, GKErrorCommunicationsFailure)
                };
                call_handler(env, handler, &[error]);
                blocks::block_release(env, handler);
            }
            (
                Pending::Load {
                    leaderboard,
                    handler,
                },
                reply,
            ) => {
                let (scores, error) = match reply {
                    Reply::Board(entries, own) => {
                        remember_names(env, &entries);
                        let scores =
                            gk_leaderboard::set_entries(env, leaderboard, &entries, own.as_ref());
                        (scores, nil)
                    }
                    _ => (nil, make_error(env, GKErrorCommunicationsFailure)),
                };
                call_handler(env, handler, &[scores, error]);
                blocks::block_release(env, handler);
                release(env, leaderboard);
            }
            (Pending::ListBoards { view_controller }, reply) => {
                let boards = match reply {
                    Reply::Boards(boards) => Some(boards),
                    _ => None,
                };
                gk_view_controllers::show_boards(env, view_controller, boards);
                release(env, view_controller);
            }
            (Pending::Show { view_controller }, reply) => {
                let listing = match reply {
                    Reply::Board(entries, own) => {
                        remember_names(env, &entries);
                        Some((entries, own))
                    }
                    _ => None,
                };
                gk_view_controllers::show_entries(
                    env,
                    view_controller,
                    listing
                        .as_ref()
                        .map(|(entries, own)| (entries.as_slice(), own.as_ref())),
                );
                release(env, view_controller);
            }
            (Pending::ShowAchievements { view_controller }, reply) => {
                let achievements = match reply {
                    Reply::Achievements(achievements) => Some(achievements),
                    _ => None,
                };
                gk_view_controllers::show_achievements(env, view_controller, achievements);
                release(env, view_controller);
            }
        }
    }
}

fn client_mut(env: &mut Environment) -> &mut Client {
    client(env).unwrap()
}

fn remember_names(env: &mut Environment, entries: &[score_service::Entry]) {
    for entry in entries {
        state(env)
            .player_names
            .insert(entry.player_id.clone(), entry.name.clone());
    }
}

fn string_or_none(env: &mut Environment, string: id) -> Option<String> {
    (string != nil).then(|| to_rust_string(env, string).to_string())
}

fn new_string(env: &mut Environment, string: &str) -> id {
    from_rust_string(env, string.to_string())
}
