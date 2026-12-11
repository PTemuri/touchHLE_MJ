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
use super::score_service::{Achievement, Entry, Request};
use super::Pending;
use crate::frameworks::core_graphics::{CGFloat, CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::ns_string::get_static_str;
use crate::frameworks::foundation::NSInteger;
use crate::frameworks::uikit::ui_font::{
    UITextAlignment, UITextAlignmentCenter, UITextAlignmentLeft, UITextAlignmentRight,
};
use crate::objc::{
    id, msg, msg_class, msg_super, nil, objc_classes, release, retain, ClassExports,
};
use crate::Environment;

const BAR_HEIGHT: CGFloat = 44.0;
const TITLE_HEIGHT: CGFloat = 40.0;
const TITLE_FONT_SIZE: CGFloat = 26.0;
const PANEL_MARGIN: CGFloat = 12.0;
const PANEL_BORDER: CGFloat = 2.0;
const PANEL_RADIUS: CGFloat = 12.0;
const PANEL_PADDING: CGFloat = 8.0;
const ROW_HEIGHT: CGFloat = 34.0;
const RANK_WIDTH: CGFloat = 36.0;
const SCORE_WIDTH: CGFloat = 104.0;
const FONT_SIZE: CGFloat = 17.0;
const UIBarButtonSystemItemDone: NSInteger = 0;

/// Pictures to put behind the screen, if the app has one of them: Mega
/// Jump's wallpapers, then any app's launch picture.
const BACKGROUNDS: &[&str] = &[
    "Mega-Jump-Wallpaper-Title-02.jpg",
    "MegaJump-Wallpaper-Title-01.jpg",
    "Default.png",
];

type Rgba = (CGFloat, CGFloat, CGFloat, CGFloat);
const FALLBACK_BACKGROUND: Rgba = (0.05, 0.12, 0.24, 1.0);
const BACKGROUND_SHADE: Rgba = (0.0, 0.0, 0.0, 0.25);
const TITLE_COLOR: Rgba = (1.0, 0.84, 0.10, 1.0);
const TITLE_SHADOW_COLOR: Rgba = (0.60, 0.13, 0.0, 1.0);
const PANEL_BORDER_COLOR: Rgba = (0.45, 0.80, 1.0, 1.0);
const PANEL_COLOR: Rgba = (0.02, 0.04, 0.08, 0.82);
const TEXT_COLOR: Rgba = (1.0, 1.0, 1.0, 1.0);
const OWN_ROW_COLOR: Rgba = (1.0, 1.0, 1.0, 0.16);
const DONE_COLOR: Rgba = (0.33, 0.70, 0.13, 1.0);
const NEXT_COLOR: Rgba = (0.90, 0.09, 0.49, 1.0);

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
    /// The `UILabel*` of the title and the one drawn under it as its shadow.
    /// Retained by their superview.
    title_labels: [id; 2],
    /// The `UIView*` that the list is drawn in. Retained by its superview.
    panel: id,
    /// `UILabel*` in the middle of the panel. Retained by its superview.
    message: id,
    /// The views of the listed scores. Retained by their superview.
    rows: Vec<id>,
}

fn color(env: &mut Environment, (red, green, blue, alpha): Rgba) -> id {
    msg_class![env; UIColor colorWithRed:red green:green blue:blue alpha:alpha]
}

fn filled_view(
    env: &mut Environment,
    parent: id,
    frame: CGRect,
    fill: Rgba,
    radius: CGFloat,
) -> id {
    let view: id = msg_class![env; UIView alloc];
    let view: id = msg![env; view initWithFrame:frame];
    let fill = color(env, fill);
    () = msg![env; view setBackgroundColor:fill];
    if radius > 0.0 {
        let layer: id = msg![env; view layer];
        () = msg![env; layer setCornerRadius:radius];
    }
    () = msg![env; parent addSubview:view];
    release(env, view);
    view
}

fn label(
    env: &mut Environment,
    parent: id,
    frame: CGRect,
    alignment: UITextAlignment,
    text: &str,
    text_color: Rgba,
    font_size: CGFloat,
) -> id {
    let label: id = msg_class![env; UILabel alloc];
    let label: id = msg![env; label initWithFrame:frame];
    let clear: id = msg_class![env; UIColor clearColor];
    () = msg![env; label setBackgroundColor:clear];
    let text_color = color(env, text_color);
    () = msg![env; label setTextColor:text_color];
    let font: id = msg_class![env; UIFont boldSystemFontOfSize:font_size];
    () = msg![env; label setFont:font];
    () = msg![env; label setTextAlignment:alignment];
    let text = super::new_string(env, text);
    () = msg![env; label setText:text];
    release(env, text);
    () = msg![env; parent addSubview:label];
    release(env, label);
    label
}

