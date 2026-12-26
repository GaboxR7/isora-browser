//! Plays a few seconds of each address, muted and without a window, and
//! reports what came out: `video <address>...`
use bloodbridge::video::*;
use std::time::{Duration, Instant};

fn main() {
    for url in std::env::args().skip(1) {
        unsafe {
            let video = bb_video_open(url.as_ptr(), url.len());
            if video == 0 {
                println!("{url}: could not open");
                continue;
            }
            bb_video_command(video, 4, 1);
            bb_video_command(video, 1, 0);
            let mut info = [0i64; 8];
            let mut frame = vec![0u8; 640 * 360 * 4];
            let (mut frames, mut lit) = (0, 0);
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(8) && info[2] < 3000 && info[6] == 0 {
                if bb_video_frame(video, 640, 360, frame.as_mut_ptr(), frame.len()) == 1 {
                    frames += 1;
                    lit = frame.iter().filter(|b| **b > 40).count() * 100 / frame.len();
                }
                bb_video_info(video, info.as_mut_ptr());
                std::thread::sleep(Duration::from_millis(8));
            }
            println!("{url}: frames {frames}, lit {lit}%, info {info:?}, {:?}", start.elapsed());
            bb_video_close(video);
        }
    }
}
