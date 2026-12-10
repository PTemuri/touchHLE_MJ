/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use crate::frameworks::core_graphics::{CGFloat, CGRect};
use crate::frameworks::foundation::NSInteger;
use crate::objc::{id, msg, nil, objc_classes, todo_objc_setter, ClassExports};

type UITableViewStyle = NSInteger;
type UITableViewCellStyle = NSInteger;

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation UITableView: UIScrollView

- (id)initWithFrame:(CGRect)frame style:(UITableViewStyle)_style {
    msg![env; this initWithFrame:frame]
}

- (id)dataSource {
    nil
}
- (())setDataSource:(id)_data_source {}

- (())setRowHeight:(CGFloat)height {
    todo_objc_setter!(this, height);
}
- (())setSeparatorStyle:(NSInteger)style {
    todo_objc_setter!(this, style);
}
- (())setSeparatorColor:(id)color {
    todo_objc_setter!(this, color);
}
- (())setAllowsSelection:(bool)allows {
    todo_objc_setter!(this, allows);
}
- (())setTableHeaderView:(id)view {
    todo_objc_setter!(this, view);
}
- (())setTableFooterView:(id)view {
    todo_objc_setter!(this, view);
}

- (())reloadData {
    log!("TODO: [(UITableView*){:?} reloadData]", this);
}

@end

@implementation UITableViewCell: UIView

- (id)initWithStyle:(UITableViewCellStyle)_style reuseIdentifier:(id)_reuse_identifier {
    msg![env; this init]
}

@end

};