fn bar_button(
    env: &mut Environment,
    view_controller: id,
    title: Option<&str>,
    action: &str,
    tint: Rgba,
) -> id {
    let action = env.objc.lookup_selector(action).unwrap();
    let item: id = msg_class![env; UIBarButtonItem alloc];
    let item: id = match title {
        Some(title) => {
            let title = super::new_string(env, title);
            let item: id = msg![env; item initWithTitle:title
                                                  style:(0 as NSInteger)
                                                 target:view_controller
                                                 action:action];
            release(env, title);
            item
        }
        None => msg![env; item initWithBarButtonSystemItem:UIBarButtonSystemItemDone
                                                    target:view_controller
                                                    action:action],
    };
    let tint = color(env, tint);
    () = msg![env; item setTintColor:tint];
    item
}

/// Build the screen in the app's own look as far as that can be had: one of
/// its pictures behind, a title in the colours of its headings, and a dark
/// panel with a light edge for the list, holding one message for now.
fn load_view(env: &mut Environment, view_controller: id, title: &str, message: &str) {
    let screen: id = msg_class![env; UIScreen mainScreen];
    let bounds: CGRect = msg![env; screen bounds];
    let width = bounds.size.width;

    let root: id = msg_class![env; UIView alloc];
    let root: id = msg![env; root initWithFrame:bounds];
    let fallback = color(env, FALLBACK_BACKGROUND);
    () = msg![env; root setBackgroundColor:fallback];

    let bundle: id = msg_class![env; NSBundle mainBundle];
    for &name in BACKGROUNDS {
        let name = get_static_str(env, name);
        let path: id = msg![env; bundle pathForResource:name ofType:nil];
        if path == nil {
            continue;
        }
        let image: id = msg_class![env; UIImage imageNamed:name];
        if image == nil {
            continue;
        }
        let picture: id = msg_class![env; UIImageView alloc];
        let picture: id = msg![env; picture initWithImage:image];
        () = msg![env; picture setFrame:bounds];
        () = msg![env; root addSubview:picture];
        release(env, picture);
        filled_view(env, root, bounds, BACKGROUND_SHADE, 0.0);
        break;
    }

    let bar_frame = CGRect {
        origin: CGPoint { x: 0.0, y: 0.0 },
        size: CGSize {
            width,
            height: BAR_HEIGHT,
        },
    };
    let bar: id = msg_class![env; UINavigationBar alloc];
    let bar: id = msg![env; bar initWithFrame:bar_frame];
    let clear: id = msg_class![env; UIColor clearColor];
    () = msg![env; bar setTintColor:clear];
    let item: id = msg_class![env; UINavigationItem alloc];
    let item: id = msg![env; item initWithTitle:nil];
    let done = bar_button(env, view_controller, None, "_touchHLE_done:", DONE_COLOR);
    () = msg![env; item setRightBarButtonItem:done];
    () = msg![env; bar pushNavigationItem:item animated:false];
    () = msg![env; root addSubview:bar];
    release(env, done);
    release(env, item);
    release(env, bar);

    let mut title_labels = [nil; 2];
    for (index, (offset, text_color)) in [(2.0, TITLE_SHADOW_COLOR), (0.0, TITLE_COLOR)]
        .into_iter()
        .enumerate()
    {
        let frame = CGRect {
            origin: CGPoint {
                x: 0.0,
                y: BAR_HEIGHT - 2.0 + offset,
            },
            size: CGSize {
                width,
                height: TITLE_HEIGHT,
            },
        };
        title_labels[index] = label(
            env,
            root,
            frame,
            UITextAlignmentCenter,
            "",
            text_color,
            TITLE_FONT_SIZE,
        );
    }

    let panel_top = BAR_HEIGHT + TITLE_HEIGHT + 6.0;
    let border_frame = CGRect {
        origin: CGPoint {
            x: PANEL_MARGIN,
            y: panel_top,
        },
        size: CGSize {
            width: width - 2.0 * PANEL_MARGIN,
            height: bounds.size.height - panel_top - PANEL_MARGIN,
        },
    };
    let border = filled_view(env, root, border_frame, PANEL_BORDER_COLOR, PANEL_RADIUS);
    let panel_frame = CGRect {
        origin: CGPoint {
            x: PANEL_BORDER,
            y: PANEL_BORDER,
        },
        size: CGSize {
            width: border_frame.size.width - 2.0 * PANEL_BORDER,
            height: border_frame.size.height - 2.0 * PANEL_BORDER,
        },
    };
    let panel = filled_view(
        env,
        border,
        panel_frame,
        PANEL_COLOR,
        PANEL_RADIUS - PANEL_BORDER,
    );

    let message_frame = CGRect {
        origin: CGPoint {
            x: PANEL_PADDING,
            y: 0.0,
        },
        size: CGSize {
            width: panel_frame.size.width - 2.0 * PANEL_PADDING,
            height: panel_frame.size.height,
        },
    };
    let message = label(
        env,
        panel,
        message_frame,
        UITextAlignmentCenter,
        message,
        TEXT_COLOR,
        FONT_SIZE,
    );
    () = msg![env; message setNumberOfLines:(0 as NSInteger)];

    let view_state = super::state(env)
        .view_controllers
        .entry(view_controller)
        .or_default();
    view_state.navigation_item = item;
    view_state.title_labels = title_labels;
    view_state.panel = panel;
    view_state.message = message;
    set_title(env, view_controller, title);

    () = msg![env; view_controller setView:root];
    release(env, root);
}

