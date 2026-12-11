/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `GKLeaderboardViewController` and `GKAchievementViewController`.
//!
//! The leaderboard screen is a plain list of the best scores on the score
//! server. There are no achievements, so that screen only says so.

use super::gk_leaderboard::{scope, GKLeaderboardTimeScope, GKLeaderboardTimeScopeAllTime};
use super::score_service::{Entry, Request};
use super::Pending;
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::NSInteger;
use crate::frameworks::uikit::ui_font::{
    UITextAlignment, UITextAlignmentCenter, UITextAlignmentLeft, UITextAlignmentRight,
};
use crate::objc::{
    id, msg, msg_class, msg_super, nil, objc_classes, release, retain, ClassExports,
};
use crate::Environment;

const BAR_HEIGHT: CGFloat = 44.0;
const ROW_HEIGHT: CGFloat = 32.0;
const MARGIN: CGFloat = 14.0;
const RANK_WIDTH: CGFloat = 34.0;
const SCORE_WIDTH: CGFloat = 110.0;
const FONT_SIZE: CGFloat = 16.0;
const UIBarButtonSystemItemDone: NSInteger = 0;

#[derive(Default)]
pub(super) struct ViewControllerState {
    /// Weak reference.
    delegate: id,
    category: Option<String>,
    time_scope: Option<GKLeaderboardTimeScope>,
    /// The leaderboards to step through with "Next".
    boards: Vec<String>,
    board: usize,
    /// `UINavigationItem*`. Retained by the navigation bar.
    navigation_item: id,
    /// `UILabel*` in the middle of the screen. Retained by its superview.
    message: id,
    /// The labels of the listed scores. Retained by their superview.
    rows: Vec<id>,
}

fn label(
    env: &mut Environment,
    parent: id,
    frame: CGRect,
    alignment: UITextAlignment,
    text: &str,
    highlighted: bool,
) -> id {
    let label: id = msg_class![env; UILabel alloc];
    let label: id = msg![env; label initWithFrame:frame];
    let clear: id = msg_class![env; UIColor clearColor];
    () = msg![env; label setBackgroundColor:clear];
    let color: id = if highlighted {
        msg_class![env; UIColor yellowColor]
    } else {
        msg_class![env; UIColor whiteColor]
    };
    () = msg![env; label setTextColor:color];
    let font: id = msg_class![env; UIFont systemFontOfSize:FONT_SIZE];
    () = msg![env; label setFont:font];
    () = msg![env; label setTextAlignment:alignment];
    let text = super::new_string(env, text);
    () = msg![env; label setText:text];
    release(env, text);
    () = msg![env; parent addSubview:label];
    release(env, label);
    label
}

/// Build the screen: a bar with a title and a "Done" button over a dark
/// page with one message in the middle.
fn load_view(env: &mut Environment, view_controller: id, title: &str, message: &str) {
    let screen: id = msg_class![env; UIScreen mainScreen];
    let bounds: CGRect = msg![env; screen bounds];

    let root: id = msg_class![env; UIView alloc];
    let root: id = msg![env; root initWithFrame:bounds];
    let background: id = msg_class![env; UIColor colorWithWhite:(0.13 as CGFloat)
                                                          alpha:(1.0 as CGFloat)];
    () = msg![env; root setBackgroundColor:background];

    let bar_frame = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize {
            width: bounds.size.width,
            height: BAR_HEIGHT,
        },
    };
    let bar: id = msg_class![env; UINavigationBar alloc];
    let bar: id = msg![env; bar initWithFrame:bar_frame];
    let title = super::new_string(env, title);
    let item: id = msg_class![env; UINavigationItem alloc];
    let item: id = msg![env; item initWithTitle:title];
    let done_selector = env.objc.lookup_selector("_touchHLE_done:").unwrap();
    let done: id = msg_class![env; UIBarButtonItem alloc];
    let done: id = msg![env; done initWithBarButtonSystemItem:UIBarButtonSystemItemDone
                                                       target:view_controller
                                                       action:done_selector];
    () = msg![env; item setRightBarButtonItem:done];
    () = msg![env; bar pushNavigationItem:item animated:false];
    super::state(env)
        .view_controllers
        .entry(view_controller)
        .or_default()
        .navigation_item = item;
    () = msg![env; root addSubview:bar];
    release(env, done);
    release(env, item);
    release(env, title);
    release(env, bar);

    let message_frame = CGRect {
        origin: CGPoint {
            x: MARGIN,
            y: BAR_HEIGHT,
        },
        size: CGSize {
            width: bounds.size.width - 2.0 * MARGIN,
            height: bounds.size.height - BAR_HEIGHT,
        },
    };
    let message = label(
        env,
        root,
        message_frame,
        UITextAlignmentCenter,
        message,
        false,
    );
    () = msg![env; message setNumberOfLines:(0 as NSInteger)];
    super::state(env)
        .view_controllers
        .entry(view_controller)
        .or_default()
        .message = message;

    () = msg![env; view_controller setView:root];
    release(env, root);
}

