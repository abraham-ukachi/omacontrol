// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0

//! The OmaControl multi-touch hook: every motion event's pointers go to the app's
//! gesture recognizer (`omacontrol-gestures`) before Slint dispatches the event,
//! because Slint's touch areas track a single pointer and never see two fingers.

use super::androidwindowadapter::pointer_logical_position;
use android_activity::input::{MotionAction, MotionEvent};
use i_slint_core::api::PhysicalPosition;
use omacontrol_gestures::TouchAction;
use std::cell::Cell;
use std::rc::Rc;

/// Feeds one motion event to the recognizer: the pointers as
/// (Android pointer id, logical x, logical y).
pub(crate) fn observe(
    motion_event: &MotionEvent,
    offset: &Cell<PhysicalPosition>,
    scale: f32,
) {
    let offset = offset.get();
    let pointers: Vec<(i32, f32, f32)> = motion_event
        .pointers()
        .map(|p| {
            let position = pointer_logical_position(p.x(), p.y(), offset, scale);
            (p.pointer_id(), position.x, position.y)
        })
        .collect();
    omacontrol_gestures::observe(
        touch_action(motion_event.action()),
        motion_event.pointer_index(),
        &pointers,
    );
}

fn touch_action(action: MotionAction) -> TouchAction {
    match action {
        MotionAction::Down => TouchAction::Down,
        MotionAction::Up => TouchAction::Up,
        MotionAction::Move => TouchAction::Move,
        MotionAction::Cancel => TouchAction::Cancel,
        MotionAction::PointerDown => TouchAction::PointerDown,
        MotionAction::PointerUp => TouchAction::PointerUp,
        _ => TouchAction::Other,
    }
}
