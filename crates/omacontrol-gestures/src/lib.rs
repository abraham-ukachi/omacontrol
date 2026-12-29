//! Multi-finger touch gestures for the desktop page's trackpad, recognized from the
//! raw Android motion events that Slint itself never exposes (Slint's touch areas
//! track a single pointer, and a second finger only reaches them as a synthetic
//! release and press of the first one).
//!
//! The vendored Slint backend (`vendor/i-slint-backend-android-activity`) forwards
//! every motion event here through [`observe`] before Slint dispatches it. Two
//! fingers dragged anywhere on the screen turn the host's wheel, like a laptop
//! trackpad's two-finger scroll; Slint's own trackpad clicks are swallowed while
//! more than one finger is down, so a scroll never clicks. Three fingers add the
//! laptop trackpad's multi-finger taps and swipes: a quick three-finger tap is a
//! middle click, and a horizontal three-finger swipe switches workspaces. Four and
//! five fingers extend the same recognizer to Omarchy's menu, apps launcher,
//! fullscreen, scratchpad, and minimize shortcuts.
//!
//! A gesture only counts when its first finger lands inside the page's gesture area
//! (the trackpad upright, the laptop's screen in fullscreen, see [`set_gate`]): two
//! fingers on the Controls sheet, the fullscreen rail or a button are theirs, and never
//! reach the laptop.

use std::sync::Mutex;
use std::time::Instant;

/// How the motion event moved. Values mirror Android's `AMOTION_EVENT_ACTION_*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchAction {
    /// The first finger went down.
    Down,
    /// The last finger lifted.
    Up,
    /// One or more fingers moved.
    Move,
    /// The whole gesture was cancelled.
    Cancel,
    /// A second (or later) finger went down.
    PointerDown,
    /// One of several fingers lifted (others remain).
    PointerUp,
    /// Anything else (hover, scroll wheels, ...) that carries no gesture.
    Other,
}

/// One recognized gesture, in the order the recognizer saw it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    /// More than one finger is down (`true`) or back to one or none (`false`).
    /// While active, the trackpad's single-finger clicks and drags are swallowed.
    PadActive(bool),
    /// Turn the host's wheel by whole ticks; positive scrolls down.
    Scroll(i32),
    /// A quick, unmoved three-finger tap: the host's middle mouse button.
    MiddleClick,
    /// A horizontal three-finger (or wider) swipe: `1` switches to the next
    /// workspace, `-1` to the previous one (the phone's content follows the fingers).
    Workspace(i32),
    /// A quick, unmoved four-finger tap: toggles the host's Omarchy menu.
    Menu,
    /// A four- or five-finger swipe up: toggles fullscreen on the focused window.
    Fullscreen,
    /// A four-finger swipe down: toggles the scratchpad workspace.
    Scratchpad,
    /// A quick, unmoved five-finger tap: toggles the host's Apps launcher.
    Apps,
    /// A five-finger swipe down: minimizes the focused window to the dock.
    Minimize,
}

/// Vertical logical pixels of two-finger travel per wheel tick. The scroll strip on
/// the trackpad's right edge uses the same pace, so both feel alike.
const TICK_PX: f32 = 24.0;

/// A three-finger touch shorter than this is a tap, not a swipe.
const TAP_MS: u128 = 250;
/// A tap's fingers may not travel further than this, in logical pixels.
const TAP_JITTER_PX: f32 = 10.0;
/// A horizontal three-finger travel past this many logical pixels is a swipe.
const SWIPE_PX: f32 = 60.0;
/// How much wider than tall a swipe's travel must be to count as horizontal.
const SWIPE_DOMINANCE: f32 = 1.5;

/// Where recognized gestures go; the app forwards them to the desktop session.
type Sink = Box<dyn Fn(Gesture) + Send>;
static SINK: Mutex<Option<Sink>> = Mutex::new(None);
/// Whether the desktop page is open; gestures mean nothing anywhere else.
static ENABLED: Mutex<bool> = Mutex::new(false);

/// Whether a point (logical pixels, window coordinates) lies in the gesture area.
type Gate = Box<dyn Fn(f32, f32) -> bool + Send>;
static GATE: Mutex<Option<Gate>> = Mutex::new(None);