/// What to call a leaderboard on screen: the end of its category, which is
/// the part that tells the leaderboards of one game apart.
fn board_title(category: &str) -> String {
    let name = category
        .split_once(".lb.")
        .map_or(category, |(_, name)| name);
    name.replace('.', " ")
}

/// Ask for the scores of the leaderboard the screen is on.
fn request_board(env: &mut Environment, view_controller: id) {
    let state = super::state(env);
    let Some(view_state) = state.view_controllers.get(&view_controller) else {
        return;
    };
    let category = view_state.boards.get(view_state.board).cloned();
    let time_scope = view_state.time_scope;
    let navigation_item = view_state.navigation_item;

    let title = category
        .as_deref()
        .map_or("Leaderboard".to_string(), board_title);
    let title = super::new_string(env, &title);
    () = msg![env; navigation_item setTitle:title];
    release(env, title);

    retain(env, view_controller);
    super::start(
        env,
        Request::Board {
            category,
            scope: scope(time_scope.unwrap_or(GKLeaderboardTimeScopeAllTime)),
            limit: super::gk_leaderboard::MAX_SCORES,
        },
        Pending::Show { view_controller },
    );
}

/// The server has listed the leaderboards: start on one for scores, the one
/// the app last used if it is one, and offer "Next" if there are more.
pub(super) fn show_boards(env: &mut Environment, view_controller: id, boards: Option<Vec<String>>) {
    let Some(boards) = boards else {
        show_entries(env, view_controller, None);
        return;
    };
    let last_category = super::state(env).last_category.clone();
    let Some(view_state) = super::state(env).view_controllers.get_mut(&view_controller) else {
        return;
    };
    let last_category = last_category.filter(|category| category.ends_with("score"));
    view_state.board = boards
        .iter()
        .position(|board| Some(board) == last_category.as_ref())
        .or(boards.iter().position(|board| board.ends_with("score")))
        .unwrap_or(0);
    let navigation_item = view_state.navigation_item;
    let has_several = boards.len() > 1;
    view_state.boards = boards;

    if has_several {
        let next_selector = env.objc.lookup_selector("_touchHLE_next:").unwrap();
        let title = super::new_string(env, "Next");
        let next: id = msg_class![env; UIBarButtonItem alloc];
        let next: id = msg![env; next initWithTitle:title
                                              style:(0 as NSInteger)
                                             target:view_controller
                                             action:next_selector];
        () = msg![env; navigation_item setLeftBarButtonItem:next];
        release(env, next);
        release(env, title);
    }
    request_board(env, view_controller);
}

fn set_message(env: &mut Environment, view_controller: id, text: &str) {
    let message = super::state(env)
        .view_controllers
        .get(&view_controller)
        .map_or(nil, |state| state.message);
    let text = super::new_string(env, text);
    () = msg![env; message setText:text];
    release(env, text);
}

/// Fill the leaderboard screen with what the server listed, or say that it
/// could not be reached.
pub(super) fn show_entries(env: &mut Environment, view_controller: id, entries: Option<&[Entry]>) {
    let Some(state) = super::state(env).view_controllers.get_mut(&view_controller) else {
        return;
    };
    for row in std::mem::take(&mut state.rows) {
        () = msg![env; row removeFromSuperview];
    }
    let Some(entries) = entries else {
        set_message(
            env,
            view_controller,
            "The score server could not be reached.",
        );
        return;
    };
    if entries.is_empty() {
        set_message(env, view_controller, "No scores yet.");
        return;
    }
    set_message(env, view_controller, "");

    let local_player_id = super::local_player_id(env);
    let root: id = msg![env; view_controller view];
    let bounds: CGRect = msg![env; root bounds];
    let visible_rows = ((bounds.size.height - BAR_HEIGHT - MARGIN) / ROW_HEIGHT) as usize;
    let mut rows = Vec::new();
    for (index, entry) in entries.iter().take(visible_rows).enumerate() {
        let highlighted = Some(&entry.player_id) == local_player_id.as_ref();
        let y = BAR_HEIGHT + MARGIN / 2.0 + index as CGFloat * ROW_HEIGHT;
        let name_x = MARGIN + RANK_WIDTH;
        let score_x = bounds.size.width - MARGIN - SCORE_WIDTH;
        let columns = [
            (
                MARGIN,
                RANK_WIDTH,
                UITextAlignmentLeft,
                format!("{}.", entry.rank),
            ),
            (
                name_x,
                score_x - name_x,
                UITextAlignmentLeft,
                entry.name.clone(),
            ),
            (
                score_x,
                SCORE_WIDTH,
                UITextAlignmentRight,
                entry.value.to_string(),
            ),
        ];
        for (x, width, alignment, text) in columns {
            let frame = CGRect {
                origin: CGPoint { x, y },
                size: CGSize {
                    width,
                    height: ROW_HEIGHT,
                },
            };
            rows.push(label(env, root, frame, alignment, &text, highlighted));
        }
    }
    if let Some(state) = super::state(env).view_controllers.get_mut(&view_controller) {
        state.rows = rows;
    }
}

