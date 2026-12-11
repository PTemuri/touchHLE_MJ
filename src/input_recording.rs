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
//! Within a frame, input is further stamped with the number of times the app
//! had asked for input (events or the accelerometer) since the frame began, so
//! that a replay delivers each input at exactly the point where it was
//! recorded.
//!
//! A recording is a text file. After the header line comes a `clock` line with
//! the time, in seconds since the Unix epoch, that the app's clock started at
//! (see [crate::clock]). Each following line is a stamp `<frame>:<query>`
//! followed by one of:
//!
//! ```text
//! down <finger> <x> <y> [<finger> <x> <y> …]
//! move <finger> <x> <y> […]
//! up <finger> <x> <y> […]
//! accel <x> <y> <z>
//! end
//! ```
//!
//! Co-ordinates are in the app's own points. Version 1 recordings have no
//! `clock` line and plain frame numbers as stamps.

use crate::window::{Coords, Event, FingerId};
use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

const HEADER: &str = "touchHLE input recording 2";
const HEADER_VERSION_1: &str = "touchHLE input recording 1";

/// Where the clock starts when a recording does not say: 2025-01-01 00:00 UTC.
const DEFAULT_CLOCK_START: Duration = Duration::from_secs(1_735_689_600);

/// A frame number and the number of input queries made since that frame
/// began. Comparison orders stamps in time.
pub type Stamp = (u64, u64);

fn format_stamp((frame, query): Stamp) -> String {
    format!("{frame}:{query}")
}

fn parse_stamp(word: &str) -> Option<Stamp> {
    match word.split_once(':') {
        Some((frame, query)) => Some((frame.parse().ok()?, query.parse().ok()?)),
        None => Some((word.parse().ok()?, 0)),
    }
}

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

fn format_touch(stamp: Stamp, phase: TouchPhase, touches: &HashMap<FingerId, Coords>) -> String {
    let mut touches: Vec<(i64, Coords)> = touches
        .iter()
        .map(|(&finger, &coords)| (finger_number(finger), coords))
        .collect();
    touches.sort_by_key(|&(finger, _)| finger);
    let mut line = format!("{} {}", format_stamp(stamp), phase.name());
    for (finger, (x, y)) in touches {
        line.push_str(&format!(" {finger} {x:.1} {y:.1}"));
    }
    line
}

enum Input {
    Touch(TouchPhase, HashMap<FingerId, Coords>),
    Acceleration(Acceleration),
    End,
}

enum Entry {
    Clock(Duration),
    Stamped(Stamp, Input),
}

/// Parse one line after the header. `Ok(None)` for an empty line.
fn parse_line(line: &str) -> Result<Option<Entry>, ()> {
    let mut words = line.split_whitespace();
    let Some(first) = words.next() else {
        return Ok(None);
    };
    if first == "clock" {
        let (seconds, micros) = words.next().ok_or(())?.split_once('.').ok_or(())?;
        if micros.len() != 6 || words.next().is_some() {
            return Err(());
        }
        let seconds = Duration::from_secs(seconds.parse().map_err(|_| ())?);
        let micros = Duration::from_micros(micros.parse().map_err(|_| ())?);
        return Ok(Some(Entry::Clock(seconds + micros)));
    }
    let stamp = parse_stamp(first).ok_or(())?;
    let kind = words.next();
    let numbers: Vec<f32> = words
        .map(|word| word.parse().map_err(|_| ()))
        .collect::<Result<_, _>>()?;
    let phase = match kind {
        Some("down") => TouchPhase::Down,
        Some("move") => TouchPhase::Move,
        Some("up") => TouchPhase::Up,
        Some("accel") => {
            let &[x, y, z] = numbers.as_slice() else {
                return Err(());
            };
            return Ok(Some(Entry::Stamped(stamp, Input::Acceleration((x, y, z)))));
        }
        Some("end") if numbers.is_empty() => return Ok(Some(Entry::Stamped(stamp, Input::End))),
        _ => return Err(()),
    };
    if numbers.is_empty() || !numbers.len().is_multiple_of(3) {
        return Err(());
    }
    let fingers = numbers
        .chunks(3)
        .map(|touch| (FingerId::Touch(touch[0] as i64), (touch[1], touch[2])))
        .collect();
    Ok(Some(Entry::Stamped(stamp, Input::Touch(phase, fingers))))
}

