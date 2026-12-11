/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Recording and replaying of touch and accelerometer input.
//!
//! Input is stamped with the number of frames the app has presented so far,
//! not with the time, so that a replay follows the app's own pace: loading a
//! level takes a different time on every run but the same number of frames.
//!
//! A recording is a text file. After the header line, each line is a frame
//! number followed by one of:
//!
//! ```text
//! down <finger> <x> <y> [<finger> <x> <y> …]
//! move <finger> <x> <y> […]
//! up <finger> <x> <y> […]
//! accel <x> <y> <z>
//! end
//! ```
//!
//! Co-ordinates are in the app's own points. Random numbers and the clock are
//! not recorded, so a replay repeats what the player did, not necessarily what
//! the game did in response.

use crate::window::{Coords, Event, FingerId};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::Path;

const HEADER: &str = "touchHLE input recording 1";

/// How long to keep running after the last recorded input when the recording
/// has no `end` line, as happens when the app is killed instead of quit.
const FRAMES_AFTER_LAST_INPUT: u64 = 300;

type Acceleration = (f32, f32, f32);

#[derive(Copy, Clone, Debug, PartialEq)]
enum TouchPhase {
    Down,
    Move,
    Up,
}
impl TouchPhase {
    fn name(self) -> &'static str {
        match self {
            TouchPhase::Down => "down",
            TouchPhase::Move => "move",
            TouchPhase::Up => "up",
        }
    }
}

fn finger_number(finger: FingerId) -> i64 {
    match finger {
        FingerId::Touch(number) => number.max(0),
        FingerId::Mouse => -1,
        FingerId::VirtualCursor => -2,
        FingerId::ButtonToTouch(_) => -3,
        FingerId::StickToTouch => -4,
        FingerId::DpadToTouch => -5,
    }
}

fn touch_event_parts(event: &Event) -> Option<(TouchPhase, &HashMap<FingerId, Coords>)> {
    match event {
        Event::TouchesDown(touches) => Some((TouchPhase::Down, touches)),
        Event::TouchesMove(touches) => Some((TouchPhase::Move, touches)),
        Event::TouchesUp(touches) => Some((TouchPhase::Up, touches)),
        _ => None,
    }
}

fn format_touch(frame: u64, phase: TouchPhase, touches: &HashMap<FingerId, Coords>) -> String {
    let mut touches: Vec<(i64, Coords)> = touches
        .iter()
        .map(|(&finger, &coords)| (finger_number(finger), coords))
        .collect();
    touches.sort_by_key(|&(finger, _)| finger);
    let mut line = format!("{} {}", frame, phase.name());
    for (finger, (x, y)) in touches {
        line.push_str(&format!(" {finger} {x:.1} {y:.1}"));
    }
    line
}

pub struct Recorder {
    file: std::fs::File,
    last_acceleration: Option<Acceleration>,
}
impl Recorder {
    pub fn create(path: &Path) -> std::io::Result<Recorder> {
        let mut file = std::fs::File::create(path)?;
        writeln!(file, "{HEADER}")?;
        Ok(Recorder {
            file,
            last_acceleration: None,
        })
    }

    fn write_line(&mut self, line: &str) {
        // Not buffered: the app may be killed at any moment.
        if let Err(e) = writeln!(self.file, "{line}") {
            log!("Warning: could not write to the input recording: {}", e);
        }
    }

    /// Record `event` if it is a touch event.
    pub fn event(&mut self, frame: u64, event: &Event) {
        if let Some((phase, touches)) = touch_event_parts(event) {
            self.write_line(&format_touch(frame, phase, touches));
        }
    }

    pub fn acceleration(&mut self, frame: u64, acceleration: Acceleration) {
        let (x, y, z) = acceleration;
        let changed = self
            .last_acceleration
            .is_none_or(|(last_x, last_y, last_z)| {
                (x - last_x).abs() > 0.002
                    || (y - last_y).abs() > 0.002
                    || (z - last_z).abs() > 0.002
            });
        if changed {
            self.last_acceleration = Some(acceleration);
            self.write_line(&format!("{frame} accel {x:.3} {y:.3} {z:.3}"));
        }
    }

    pub fn end(&mut self, frame: u64) {
        self.write_line(&format!("{frame} end"));
    }
}