pub(super) fn is_showing_over_window(env: &mut Environment) -> bool {
    super::state(env).dashboard != nil
}

/// Show the leaderboard screen over the app's window, for apps that have no
/// view controller to present it from. Its "Done" button takes it away.
pub(super) fn show_over_window(env: &mut Environment) {
    let application: id = msg_class![env; UIApplication sharedApplication];
    let window: id = msg![env; application keyWindow];
    if window == nil {
        return;
    }
    let view_controller: id = msg_class![env; GKLeaderboardViewController new];
    super::state(env).dashboard = view_controller;
    let view: id = msg![env; view_controller view];
    let bounds: CGRect = msg![env; window bounds];
    () = msg![env; view setFrame:bounds];
    () = msg![env; view_controller viewWillAppear:false];
    () = msg![env; window addSubview:view];
}

fn delegate(env: &mut Environment, view_controller: id) -> id {
    super::state(env)
        .view_controllers
        .get(&view_controller)
        .map_or(nil, |state| state.delegate)
}

fn set_delegate(env: &mut Environment, view_controller: id, delegate: id) {
    super::state(env)
        .view_controllers
        .entry(view_controller)
        .or_default()
        .delegate = delegate;
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation GKLeaderboardViewController: UIViewController

- (())dealloc {
    super::state(env).view_controllers.remove(&this);
    msg_super![env; this dealloc]
}

- (id)leaderboardDelegate {
    delegate(env, this)
}
- (())setLeaderboardDelegate:(id)delegate {
    set_delegate(env, this, delegate);
}
- (())setCategory:(id)category { // NSString*
    let category = super::string_or_none(env, category);
    super::state(env).view_controllers.entry(this).or_default().category = category;
}
- (())setTimeScope:(GKLeaderboardTimeScope)time_scope {
    super::state(env).view_controllers.entry(this).or_default().time_scope = Some(time_scope);
}

- (())loadView {
    load_view(env, this, "Leaderboard", "Loading…");
}

- (())viewWillAppear:(bool)_animated {
    if !super::is_authenticated(env) {
        show_entries(env, this, None);
        return;
    }
    let view_state = super::state(env).view_controllers.entry(this).or_default();
    if let Some(category) = view_state.category.clone() {
        view_state.boards = vec![category];
        view_state.board = 0;
        request_board(env, this);
    } else {
        retain(env, this);
        super::start(env, Request::Boards, Pending::ListBoards { view_controller: this });
    }
}

- (())_touchHLE_next:(id)_sender {
    let Some(view_state) = super::state(env).view_controllers.get_mut(&this) else {
        return;
    };
    if view_state.boards.is_empty() {
        return;
    }
    view_state.board = (view_state.board + 1) % view_state.boards.len();
    request_board(env, this);
}

- (())_touchHLE_done:(id)_sender {
    if super::state(env).dashboard == this {
        let view: id = msg![env; this view];
        () = msg![env; view removeFromSuperview];
        super::state(env).dashboard = nil;
        release(env, this);
        super::openfeint::dashboard_closed(env);
        return;
    }
    let delegate = delegate(env, this);
    () = msg![env; delegate leaderboardViewControllerDidFinish:this];
}

@end

@implementation GKAchievementViewController: UIViewController

- (())dealloc {
    super::state(env).view_controllers.remove(&this);
    msg_super![env; this dealloc]
}

- (id)achievementDelegate {
    delegate(env, this)
}
- (())setAchievementDelegate:(id)delegate {
    set_delegate(env, this, delegate);
}

- (())loadView {
    load_view(env, this, "Achievements", "Achievements are not kept by the score server.");
}

- (())_touchHLE_done:(id)_sender {
    let delegate = delegate(env, this);
    () = msg![env; delegate achievementViewControllerDidFinish:this];
}

@end

};