/// Parse a line just written, to give the app exactly what a replay of it
/// will give.
fn reread_line(line: &str) -> Input {
    match parse_line(line) {
        Ok(Some(Entry::Stamped(_, input))) => input,
        _ => unreachable!("{line:?}"),
    }
}

pub struct Recorder {
    file: std::fs::File,
    last_acceleration: Option<Acceleration>,
    clock_start: Duration,
}
impl Recorder {
    /// Create a recording whose app clock starts at `clock_start`, the time
    /// since the Unix epoch.
    pub fn create(path: &Path, clock_start: Duration) -> std::io::Result<Recorder> {
        let clock_start = Duration::from_micros(clock_start.as_micros() as u64);
        let mut file = std::fs::File::create(path)?;
        writeln!(file, "{HEADER}")?;
        writeln!(
            file,
            "clock {}.{:06}",
            clock_start.as_secs(),
            clock_start.subsec_micros()
        )?;
        Ok(Recorder {
            file,
            last_acceleration: None,
            clock_start,
        })
    }

    pub fn clock_start(&self) -> Duration {
        self.clock_start
    }

    fn write_line(&mut self, line: &str) {
        // Not buffered: the app may be killed at any moment.
        if let Err(e) = writeln!(self.file, "{line}") {
            log!("Warning: could not write to the input recording: {}", e);
        }
    }

    /// Record `event` if it is a touch event.
    /// Record `event` if it is a touch event. Returns the event as a replay
    /// will give it, which the app should get instead of `event`.
    pub fn event(&mut self, stamp: Stamp, event: Event) -> Event {
        let Some((phase, touches)) = touch_event_parts(&event) else {
            return event;
        };
        let line = format_touch(stamp, phase, touches);
        self.write_line(&line);
        let Input::Touch(phase, touches) = reread_line(&line) else {
            unreachable!();
        };
        match phase {
            TouchPhase::Down => Event::TouchesDown(touches),
            TouchPhase::Move => Event::TouchesMove(touches),
            TouchPhase::Up => Event::TouchesUp(touches),
        }
    }

    /// Record `acceleration` if it differs enough from the last recorded one.
    /// Returns the acceleration as a replay will give it, which the app should
    /// get instead.
    pub fn acceleration(&mut self, stamp: Stamp, acceleration: Acceleration) -> Acceleration {
        let (x, y, z) = acceleration;
        let changed = self
            .last_acceleration
            .is_none_or(|(last_x, last_y, last_z)| {
                (x - last_x).abs() > 0.002
                    || (y - last_y).abs() > 0.002
                    || (z - last_z).abs() > 0.002
            });
        if changed {
            let line = format!("{} accel {x:.3} {y:.3} {z:.3}", format_stamp(stamp));
            self.write_line(&line);
            let Input::Acceleration(acceleration) = reread_line(&line) else {
                unreachable!();
            };
            self.last_acceleration = Some(acceleration);
        }
        self.last_acceleration.unwrap()
    }

    pub fn end(&mut self, stamp: Stamp) {
        self.write_line(&format!("{} end", format_stamp(stamp)));
    }
}

/// CPU time used by all threads of this process so far.
#[cfg(unix)]
fn process_cpu_time() -> Option<Duration> {
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) } != 0 {
        return None;
    }
    let time = |t: libc::timeval| {
        Duration::from_secs(t.tv_sec as u64) + Duration::from_micros(t.tv_usec as u64)
    };
    Some(time(usage.ru_utime) + time(usage.ru_stime))
}
#[cfg(not(unix))]
fn process_cpu_time() -> Option<Duration> {
    None
}