/// The recognizer's own state.
#[derive(Default)]
struct Recognizer {
    /// The touch sequence began outside the gesture area: ignore it until every
    /// finger lifts.
    outside: bool,
    /// A two-finger gesture is being tracked.
    active: bool,
    /// The two pointers being tracked, by Android's pointer ids.
    ids: [Option<i32>; 2],
    /// The tracked pair's last midpoint, in logical pixels.
    last: (f32, f32),
    /// Vertical travel accumulated toward the next wheel tick.
    acc: f32,
    /// A three-, four-, or five-finger gesture in progress, while three or more
    /// fingers are down.
    three: Option<MultiGesture>,
}

/// The travel of three or more fingers, judged when they drop below three or all
/// lift: a quick, unmoved touch is a tap, a dominant horizontal or vertical travel
/// is a swipe, and `peak` (the highest finger count seen) picks the action.
#[derive(Default)]
struct MultiGesture {
    /// Highest finger count seen during this gesture (clamped at 5).
    peak: usize,
    /// When the third finger landed.
    since: Option<Instant>,
    /// Where the fingers' average sat when this state began, so a later finger
    /// joining or leaving does not fake travel.
    origin: (f32, f32),
    /// Horizontal and vertical travel of the fingers' average since `origin`.
    dx: f32,
    dy: f32,
}

impl MultiGesture {
    fn begin(pointers: &[(i32, f32, f32)]) -> Self {
        let count = pointers.len().clamp(3, 5);
        Self {
            peak: count,
            since: Some(Instant::now()),
            origin: average(&pointers[..count]),
            dx: 0.0,
            dy: 0.0,
        }
    }

    fn re_anchor(&mut self, pointers: &[(i32, f32, f32)]) {
        let count = pointers.len().min(5);
        self.peak = self.peak.max(count);
        self.origin = average(&pointers[..count]);
    }

    fn track(&mut self, pointers: &[(i32, f32, f32)]) {
        let count = pointers.len().min(5);
        self.peak = self.peak.max(count);
        let now = average(&pointers[..count]);
        self.dx += now.0 - self.origin.0;
        self.dy += now.1 - self.origin.1;
        self.origin = now;
    }

    /// Decides the gesture from `peak` finger count and travel.
    fn decide(self) -> Option<Gesture> {
        let elapsed = self.since.map(|s| s.elapsed().as_millis());
        if elapsed.is_some_and(|ms| ms <= TAP_MS)
            && self.dx.abs() < TAP_JITTER_PX
            && self.dy.abs() < TAP_JITTER_PX
        {
            return Some(match self.peak {
                0..=3 => Gesture::MiddleClick,
                4 => Gesture::Menu,
                _ => Gesture::Apps,
            });
        }
        if self.dx.abs() >= SWIPE_PX && self.dx.abs() > self.dy.abs() * SWIPE_DOMINANCE {
            return Some(Gesture::Workspace(if self.dx < 0.0 { 1 } else { -1 }));
        }
        if self.peak >= 4
            && self.dy.abs() >= SWIPE_PX
            && self.dy.abs() > self.dx.abs() * SWIPE_DOMINANCE
        {
            return Some(if self.dy < 0.0 {
                Gesture::Fullscreen
            } else if self.peak == 4 {
                Gesture::Scratchpad
            } else {
                Gesture::Minimize
            });
        }
        None
    }
}

fn midpoint(a: &(i32, f32, f32), b: &(i32, f32, f32)) -> (f32, f32) {
    ((a.1 + b.1) / 2.0, (a.2 + b.2) / 2.0)
}

fn average(pointers: &[(i32, f32, f32)]) -> (f32, f32) {
    let n = pointers.len() as f32;
    let (x, y) = pointers
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x + p.1, y + p.2));
    (x / n, y / n)
}

impl Recognizer {
    fn reset(&mut self) {
        self.active = false;
        self.ids = [None, None];
        self.acc = 0.0;
        self.three = None;
    }

    fn start(&mut self, pointers: &[(i32, f32, f32)]) -> Gesture {
        let (Some(a), Some(b)) = (pointers.first(), pointers.get(1)) else {
            return Gesture::PadActive(false);
        };
        self.active = true;
        self.ids = [Some(a.0), Some(b.0)];
        self.last = midpoint(a, b);
        self.acc = 0.0;
        Gesture::PadActive(true)
    }

