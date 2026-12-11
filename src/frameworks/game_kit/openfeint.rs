/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! The few things the faked OpenFeint classes do when there is a score
//! server.
//!
//! OpenFeint is where older apps post their scores, and it is also what
//! signs later apps in to Game Center and maps its leaderboards to Game
//! Center's. Its service is gone and its classes are fakes that ignore
//! every message (see `objc::messages`). The class methods handled here are
//! the exception.

use super::gk_view_controllers;
use crate::frameworks::foundation::ns_string::get_static_str;
use crate::mem::{guest_size_of, ConstPtr};
use crate::objc::{id, msg, msg_class, nil, release, retain, SEL};
use crate::Environment;

const GAME_CENTER_TABLE: &str = "OFGameCenter";
const HIGH_SCORE_SERVICE: &str = "OFHighScoreService";
const ACHIEVEMENT_SERVICE: &str = "OFAchievementService";
const LEADERBOARD_KEYWORD: &str = "forLeaderboard";

/// Mega Jump's OpenFeint leaderboards, for the builds that come without an
/// `OFGameCenter.plist`. The first three are named as the later builds'
/// tables name them. The last three are the ones 2.0.2 posts its score,
/// height and coins to, in that order.
const MEGA_JUMP_LEADERBOARDS: &[(&str, &str)] = &[
    ("385873", "com.getsetgames.megajump.lb.hardcore.score"),
    ("385883", "com.getsetgames.megajump.lb.hardcore.height"),
    ("385893", "com.getsetgames.megajump.lb.hardcore.coins"),
    ("208003", "com.getsetgames.megajump.lb.score"),
    ("345163", "com.getsetgames.megajump.lb.height"),
    ("343193", "com.getsetgames.megajump.lb.coins"),
];

/// The `index`th object argument of the message being handled, counted
/// after any 64-bit first argument that fills both free registers.
fn stack_argument(env: &mut Environment, index: u32) -> id {
    let stack_pointer = env.cpu.regs()[crate::cpu::Cpu::SP];
    let argument: ConstPtr<id> = ConstPtr::from_bits(stack_pointer + index * guest_size_of::<id>());
    env.mem.read(argument)
}

/// Handle a class method of a faked OpenFeint class. Returns what the
/// method returns, which is zero for everything not handled.
pub fn class_method(env: &mut Environment, class: &str, selector: &str) -> u32 {
    if class == "OpenFeint" && selector.starts_with("launchDashboard") {
        launch_dashboard(env, selector);
        return 0;
    }
    if super::client(env).is_none() {
        return 0;
    }
    match (class, selector) {
        ("OpenFeint", "getGameCenterLeaderboardCategory:") => {
            let leaderboard_id: id = id::from_bits(env.cpu.regs()[2]);
            game_center_category(env, leaderboard_id).to_bits()
        }
        ("OpenFeint", "isLoggedIntoGameCenter") => super::is_authenticated(env) as u32,
        (HIGH_SCORE_SERVICE, selector) if selector.starts_with("setHighScore:") => {
            set_high_score(env, selector);
            0
        }
        (ACHIEVEMENT_SERVICE, selector)
            if selector.starts_with("queueUpdateAchievement:andPercentComplete:")
                || selector.starts_with("updateAchievement:andPercentComplete:") =>
        {
            let percent_low = env.cpu.regs()[3];
            let percent_high = stack_argument(env, 0).to_bits();
            let percent = f64::from_bits((percent_high as u64) << 32 | percent_low as u64);
            update_achievement(env, percent);
            0
        }
        (ACHIEVEMENT_SERVICE, selector) if selector.starts_with("unlockAchievement:") => {
            update_achievement(env, 100.0);
            0
        }
        _ => 0,
    }
}

/// Called when the app initialises OpenFeint with its delegates.
pub fn initialized(env: &mut Environment, delegates: id) {
    if delegates == nil || super::client(env).is_none() {
        return;
    }
    let delegate: id = msg![env; delegates openFeintDelegate];
    retain(env, delegate);
    let old_delegate = std::mem::replace(&mut super::state(env).openfeint_delegate, delegate);
    release(env, old_delegate);
    if super::is_authenticated(env) {
        notify_logged_in(env);
    } else {
        super::authenticate(env, crate::mem::MutVoidPtr::null());
    }
}

fn send_to_delegate(env: &mut Environment, selector_name: &str) {
    let delegate = super::state(env).openfeint_delegate;
    if delegate == nil {
        return;
    }
    let selector: SEL = env
        .objc
        .register_host_selector(selector_name.to_string(), &mut env.mem);
    let responds: bool = msg![env; delegate respondsToSelector:selector];
    if responds {
        let _: id = msg![env; delegate performSelector:selector];
    }
}

/// OpenFeint signs in to Game Center for the app and tells its delegate.
pub(super) fn notify_logged_in(env: &mut Environment) {
    if super::is_authenticated(env) {
        send_to_delegate(env, "userLoggedInToGameCenter");
    }
}

/// The Game Center category that the app's `OFGameCenter.plist` gives for
/// an OpenFeint leaderboard, or `nil`.
fn game_center_category(env: &mut Environment, leaderboard_id: id) -> id {
    game_center_identifier(env, "Leaderboards", leaderboard_id)
}