pub struct Replayer {
    touches: VecDeque<(u64, TouchPhase, HashMap<FingerId, Coords>)>,
    accelerations: VecDeque<(u64, Acceleration)>,
    current_acceleration: Acceleration,
    end_frame: u64,
    frame_times: Vec<f32>,
    summary_taken: bool,
}
impl Replayer {
    pub fn parse(recording: &str) -> Result<Replayer, String> {
        let mut lines = recording.lines();
        if lines.next() != Some(HEADER) {
            return Err(format!("the first line is not {HEADER:?}"));
        }
        let mut touches = VecDeque::new();
        let mut accelerations = VecDeque::new();
        let mut last_frame = 0;
        let mut end_frame = None;
        for (index, line) in lines.enumerate() {
            let error = || format!("line {} is not understood: {:?}", index + 2, line);
            let mut words = line.split_whitespace();
            let Some(frame) = words.next() else {
                continue;
            };
            let frame: u64 = frame.parse().map_err(|_| error())?;
            last_frame = last_frame.max(frame);
            let numbers = |words: std::str::SplitWhitespace| -> Result<Vec<f32>, String> {
                words
                    .map(|word| word.parse().map_err(|_| error()))
                    .collect()
            };
            let phase = match words.next() {
                Some("down") => TouchPhase::Down,
                Some("move") => TouchPhase::Move,
                Some("up") => TouchPhase::Up,
                Some("accel") => {
                    let &[x, y, z] = numbers(words)?.as_slice() else {
                        return Err(error());
                    };
                    accelerations.push_back((frame, (x, y, z)));
                    continue;
                }
                Some("end") => {
                    end_frame = Some(frame);
                    continue;
                }
                _ => return Err(error()),
            };
            let numbers = numbers(words)?;
            if numbers.is_empty() || numbers.len() % 3 != 0 {
                return Err(error());
            }
            let fingers = numbers
                .chunks(3)
                .map(|touch| (FingerId::Touch(touch[0] as i64), (touch[1], touch[2])))
                .collect();
            touches.push_back((frame, phase, fingers));
        }
        Ok(Replayer {
            touches,
            accelerations,
            // A device lying flat, screen up.
            current_acceleration: (0.0, 0.0, -1.0),
            end_frame: end_frame.unwrap_or(last_frame + FRAMES_AFTER_LAST_INPUT),
            frame_times: Vec::new(),
            summary_taken: false,
        })
    }

    /// The next recorded touch event that is due at `frame`, if any.
    pub fn pop_event(&mut self, frame: u64) -> Option<Event> {
        if self.touches.front()?.0 > frame {
            return None;
        }
        let (_, phase, touches) = self.touches.pop_front().unwrap();
        Some(match phase {
            TouchPhase::Down => Event::TouchesDown(touches),
            TouchPhase::Move => Event::TouchesMove(touches),
            TouchPhase::Up => Event::TouchesUp(touches),
        })
    }

    pub fn acceleration(&mut self, frame: u64) -> Acceleration {
        while self
            .accelerations
            .front()
            .is_some_and(|&(due, _)| due <= frame)
        {
            self.current_acceleration = self.accelerations.pop_front().unwrap().1;
        }
        self.current_acceleration
    }

    pub fn frame_presented(&mut self, seconds_since_last_frame: f32) {
        self.frame_times.push(seconds_since_last_frame);
    }

    /// Whether [Replayer::take_summary] has reported the end of the replay.
    pub fn has_ended(&self) -> bool {
        self.summary_taken
    }

    /// Once the replay has reached its end, a one-line summary with frame
    /// times. Returns it only the first time.
    pub fn take_summary(&mut self, frame: u64) -> Option<String> {
        if self.summary_taken || frame < self.end_frame || !self.touches.is_empty() {
            return None;
        }
        self.summary_taken = true;
        let mut times = std::mem::take(&mut self.frame_times);
        times.sort_by(f32::total_cmp);
        let count = times.len().max(1);
        let total: f32 = times.iter().sum();
        let percentile = |p: usize| {
            times
                .get((count * p / 100).min(count - 1))
                .copied()
                .unwrap_or(0.0)
        };
        Some(format!(
            "Replay finished: {} frames in {:.1} s, frame time average {:.1} ms, 95th percentile {:.1} ms, longest {:.1} ms",
            frame,
            total,
            total / count as f32 * 1000.0,
            percentile(95) * 1000.0,
            times.last().copied().unwrap_or(0.0) * 1000.0,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_round_trip() {
        let down = Event::TouchesDown(HashMap::from([(FingerId::Touch(3), (160.0, 240.5))]));
        let (phase, touches) = touch_event_parts(&down).unwrap();
        let recording = [
            HEADER.to_string(),
            "5 accel 0.100 -0.900 -0.300".to_string(),
            format_touch(10, phase, touches),
            "12 up 3 161.0 240.0".to_string(),
            "40 end".to_string(),
        ]
        .join("\n");
        assert!(recording.contains("10 down 3 160.0 240.5"));

        let mut replayer = Replayer::parse(&recording).unwrap();
        assert_eq!(replayer.acceleration(0), (0.0, 0.0, -1.0));
        assert!(replayer.pop_event(9).is_none());
        assert_eq!(replayer.acceleration(9), (0.1, -0.9, -0.3));
        let Some(Event::TouchesDown(touches)) = replayer.pop_event(10) else {
            panic!();
        };
        assert_eq!(touches[&FingerId::Touch(3)], (160.0, 240.5));
        assert!(replayer.pop_event(11).is_none());
        assert!(replayer.take_summary(39).is_none());
        assert!(matches!(replayer.pop_event(12), Some(Event::TouchesUp(_))));
        replayer.frame_presented(0.016);
        replayer.frame_presented(0.020);
        let summary = replayer.take_summary(40).unwrap();
        assert!(
            summary.starts_with("Replay finished: 40 frames"),
            "{summary}"
        );
        assert!(replayer.take_summary(41).is_none());
    }

    #[test]
    fn test_parse_errors() {
        assert!(Replayer::parse("something else").is_err());
        assert!(Replayer::parse(&format!("{HEADER}\n3 down 1 2")).is_err());
        assert!(Replayer::parse(&format!("{HEADER}\nx end")).is_err());
        let replayer = Replayer::parse(&format!("{HEADER}\n7 up 0 1 2\n")).unwrap();
        assert_eq!(replayer.end_frame, 7 + FRAMES_AFTER_LAST_INPUT);
    }
}