    /// Tracks the two fingers through a move, turning their midpoint's vertical
    /// travel into wheel ticks. When one of the tracked fingers is missing (it
    /// lifted within the same batch), the gesture simply ends.
    fn track(&mut self, pointers: &[(i32, f32, f32)]) -> Option<Gesture> {
        let a = pointers.iter().find(|p| Some(p.0) == self.ids[0]);
        let b = pointers.iter().find(|p| Some(p.0) == self.ids[1]);
        let (Some(a), Some(b)) = (a, b) else {
            self.reset();
            return Some(Gesture::PadActive(false));
        };
        let mid = midpoint(a, b);
        self.acc += mid.1 - self.last.1;
        self.last = mid;
        let mut ticks = 0i32;
        while self.acc >= TICK_PX {
            ticks += 1;
            self.acc -= TICK_PX;
        }
        while self.acc <= -TICK_PX {
            ticks -= 1;
            self.acc += TICK_PX;
        }
        (ticks != 0).then_some(Gesture::Scroll(ticks))
    }

    /// A finger lifted while others remain: keep tracking two of the remaining
    /// fingers of a three-finger gesture, otherwise end it.
    fn lifted(&mut self, pointers: &[(i32, f32, f32)], lifted_index: usize) -> Option<Gesture> {
        // Android reports the lifting pointer within `pointers` still, so the
        // fingers that remain are one less than the event carries.
        if pointers.len() > 2 {
            let remaining: Vec<_> = pointers
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != lifted_index)
                .map(|(_, p)| *p)
                .collect();
            // Re-anchor the tracked pair without a new PadActive: the pad is still
            // swallowed while two or more fingers remain down.
            self.ids = [Some(remaining[0].0), Some(remaining[1].0)];
            self.last = midpoint(&remaining[0], &remaining[1]);
            return None;
        }
        self.reset();
        Some(Gesture::PadActive(false))
    }
}

static RECOGNIZER: Mutex<Option<Recognizer>> = Mutex::new(None);

/// Where the recognized gestures go. Without a sink (or while the desktop page is
/// closed) nothing is recognized and nothing is emitted.
pub fn set_sink(sink: impl Fn(Gesture) + Send + 'static) {
    *SINK.lock().unwrap() = Some(Box::new(sink));
}

/// Where gestures may start: `gate(x, y)` says whether a first finger landing at
/// (x, y), in the window's logical pixels, starts a gesture. Without a gate every
/// touch may. Called on the UI thread, before Slint sees the touch.
pub fn set_gate(gate: impl Fn(f32, f32) -> bool + Send + 'static) {
    *GATE.lock().unwrap() = Some(Box::new(gate));
}

/// Whether a touch sequence whose first finger lands at (x, y) may make gestures.
fn starts_inside(x: f32, y: f32) -> bool {
    GATE.lock().unwrap().as_ref().is_none_or(|gate| gate(x, y))
}

/// Turns recognizing on while the desktop page is open, off otherwise.
pub fn set_enabled(on: bool) {
    *ENABLED.lock().unwrap() = on;
    if !on {
        *RECOGNIZER.lock().unwrap() = None;
    }
}