/// The Game Center identifier that the app's `OFGameCenter.plist` gives in
/// one of its tables for an OpenFeint identifier, or `nil`.
fn game_center_identifier(env: &mut Environment, table_name: &str, openfeint_id: id) -> id {
    if openfeint_id == nil {
        return nil;
    }
    let bundle: id = msg_class![env; NSBundle mainBundle];
    let name = get_static_str(env, GAME_CENTER_TABLE);
    let extension = get_static_str(env, "plist");
    let path: id = msg![env; bundle pathForResource:name ofType:extension];
    if path == nil {
        return nil;
    }
    let table: id = msg_class![env; NSDictionary dictionaryWithContentsOfFile:path];
    let key = super::new_string(env, table_name);
    let entries: id = msg![env; table objectForKey:key];
    release(env, key);
    msg![env; entries objectForKey:openfeint_id]
}

/// `+[OFAchievementService queueUpdateAchievement:andPercentComplete:…]` and
/// the other ways to report an achievement: report it to the score server,
/// under the Game Center identifier the app maps it to, or else named after
/// its OpenFeint identifier.
fn update_achievement(env: &mut Environment, percent: f64) {
    let achievement_id: id = id::from_bits(env.cpu.regs()[2]);
    if achievement_id == nil {
        return;
    }
    let mapped = game_center_identifier(env, "Achievements", achievement_id);
    let identifier = match super::string_or_none(env, mapped) {
        Some(identifier) => identifier,
        None => {
            let achievement_id: id = msg![env; achievement_id description];
            let achievement_id = super::string_or_none(env, achievement_id).unwrap_or_default();
            format!("openfeint.{achievement_id}")
        }
    };
    super::report_achievement(env, identifier, percent, crate::mem::MutVoidPtr::null());
}

/// `+[OFHighScoreService setHighScore:…forLeaderboard:…]`, in any of its
/// forms: post the score to the score server. The leaderboard is the Game
/// Center category the app maps it to, or else one of
/// [MEGA_JUMP_LEADERBOARDS], or else named after its OpenFeint identifier.
fn set_high_score(env: &mut Environment, selector: &str) {
    let Some(leaderboard_argument) = selector
        .split(':')
        .position(|keyword| keyword == LEADERBOARD_KEYWORD)
    else {
        return;
    };
    let registers = env.cpu.regs();
    let score = ((registers[3] as u64) << 32 | registers[2] as u64) as i64;
    let leaderboard_id = stack_argument(env, leaderboard_argument as u32 - 1);
    if leaderboard_id == nil {
        return;
    }

    let category = game_center_category(env, leaderboard_id);
    let category = match super::string_or_none(env, category) {
        Some(category) => category,
        None => {
            let leaderboard_id: id = msg![env; leaderboard_id description];
            let leaderboard_id = super::string_or_none(env, leaderboard_id).unwrap_or_default();
            MEGA_JUMP_LEADERBOARDS
                .iter()
                .find(|&&(known_id, _)| known_id == leaderboard_id)
                .map_or(format!("openfeint.{leaderboard_id}"), |&(_, category)| {
                    category.to_string()
                })
        }
    };
    super::report_score(
        env,
        Some(category),
        score,
        0,
        crate::mem::MutVoidPtr::null(),
    );
}

/// The dashboard pages that show leaderboards.
const LEADERBOARD_PAGES: &[&str] = &[
    "launchDashboard",
    "launchDashboardWithDelegate:",
    "launchDashboardWithListLeaderboardsPage",
    "launchDashboardWithHighscorePage:",
];

/// `+[OpenFeint launchDashboard]` and its variants: show the leaderboards if
/// there is a score server, or else say why nothing else can be shown.
fn launch_dashboard(env: &mut Environment, selector: &str) {
    let leaderboards = LEADERBOARD_PAGES.contains(&selector);
    let achievements = selector == "launchDashboardWithAchievementsPage";
    if (leaderboards || achievements) && super::client(env).is_some() {
        show_dashboard(env, achievements);
        return;
    }
    let message = if leaderboards || achievements {
        "OpenFeint's service has closed. Leaderboards and achievements are shown here when a score server is set in touchHLE."
    } else {
        "OpenFeint's service has closed, so this page is not available."
    };
    crate::frameworks::uikit::ui_view::ui_alert_view::show_host_alert(env, "OpenFeint", message);
}

/// Show the leaderboard or achievements screen over the app, with the
/// delegate told as OpenFeint tells it.
fn show_dashboard(env: &mut Environment, achievements: bool) {
    if gk_view_controllers::is_showing_over_window(env) {
        return;
    }
    send_to_delegate(env, "dashboardWillAppear");
    gk_view_controllers::show_over_window(env, achievements);
    send_to_delegate(env, "dashboardDidAppear");
}

/// Called when the leaderboard screen shown by [show_dashboard] is closed.
pub(super) fn dashboard_closed(env: &mut Environment) {
    send_to_delegate(env, "dashboardWillDisappear");
    send_to_delegate(env, "dashboardDidDisappear");
}