fn set_title(env: &mut Environment, view_controller: id, title: &str) {
    let title_labels = super::state(env)
        .view_controllers
        .get(&view_controller)
        .map_or([nil; 2], |state| state.title_labels);
    let title = super::new_string(env, &title.to_uppercase());
    for title_label in title_labels {
        () = msg![env; title_label setText:title];
    }
    release(env, title);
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
    let Some(category) = view_state.boards.get(view_state.board).cloned() else {
        show_entries(env, view_controller, Some((&[], None)));
        return;
    };
    let time_scope = view_state.time_scope;
    let panel = view_state.panel;
    set_title(env, view_controller, &board_title(&category));

    let bounds: CGRect = msg![env; panel bounds];
    let visible_rows = ((bounds.size.height - 2.0 * PANEL_PADDING) / ROW_HEIGHT) as u32;

    retain(env, view_controller);
    super::start(
        env,
        Request::Board {
            category,
            scope: scope(time_scope.unwrap_or(GKLeaderboardTimeScopeAllTime)),
            limit: visible_rows.max(1),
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
        let next = bar_button(
            env,
            view_controller,
            Some("Next"),
            "_touchHLE_next:",
            NEXT_COLOR,
        );
        () = msg![env; navigation_item setLeftBarButtonItem:next];
        release(env, next);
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
pub(super) fn show_entries(
    env: &mut Environment,
    view_controller: id,
    listing: Option<(&[Entry], Option<&Entry>)>,
) {
    let Some(state) = super::state(env).view_controllers.get_mut(&view_controller) else {
        return;
    };
    for row in std::mem::take(&mut state.rows) {
        () = msg![env; row removeFromSuperview];
    }
    let Some((entries, own)) = listing else {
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
    let panel = super::state(env)
        .view_controllers
        .get(&view_controller)
        .map_or(nil, |state| state.panel);
    let bounds: CGRect = msg![env; panel bounds];
    let visible_rows = ((bounds.size.height - 2.0 * PANEL_PADDING) / ROW_HEIGHT) as usize;
    // The last row is given to the player's own score when that is not
    // among the listed ones.
    let listed = entries.iter().take(visible_rows - own.iter().len());
    let mut rows = Vec::new();
    for (index, entry) in listed.chain(own).enumerate() {
        let is_own = Some(&entry.player_id) == local_player_id.as_ref();
        let y = PANEL_PADDING + index as CGFloat * ROW_HEIGHT;
        if is_own {
            let frame = CGRect {
                origin: CGPoint {
                    x: PANEL_PADDING / 2.0,
                    y: y + 1.0,
                },
                size: CGSize {
                    width: bounds.size.width - PANEL_PADDING,
                    height: ROW_HEIGHT - 2.0,
                },
            };
            rows.push(filled_view(env, panel, frame, OWN_ROW_COLOR, 6.0));
        }
        let name_x = PANEL_PADDING + RANK_WIDTH;
        let score_x = bounds.size.width - PANEL_PADDING - SCORE_WIDTH;
        let name_color = if is_own { TITLE_COLOR } else { TEXT_COLOR };
        let columns = [
            (
                PANEL_PADDING + 4.0,
                RANK_WIDTH - 4.0,
                UITextAlignmentLeft,
                if entry.rank > 0 {
                    entry.rank.to_string()
                } else {
                    "–".to_string()
                },
                TITLE_COLOR,
            ),
            (
                name_x,
                score_x - name_x,
                UITextAlignmentLeft,
                entry.name.clone(),
                name_color,
            ),
            (
                score_x,
                SCORE_WIDTH - 4.0,
                UITextAlignmentRight,
                entry.value.to_string(),
                name_color,
            ),
        ];
        for (x, width, alignment, text, text_color) in columns {
            let frame = CGRect {
                origin: CGPoint { x, y },
                size: CGSize {
                    width,
                    height: ROW_HEIGHT,
                },
            };
            rows.push(label(
                env, panel, frame, alignment, &text, text_color, FONT_SIZE,
            ));
        }
    }
    if let Some(state) = super::state(env).view_controllers.get_mut(&view_controller) {
        state.rows = rows;
    }
}

/// The name of an achievement: the last part of its identifier.
fn achievement_name(identifier: &str) -> &str {
    identifier.rsplit('.').next().unwrap_or(identifier)
}

/// Fill the achievements screen with what the server listed, or say that it
/// could not be reached.
pub(super) fn show_achievements(
    env: &mut Environment,
    view_controller: id,
    achievements: Option<Vec<Achievement>>,
) {
    let Some(state) = super::state(env).view_controllers.get_mut(&view_controller) else {
        return;
    };
    for row in std::mem::take(&mut state.rows) {
        () = msg![env; row removeFromSuperview];
    }
    let Some(mut achievements) = achievements else {
        set_message(
            env,
            view_controller,
            "The score server could not be reached.",
        );
        return;
    };
    if achievements.is_empty() {
        set_message(env, view_controller, "No achievements yet.");
        return;
    }
    set_message(env, view_controller, "");
    achievements.sort_by(|a, b| b.percent.cmp(&a.percent).then(a.time.total_cmp(&b.time)));

    let panel = super::state(env)
        .view_controllers
        .get(&view_controller)
        .map_or(nil, |state| state.panel);
    let bounds: CGRect = msg![env; panel bounds];
    let visible_rows = ((bounds.size.height - 2.0 * PANEL_PADDING) / ROW_HEIGHT) as usize;
    let mut rows = Vec::new();
    for (index, achievement) in achievements.iter().take(visible_rows).enumerate() {
        let y = PANEL_PADDING + index as CGFloat * ROW_HEIGHT;
        let done = achievement.percent >= 100;
        let progress_x = bounds.size.width - PANEL_PADDING - SCORE_WIDTH;
        let columns = [
            (
                PANEL_PADDING + 4.0,
                progress_x - PANEL_PADDING - 4.0,
                UITextAlignmentLeft,
                achievement_name(&achievement.identifier).to_string(),
                if done { TITLE_COLOR } else { TEXT_COLOR },
            ),
            (
                progress_x,
                SCORE_WIDTH - 4.0,
                UITextAlignmentRight,
                if done {
                    "Unlocked".to_string()
                } else {
                    format!("{}%", achievement.percent)
                },
                TEXT_COLOR,
            ),
        ];
        for (x, width, alignment, text, text_color) in columns {
            let frame = CGRect {
                origin: CGPoint { x, y },
                size: CGSize {
                    width,
                    height: ROW_HEIGHT,
                },
            };
            rows.push(label(
                env, panel, frame, alignment, &text, text_color, FONT_SIZE,
            ));
        }
    }
    if let Some(state) = super::state(env).view_controllers.get_mut(&view_controller) {
        state.rows = rows;
    }
}

pub(super) fn is_showing_over_window(env: &mut Environment) -> bool {
    super::state(env).dashboard != nil
}

/// Show the leaderboard screen, or with `achievements` the achievements
/// screen, over the app's window, for apps that have no view controller to
/// present it from. Its "Done" button takes it away.
pub(super) fn show_over_window(env: &mut Environment, achievements: bool) {
    let application: id = msg_class![env; UIApplication sharedApplication];
    let window: id = msg![env; application keyWindow];
    if window == nil {
        return;
    }
    let view_controller: id = if achievements {
        msg_class![env; GKAchievementViewController new]
    } else {
        msg_class![env; GKLeaderboardViewController new]
    };
    super::state(env).dashboard = view_controller;
    let view: id = msg![env; view_controller view];
    let bounds: CGRect = msg![env; window bounds];
    () = msg![env; view setFrame:bounds];
    () = msg![env; view_controller viewWillAppear:false];
    () = msg![env; window addSubview:view];
}

/// Take away a screen shown by [show_over_window]. Returns whether it was one.
fn close_over_window(env: &mut Environment, view_controller: id) -> bool {
    if super::state(env).dashboard != view_controller {
        return false;
    }
    let view: id = msg![env; view_controller view];
    () = msg![env; view removeFromSuperview];
    super::state(env).dashboard = nil;
    release(env, view_controller);
    super::openfeint::dashboard_closed(env);
    true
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
    if close_over_window(env, this) {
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
    load_view(env, this, "Achievements", "Loading…");
}

- (())viewWillAppear:(bool)_animated {
    if !super::is_authenticated(env) {
        show_achievements(env, this, None);
        return;
    }
    retain(env, this);
    super::start(env, Request::Achievements, Pending::ShowAchievements { view_controller: this });
}

- (())_touchHLE_done:(id)_sender {
    if close_over_window(env, this) {
        return;
    }
    let delegate = delegate(env, this);
    () = msg![env; delegate achievementViewControllerDidFinish:this];
}

@end

};