pub struct Replayer {
    clock_start: Duration,
    touches: VecDeque<(Stamp, TouchPhase, HashMap<FingerId, Coords>)>,
    accelerations: VecDeque<(Stamp, Acceleration)>,
    current_acceleration: Acceleration,
    end_frame: u64,
    frame_times: Vec<f32>,
    /// CPU time the process had used when the first frame was presented.
    cpu_time_at_start: Option<Duration>,
    summary_taken: bool,
}
impl Replayer {
    pub fn parse(recording: &str) -> Result<Replayer, String> {
        let mut lines = recording.lines();
        let header = lines.next();
        if header != Some(HEADER) && header != Some(HEADER_VERSION_1) {
            return Err(format!("the first line is not {HEADER:?}"));
        }
        let mut clock_start = DEFAULT_CLOCK_START;
        let mut touches = VecDeque::new();
        let mut accelerations = VecDeque::new();
        let mut last_frame = 0;
        let mut end_frame = None;
        for (index, line) in lines.enumerate() {
            let entry = parse_line(line)
                .map_err(|_| format!("line {} is not understood: {:?}", index + 2, line))?;
            let Some(entry) = entry else {
                continue;
            };
            if let Entry::Clock(start) = entry {
                clock_start = start;
                continue;
            }
            let (stamp, entry) = match entry {
                Entry::Clock(_) => unreachable!(),
                Entry::Stamped(stamp, entry) => (stamp, entry),
            };
            last_frame = last_frame.max(stamp.0);
            match entry {
                Input::Touch(phase, fingers) => touches.push_back((stamp, phase, fingers)),
                Input::Acceleration(acceleration) => accelerations.push_back((stamp, acceleration)),
                Input::End => end_frame = Some(stamp.0),
            }
        }
        Ok(Replayer {
            clock_start,
            touches,
            accelerations,
            // A device lying flat, screen up.
            current_acceleration: (0.0, 0.0, -1.0),
            end_frame: end_frame.unwrap_or(last_frame + FRAMES_AFTER_LAST_INPUT),
            frame_times: Vec::new(),
            cpu_time_at_start: None,
            summary_taken: false,
        })
    }

    /// Where the app's clock starts, as time since the Unix epoch.
    pub fn clock_start(&self) -> Duration {
        self.clock_start
    }

    /// The next recorded touch event that is due at `stamp`, if any.
    pub fn pop_event(&mut self, stamp: Stamp) -> Option<Event> {
        if self.touches.front()?.0 > stamp {
            return None;
        }
        let (_, phase, touches) = self.touches.pop_front().unwrap();
        Some(match phase {
            TouchPhase::Down => Event::TouchesDown(touches),
            TouchPhase::Move => Event::TouchesMove(touches),
            TouchPhase::Up => Event::TouchesUp(touches),
        })
    }

    pub fn acceleration(&mut self, stamp: Stamp) -> Acceleration {
        while self
            .accelerations
            .front()
            .is_some_and(|&(due, _)| due <= stamp)
        {
            self.current_acceleration = self.accelerations.pop_front().unwrap().1;
        }
        self.current_acceleration
    }

    pub fn frame_presented(&mut self, seconds_since_last_frame: f32) {
        self.frame_times.push(seconds_since_last_frame);
    }

    pub fn first_frame_presented(&mut self) {
        self.cpu_time_at_start = process_cpu_time();
    }

    /// Whether [Replayer::take_summary] has reported the end of the replay.
    pub fn has_ended(&self) -> bool {
        self.summary_taken
    }

