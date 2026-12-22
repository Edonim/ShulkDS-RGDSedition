//! RG DS: touches from the upper screen, which the game's own window never receives.
use std::sync::Mutex;

type Waker = Box<dyn Fn() + Send>;
static QUEUE: Mutex<Vec<(u64, i32, f64, f64)>> = Mutex::new(Vec::new());
static WAKER: Mutex<Option<Waker>> = Mutex::new(None);

pub fn set_waker(wake: Waker) {
    *WAKER.lock().unwrap() = Some(wake);
}

pub fn push(id: u64, phase: i32, x: f64, y: f64) {
    QUEUE.lock().unwrap().push((id, phase, x, y));
    if let Some(wake) = WAKER.lock().unwrap().as_ref() {
        wake();
    }
}

pub fn drain() -> Vec<(u64, i32, f64, f64)> {
    std::mem::take(&mut *QUEUE.lock().unwrap())
}