/// Feeds one motion event's pointers (Android pointer id, logical x, logical y)
/// into the recognizer, with the index of the pointer the action is about (the
/// one that went down or lifted). Called by the vendored Slint backend before
/// Slint itself dispatches the event.
pub fn observe(
    action: TouchAction,
    pointer_index: usize,
    pointers: &[(i32, f32, f32)],
) {
    let binding = SINK.lock().unwrap();
    let sink = binding.as_ref().map(|s| s as &dyn Fn(Gesture));
    let Some(sink) = sink else { return };
    if !*ENABLED.lock().unwrap() {
        return;
    }
    let mut recognizer = RECOGNIZER.lock().unwrap();
    let recognizer = recognizer.get_or_insert_with(Recognizer::default);
    // The first finger decides for the whole sequence: a touch that starts on the
    // sheet, the rail or a button never turns into a gesture, whichever fingers join.
    if action == TouchAction::Down {
        recognizer.reset();
        recognizer.outside = pointers
            .first()
            .is_some_and(|p| !starts_inside(p.1, p.2));
        return;
    }
    if recognizer.outside {
        if matches!(action, TouchAction::Up | TouchAction::Cancel) {
            recognizer.outside = false;
        }
        return;
    }
    let gestures = match action {
        TouchAction::Down => Vec::new(),
        TouchAction::PointerDown => {
            if recognizer.active {
                // A third (or later) finger joins: stay on the tracked pair, and
                // open or re-anchor the multi-finger gesture.
                if pointers.len() >= 3 {
                    match recognizer.three.as_mut() {
                        Some(three) => three.re_anchor(pointers),
                        None => recognizer.three = Some(MultiGesture::begin(pointers)),
                    }
                }
                Vec::new()
            } else if pointers.len() >= 2 {
                vec![recognizer.start(pointers)]
            } else {
                Vec::new()
            }
        }
        TouchAction::Move if recognizer.active => {
            if pointers.len() >= 3 {
                if let Some(three) = recognizer.three.as_mut() {
                    three.track(pointers);
                }
            }
            // Keep two-finger scroll active for three resting fingers, but suppress
            // scroll ticks once four or five fingers are down for a window action.
            if recognizer.three.as_ref().is_some_and(|g| g.peak >= 4) {
                Vec::new()
            } else {
                recognizer.track(pointers).into_iter().collect()
            }
        }
        TouchAction::PointerUp if recognizer.active => {
            let mut gestures = recognizer
                .lifted(pointers, pointer_index)
                .into_iter()
                .collect::<Vec<_>>();
            // The fingers that stay down after the lifting one leaves; Android
            // still reports the lifted pointer within `pointers`.
            let remaining: Vec<_> = pointers
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != pointer_index)
                .map(|(_, p)| *p)
                .collect();
            match recognizer.three.take() {
                Some(three) if remaining.len() >= 3 => {
                    recognizer.three = Some(three);
                    recognizer.three.as_mut().unwrap().re_anchor(&remaining);
                }
                Some(three) => {
                    if let Some(gesture) = three.decide() {
                        gestures.push(gesture);
                    }
                }
                None => {}
            }
            gestures
        }
        TouchAction::Up | TouchAction::Cancel => {
            let decision = recognizer.three.take().and_then(MultiGesture::decide);
            let was_active = recognizer.active;
            recognizer.reset();
            let mut gestures = decision.into_iter().collect::<Vec<_>>();
            gestures.extend(was_active.then_some(Gesture::PadActive(false)));
            gestures
        }
        _ => Vec::new(),
    };
    for gesture in gestures {
        sink(gesture);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// The recognizer's state is global, so the tests take turns on it.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    /// The pointer list the events carry: (id, x, y) in logical pixels.
    fn point(id: i32, x: f32, y: f32) -> (i32, f32, f32) {
        (id, x, y)
    }

    /// One fed event: the action, the action's pointer index, and the pointers.
    type Event = (TouchAction, usize, Vec<(i32, f32, f32)>);

    fn drive_with_gate(events: &[Event], gate: Option<impl Fn(f32, f32) -> bool + Send + 'static>) -> Vec<Gesture> {
        let _guard = TEST_LOCK.lock().unwrap();
        *GATE.lock().unwrap() = gate.map(|g| Box::new(g) as Gate);
        let (tx, rx) = mpsc::channel();
        set_sink(move |g| tx.send(g).unwrap());
        set_enabled(true);
        for (action, pointer_index, pointers) in events {
            observe(*action, *pointer_index, pointers);
        }
        set_enabled(false);
        set_sink(|_| {});
        *GATE.lock().unwrap() = None;
        rx.try_iter().collect()
    }

    fn drive(events: &[Event]) -> Vec<Gesture> {
        drive_with_gate(events, None::<fn(f32, f32) -> bool>)
    }

    #[test]
    fn two_finger_drag_scrolls_down_then_up() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 100.0, 200.0)]),
            (TouchAction::Move, 0, vec![point(1, 101.0, 205.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 100.0, 200.0), point(2, 140.0, 200.0)]),
            (TouchAction::Move, 0, vec![point(1, 100.0, 212.0), point(2, 140.0, 212.0)]),
            (TouchAction::Move, 0, vec![point(1, 100.0, 236.0), point(2, 140.0, 236.0)]),
            (TouchAction::Move, 0, vec![point(1, 100.0, 248.0), point(2, 140.0, 248.0)]),
            (TouchAction::Move, 0, vec![point(1, 100.0, 224.0), point(2, 140.0, 224.0)]),
            (TouchAction::Up, 0, vec![point(1, 100.0, 224.0), point(2, 140.0, 224.0)]),
        ]);
        assert_eq!(
            gestures,
            vec![
                Gesture::PadActive(true),
                Gesture::Scroll(1),  // 12px of the 24px tick
                Gesture::Scroll(1),  // +24px more
                Gesture::Scroll(-1), // 24px back up
                Gesture::PadActive(false),
            ]
        );
    }

    #[test]
    fn a_single_finger_never_gestures() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 50.0, 50.0)]),
            (TouchAction::Move, 0, vec![point(1, 50.0, 400.0)]),
            (TouchAction::Up, 0, vec![point(1, 50.0, 400.0)]),
        ]);
        assert_eq!(gestures, vec![]);
    }

    #[test]
    fn ending_a_scroll_deactivates_the_pad() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 0.0, 0.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 0.0, 0.0), point(2, 30.0, 0.0)]),
            (TouchAction::PointerUp, 1, vec![point(1, 0.0, 0.0), point(2, 30.0, 0.0)]),
            (TouchAction::Up, 0, vec![point(1, 0.0, 0.0)]),
        ]);
        assert_eq!(gestures, vec![Gesture::PadActive(true), Gesture::PadActive(false)]);
    }

    #[test]
    fn a_third_finger_keeps_the_tracked_pair() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 0.0, 0.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 0.0, 0.0), point(2, 30.0, 0.0)]),
            (TouchAction::PointerDown, 2, vec![point(1, 0.0, 0.0), point(2, 30.0, 0.0), point(3, 60.0, 0.0)]),
            (TouchAction::Move, 0, vec![point(1, 0.0, 30.0), point(2, 30.0, 30.0), point(3, 60.0, 30.0)]),
            (TouchAction::PointerUp, 2, vec![point(1, 0.0, 30.0), point(2, 30.0, 30.0), point(3, 60.0, 30.0)]),
            (TouchAction::Up, 0, vec![point(1, 0.0, 30.0), point(2, 30.0, 30.0)]),
        ]);
        // The tracked pair (1, 2) scrolls even with a third finger resting, the pair
        // survives finger 3 lifting (re-anchored, no new PadActive), and the last
        // lift reactivates the pad.
        assert_eq!(
            gestures,
            vec![Gesture::PadActive(true), Gesture::Scroll(1), Gesture::PadActive(false)]
        );
    }

    #[test]
    fn a_second_scroll_can_start_after_the_first_ends() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 0.0, 0.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 0.0, 0.0), point(2, 30.0, 0.0)]),
            (TouchAction::Move, 0, vec![point(1, 0.0, 30.0), point(2, 30.0, 30.0)]),
            (TouchAction::PointerUp, 1, vec![point(1, 0.0, 30.0), point(2, 30.0, 30.0)]),
            (TouchAction::Up, 0, vec![point(1, 0.0, 30.0)]),
            // A fresh two-finger gesture right after: the recognizer starts over.
            (TouchAction::Down, 0, vec![point(4, 0.0, 0.0)]),
            (TouchAction::PointerDown, 1, vec![point(4, 0.0, 0.0), point(5, 30.0, 0.0)]),
            (TouchAction::Move, 0, vec![point(4, 0.0, 24.0), point(5, 30.0, 24.0)]),
            (TouchAction::Up, 0, vec![point(4, 0.0, 24.0), point(5, 30.0, 24.0)]),
        ]);
        assert_eq!(
            gestures,
            vec![
                Gesture::PadActive(true),
                Gesture::Scroll(1),
                Gesture::PadActive(false),
                Gesture::PadActive(true),
                Gesture::Scroll(1),
                Gesture::PadActive(false),
            ]
        );
    }

    #[test]
    fn a_three_finger_tap_is_a_middle_click() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 100.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0)]),
            (
                TouchAction::PointerDown,
                2,
                vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0)],
            ),
            // Fingers settle with a sub-jitter wobble, then all lift together.
            (
                TouchAction::Move,
                0,
                vec![point(1, 101.0, 201.0), point(2, 131.0, 199.0), point(3, 159.0, 201.0)],
            ),
            (
                TouchAction::Up,
                0,
                vec![point(1, 101.0, 201.0), point(2, 131.0, 199.0), point(3, 159.0, 201.0)],
            ),
        ]);
        assert_eq!(
            gestures,
            vec![Gesture::PadActive(true), Gesture::MiddleClick, Gesture::PadActive(false)]
        );
    }

    #[test]
    fn a_three_finger_swipe_left_switches_to_the_next_workspace() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 100.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0)]),
            (
                TouchAction::PointerDown,
                2,
                vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0)],
            ),
            (TouchAction::Move, 0, vec![point(1, 80.0, 200.0), point(2, 110.0, 200.0), point(3, 140.0, 200.0)]),
            (TouchAction::Move, 0, vec![point(1, 40.0, 202.0), point(2, 70.0, 202.0), point(3, 100.0, 202.0)]),
            (TouchAction::Move, 0, vec![point(1, 20.0, 200.0), point(2, 50.0, 200.0), point(3, 80.0, 200.0)]),
            // One finger lifts first; the swipe is judged there.
            (
                TouchAction::PointerUp,
                2,
                vec![point(1, 20.0, 200.0), point(2, 50.0, 200.0), point(3, 80.0, 200.0)],
            ),
            (TouchAction::Up, 0, vec![point(1, 20.0, 200.0), point(2, 50.0, 200.0)]),
        ]);
        assert_eq!(
            gestures,
            vec![Gesture::PadActive(true), Gesture::Workspace(1), Gesture::PadActive(false)]
        );
    }

    #[test]
    fn a_three_finger_swipe_right_switches_to_the_previous_workspace() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 100.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0)]),
            (
                TouchAction::PointerDown,
                2,
                vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0)],
            ),
            (TouchAction::Move, 0, vec![point(1, 150.0, 200.0), point(2, 180.0, 200.0), point(3, 210.0, 200.0)]),
            (TouchAction::Move, 0, vec![point(1, 190.0, 200.0), point(2, 220.0, 200.0), point(3, 250.0, 200.0)]),
            (
                TouchAction::Up,
                0,
                vec![point(1, 190.0, 200.0), point(2, 220.0, 200.0), point(3, 250.0, 200.0)],
            ),
        ]);
        assert_eq!(
            gestures,
            vec![Gesture::PadActive(true), Gesture::Workspace(-1), Gesture::PadActive(false)]
        );
    }

    #[test]
    fn a_small_horizontal_drift_is_no_swipe_and_no_tap() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 100.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0)]),
            (
                TouchAction::PointerDown,
                2,
                vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0)],
            ),
            (TouchAction::Move, 0, vec![point(1, 120.0, 205.0), point(2, 150.0, 205.0), point(3, 180.0, 205.0)]),
            (
                TouchAction::Up,
                0,
                vec![point(1, 120.0, 205.0), point(2, 150.0, 205.0), point(3, 180.0, 205.0)],
            ),
        ]);
        assert_eq!(gestures, vec![Gesture::PadActive(true), Gesture::PadActive(false)]);
    }

    #[test]
    fn a_fourth_finger_keeps_the_three_finger_gesture_alive() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 100.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0)]),
            (
                TouchAction::PointerDown,
                2,
                vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0)],
            ),
            (
                TouchAction::PointerDown,
                3,
                vec![
                    point(1, 100.0, 200.0),
                    point(2, 130.0, 200.0),
                    point(3, 160.0, 200.0),
                    point(4, 190.0, 200.0),
                ],
            ),
            // A mostly horizontal travel past the swipe threshold.
            (
                TouchAction::Move,
                0,
                vec![
                    point(1, 10.0, 200.0),
                    point(2, 40.0, 200.0),
                    point(3, 70.0, 200.0),
                    point(4, 100.0, 200.0),
                ],
            ),
            (
                TouchAction::PointerUp,
                3,
                vec![
                    point(1, 10.0, 200.0),
                    point(2, 40.0, 200.0),
                    point(3, 70.0, 200.0),
                    point(4, 100.0, 200.0),
                ],
            ),
            (TouchAction::Up, 0, vec![point(1, 10.0, 200.0), point(2, 40.0, 200.0), point(3, 70.0, 200.0)]),
        ]);
        // The swipe fires once, when the count drops back below three.
        assert_eq!(
            gestures,
            vec![Gesture::PadActive(true), Gesture::Workspace(1), Gesture::PadActive(false)]
        );
    }

    #[test]
    fn a_four_finger_tap_opens_the_menu() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 100.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0)]),
            (TouchAction::PointerDown, 2, vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0)]),
            (
                TouchAction::PointerDown,
                3,
                vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0), point(4, 190.0, 200.0)],
            ),
            (
                TouchAction::Up,
                0,
                vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0), point(4, 190.0, 200.0)],
            ),
        ]);
        assert_eq!(gestures, vec![Gesture::PadActive(true), Gesture::Menu, Gesture::PadActive(false)]);
    }

    #[test]
    fn a_four_finger_swipe_up_toggles_fullscreen_without_scrolling() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 100.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0)]),
            (TouchAction::PointerDown, 2, vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0)]),
            (
                TouchAction::PointerDown,
                3,
                vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0), point(4, 190.0, 200.0)],
            ),
            (
                TouchAction::Move,
                0,
                vec![point(1, 100.0, 120.0), point(2, 130.0, 120.0), point(3, 160.0, 120.0), point(4, 190.0, 120.0)],
            ),
            (
                TouchAction::Up,
                0,
                vec![point(1, 100.0, 120.0), point(2, 130.0, 120.0), point(3, 160.0, 120.0), point(4, 190.0, 120.0)],
            ),
        ]);
        assert_eq!(gestures, vec![Gesture::PadActive(true), Gesture::Fullscreen, Gesture::PadActive(false)]);
    }

    #[test]
    fn a_four_finger_swipe_down_toggles_scratchpad_without_scrolling() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 100.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0)]),
            (TouchAction::PointerDown, 2, vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0)]),
            (
                TouchAction::PointerDown,
                3,
                vec![point(1, 100.0, 200.0), point(2, 130.0, 200.0), point(3, 160.0, 200.0), point(4, 190.0, 200.0)],
            ),
            (
                TouchAction::Move,
                0,
                vec![point(1, 100.0, 280.0), point(2, 130.0, 280.0), point(3, 160.0, 280.0), point(4, 190.0, 280.0)],
            ),
            (
                TouchAction::Up,
                0,
                vec![point(1, 100.0, 280.0), point(2, 130.0, 280.0), point(3, 160.0, 280.0), point(4, 190.0, 280.0)],
            ),
        ]);
        assert_eq!(gestures, vec![Gesture::PadActive(true), Gesture::Scratchpad, Gesture::PadActive(false)]);
    }

    #[test]
    fn a_five_finger_tap_opens_apps() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 80.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 80.0, 200.0), point(2, 110.0, 200.0)]),
            (TouchAction::PointerDown, 2, vec![point(1, 80.0, 200.0), point(2, 110.0, 200.0), point(3, 140.0, 200.0)]),
            (
                TouchAction::PointerDown,
                3,
                vec![point(1, 80.0, 200.0), point(2, 110.0, 200.0), point(3, 140.0, 200.0), point(4, 170.0, 200.0)],
            ),
            (
                TouchAction::PointerDown,
                4,
                vec![
                    point(1, 80.0, 200.0),
                    point(2, 110.0, 200.0),
                    point(3, 140.0, 200.0),
                    point(4, 170.0, 200.0),
                    point(5, 200.0, 200.0),
                ],
            ),
            (
                TouchAction::Up,
                0,
                vec![
                    point(1, 80.0, 200.0),
                    point(2, 110.0, 200.0),
                    point(3, 140.0, 200.0),
                    point(4, 170.0, 200.0),
                    point(5, 200.0, 200.0),
                ],
            ),
        ]);
        assert_eq!(gestures, vec![Gesture::PadActive(true), Gesture::Apps, Gesture::PadActive(false)]);
    }

    #[test]
    fn a_five_finger_swipe_down_minimizes_the_window() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 80.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 80.0, 200.0), point(2, 110.0, 200.0)]),
            (TouchAction::PointerDown, 2, vec![point(1, 80.0, 200.0), point(2, 110.0, 200.0), point(3, 140.0, 200.0)]),
            (
                TouchAction::PointerDown,
                3,
                vec![point(1, 80.0, 200.0), point(2, 110.0, 200.0), point(3, 140.0, 200.0), point(4, 170.0, 200.0)],
            ),
            (
                TouchAction::PointerDown,
                4,
                vec![
                    point(1, 80.0, 200.0),
                    point(2, 110.0, 200.0),
                    point(3, 140.0, 200.0),
                    point(4, 170.0, 200.0),
                    point(5, 200.0, 200.0),
                ],
            ),
            (
                TouchAction::Move,
                0,
                vec![
                    point(1, 80.0, 280.0),
                    point(2, 110.0, 280.0),
                    point(3, 140.0, 280.0),
                    point(4, 170.0, 280.0),
                    point(5, 200.0, 280.0),
                ],
            ),
            (
                TouchAction::Up,
                0,
                vec![
                    point(1, 80.0, 280.0),
                    point(2, 110.0, 280.0),
                    point(3, 140.0, 280.0),
                    point(4, 170.0, 280.0),
                    point(5, 200.0, 280.0),
                ],
            ),
        ]);
        assert_eq!(gestures, vec![Gesture::PadActive(true), Gesture::Minimize, Gesture::PadActive(false)]);
    }

    #[test]
    fn cancellation_deactivates_the_pad() {
        let gestures = drive(&[
            (TouchAction::Down, 0, vec![point(1, 0.0, 0.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 0.0, 0.0), point(2, 30.0, 0.0)]),
            (TouchAction::Cancel, 0, vec![]),
        ]);
        assert_eq!(gestures, vec![Gesture::PadActive(true), Gesture::PadActive(false)]);
    }

    #[test]
    fn disabled_recognizer_sees_nothing() {
        let _guard = TEST_LOCK.lock().unwrap();
        let (tx, rx) = mpsc::channel();
        set_sink(move |g| tx.send(g).unwrap());
        set_enabled(false);
        observe(TouchAction::PointerDown, 1, &[point(1, 0.0, 0.0), point(2, 30.0, 0.0)]);
        observe(TouchAction::Move, 0, &[point(1, 0.0, 100.0), point(2, 30.0, 100.0)]);
        set_enabled(false);
        set_sink(|_| {});
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), Vec::<Gesture>::new());
    }

    /// `drive` with a gate: only touches starting in the box x 0..200, y 100..400
    /// (the trackpad) may make gestures.
    fn drive_gated(events: &[Event]) -> Vec<Gesture> {
        drive_with_gate(
            events,
            Some(|x, y| (0.0..200.0).contains(&x) && (100.0..400.0).contains(&y)),
        )
    }

    #[test]
    fn two_fingers_starting_on_the_sheet_never_scroll_the_laptop() {
        // The first finger lands on the Controls sheet (below the pad), the second
        // joins on the pad: the whole sequence is the sheet's.
        let gestures = drive_gated(&[
            (TouchAction::Down, 0, vec![point(1, 100.0, 500.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 100.0, 500.0), point(2, 140.0, 300.0)]),
            (TouchAction::Move, 0, vec![point(1, 100.0, 560.0), point(2, 140.0, 360.0)]),
            (TouchAction::Move, 0, vec![point(1, 100.0, 620.0), point(2, 140.0, 420.0)]),
            (TouchAction::Up, 0, vec![point(1, 100.0, 620.0), point(2, 140.0, 420.0)]),
        ]);
        assert_eq!(gestures, Vec::<Gesture>::new());
    }

    #[test]
    fn a_three_finger_swipe_on_the_rail_is_ignored_and_the_next_pad_touch_works() {
        let gestures = drive_gated(&[
            // On the rail (right of the area): a three-finger swipe.
            (TouchAction::Down, 0, vec![point(1, 300.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 300.0, 200.0), point(2, 330.0, 200.0)]),
            (
                TouchAction::PointerDown,
                2,
                vec![point(1, 300.0, 200.0), point(2, 330.0, 200.0), point(3, 360.0, 200.0)],
            ),
            (
                TouchAction::Move,
                0,
                vec![point(1, 200.0, 200.0), point(2, 230.0, 200.0), point(3, 260.0, 200.0)],
            ),
            (TouchAction::Up, 0, vec![point(1, 200.0, 200.0)]),
            // Then two fingers on the pad: they scroll as usual.
            (TouchAction::Down, 0, vec![point(1, 50.0, 200.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 50.0, 200.0), point(2, 90.0, 200.0)]),
            (TouchAction::Move, 0, vec![point(1, 50.0, 224.0), point(2, 90.0, 224.0)]),
            (TouchAction::Up, 0, vec![point(1, 50.0, 224.0), point(2, 90.0, 224.0)]),
        ]);
        assert_eq!(
            gestures,
            vec![Gesture::PadActive(true), Gesture::Scroll(1), Gesture::PadActive(false)]
        );
    }

    #[test]
    fn a_cancelled_outside_touch_clears_for_the_next_one() {
        let gestures = drive_gated(&[
            (TouchAction::Down, 0, vec![point(1, 500.0, 50.0)]),
            (TouchAction::Cancel, 0, vec![]),
            (TouchAction::Down, 0, vec![point(1, 20.0, 150.0)]),
            (TouchAction::PointerDown, 1, vec![point(1, 20.0, 150.0), point(2, 60.0, 150.0)]),
            (TouchAction::Cancel, 0, vec![]),
        ]);
        assert_eq!(gestures, vec![Gesture::PadActive(true), Gesture::PadActive(false)]);
    }
}