    /// Once the replay has reached its end, a one-line summary with frame
    /// times. Returns it only the first time.
    pub fn take_summary(&mut self, frame: u64, objc_messages_sent: u64) -> Option<String> {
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
        let cpu_time = match (self.cpu_time_at_start, process_cpu_time()) {
            (Some(start), Some(end)) => format!(", CPU time {:.1} s", (end - start).as_secs_f32()),
            _ => String::new(),
        };
        Some(format!(
            "Replay finished: {} frames in {:.1} s, frame time average {:.1} ms, 95th percentile {:.1} ms, longest {:.1} ms{}, {} Objective-C messages",
            frame,
            total,
            total / count as f32 * 1000.0,
            percentile(95) * 1000.0,
            times.last().copied().unwrap_or(0.0) * 1000.0,
            cpu_time,
            objc_messages_sent,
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
            "clock 1700000000.250000".to_string(),
            "5:1 accel 0.100 -0.900 -0.300".to_string(),
            format_touch((10, 2), phase, touches),
            "12:0 up 3 161.0 240.0".to_string(),
            "40:0 end".to_string(),
        ]
        .join("\n");
        assert!(recording.contains("10:2 down 3 160.0 240.5"));

        let mut replayer = Replayer::parse(&recording).unwrap();
        assert_eq!(
            replayer.clock_start(),
            Duration::from_millis(1_700_000_000_250)
        );
        assert_eq!(replayer.acceleration((5, 0)), (0.0, 0.0, -1.0));
        assert_eq!(replayer.acceleration((5, 1)), (0.1, -0.9, -0.3));
        assert!(replayer.pop_event((10, 1)).is_none());
        let Some(Event::TouchesDown(touches)) = replayer.pop_event((10, 2)) else {
            panic!();
        };
        assert_eq!(touches[&FingerId::Touch(3)], (160.0, 240.5));
        assert!(replayer.pop_event((11, 5)).is_none());
        assert!(replayer.take_summary(39, 0).is_none());
        assert!(matches!(
            replayer.pop_event((12, 0)),
            Some(Event::TouchesUp(_))
        ));
        replayer.frame_presented(0.016);
        replayer.frame_presented(0.020);
        let summary = replayer.take_summary(40, 7).unwrap();
        assert!(
            summary.starts_with("Replay finished: 40 frames"),
            "{summary}"
        );
        assert!(replayer.take_summary(41, 7).is_none());
    }

    #[test]
    fn test_recorder_gives_what_a_replay_gives() {
        let path = std::env::temp_dir().join(format!(
            "touchHLE-test-recording-{}.txt",
            std::process::id()
        ));
        let clock_start = Duration::new(1_796_958_860, 839_262_517);
        let mut recorder = Recorder::create(&path, clock_start).unwrap();
        let down = Event::TouchesDown(HashMap::from([(FingerId::Touch(7), (160.04, 240.06))]));
        let Event::TouchesDown(touches) = recorder.event((3, 1), down) else {
            panic!();
        };
        assert_eq!(touches[&FingerId::Touch(7)], (160.0, 240.1));
        assert_eq!(
            recorder.acceleration((4, 0), (0.1004, -0.9, -0.3)),
            (0.1, -0.9, -0.3)
        );
        assert_eq!(
            recorder.acceleration((5, 0), (0.1015, -0.9, -0.3)),
            (0.1, -0.9, -0.3)
        );
        recorder.end((9, 0));
        let mut replayer = Replayer::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(replayer.clock_start(), recorder.clock_start());
        assert_eq!(
            replayer.clock_start(),
            Duration::new(1_796_958_860, 839_262_000)
        );
        let Some(Event::TouchesDown(replayed)) = replayer.pop_event((3, 1)) else {
            panic!();
        };
        assert_eq!(replayed, touches);
        assert_eq!(replayer.acceleration((5, 0)), (0.1, -0.9, -0.3));
    }

    #[test]
    fn test_version_1() {
        let recording = format!("{HEADER_VERSION_1}\n7 down 0 1 2\n9 up 0 1 2\n20 end\n");
        let mut replayer = Replayer::parse(&recording).unwrap();
        assert_eq!(replayer.clock_start(), DEFAULT_CLOCK_START);
        assert!(replayer.pop_event((6, 9)).is_none());
        assert!(replayer.pop_event((7, 0)).is_some());
        assert_eq!(replayer.end_frame, 20);
    }

    #[test]
    fn test_parse_errors() {
        assert!(Replayer::parse("something else").is_err());
        assert!(Replayer::parse(&format!("{HEADER}\n3 down 1 2")).is_err());
        assert!(Replayer::parse(&format!("{HEADER}\nx end")).is_err());
        assert!(Replayer::parse(&format!("{HEADER}\n3:x end")).is_err());
        assert!(Replayer::parse(&format!("{HEADER}\nclock soon")).is_err());
        let replayer = Replayer::parse(&format!("{HEADER}\n7:2 up 0 1 2\n")).unwrap();
        assert_eq!(replayer.end_frame, 7 + FRAMES_AFTER_LAST_INPUT);
    }
}
