use core::time::Duration;

pub fn poll(
    timeout_ms: usize,
    mut ready: impl FnMut() -> Result<bool, &'static str>,
    mut wait: impl FnMut() -> bool,
    mut stall: impl FnMut(Duration),
) -> Result<bool, &'static str> {
    if ready()? {
        return Ok(true);
    }
    let mut use_event = true;
    for _ in 0..timeout_ms.div_ceil(10) {
        if use_event {
            use_event = wait();
        }
        if !use_event {
            stall(Duration::from_millis(10));
        }
        if ready()? {
            return Ok(true);
        }
    }
    Ok(false)
}

struct Counter {
    start: u64,
    limit: u64,
}

impl Counter {
    fn calibrate(mut ticks: impl FnMut() -> u64, mut delay: impl FnMut(Duration)) -> Result<Self, &'static str> {
        let mut sample = u64::MAX;
        for _ in 0..3 {
            let before = ticks();
            delay(Duration::from_millis(10));
            sample = sample.min(ticks().wrapping_sub(before));
        }
        if !(100_000..=100_000_000).contains(&sample) {
            return Err("Cannot calibrate CPU timer");
        }
        Ok(Self { start: ticks(), limit: sample * 3000 })
    }

    fn expired(&self, now: u64) -> bool {
        now.wrapping_sub(self.start) >= self.limit
    }
}

#[cfg(target_os = "uefi")]
mod firmware {
    use super::{Counter, Duration};
    use uefi::boot::{self, EventType, TimerTrigger, Tpl};

    pub struct Timer(Option<uefi::Event>);

    impl Timer {
        fn new(trigger: TimerTrigger) -> Option<Self> {
            for priority in [Tpl::CALLBACK, Tpl::APPLICATION] {
                let Ok(event) = (unsafe { boot::create_event(EventType::TIMER, priority, None, None) }) else {
                    continue;
                };
                if boot::set_timer(&event, trigger).is_ok() {
                    return Some(Self(Some(event)));
                }
                let _ = boot::close_event(event);
            }
            None
        }

        pub fn periodic() -> Option<Self> {
            Self::new(TimerTrigger::Periodic(Duration::from_millis(10)))
        }

        pub fn wait(&self) -> bool {
            boot::wait_for_event(self.0.as_slice()).is_ok()
        }
    }

    impl Drop for Timer {
        fn drop(&mut self) {
            if let Some(event) = self.0.take() {
                let _ = boot::close_event(event);
            }
        }
    }

    fn ticks() -> u64 {
        unsafe { core::arch::x86_64::_rdtsc() }
    }

    pub struct Deadline(Result<Timer, Counter>);

    impl Deadline {
        pub fn new() -> Result<Self, &'static str> {
            if let Some(timer) = Timer::new(TimerTrigger::Relative(Duration::from_secs(30))) {
                return Ok(Self(Ok(timer)));
            }
            use core::arch::x86_64::__cpuid;
            if __cpuid(0x80000000).eax < 0x80000007 || __cpuid(0x80000007).edx & (1 << 8) == 0 {
                return Err("No reliable timeout clock");
            }
            Ok(Self(Err(Counter::calibrate(ticks, boot::stall)?)))
        }

        pub fn expired(&self) -> Result<bool, &'static str> {
            match &self.0 {
                Ok(timer) => boot::check_event(timer.0.as_ref().unwrap()).map_err(|_| "Timer failed"),
                Err(counter) => Ok(counter.expired(ticks())),
            }
        }
    }
}

#[cfg(target_os = "uefi")]
pub use firmware::{Deadline, Timer};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_broken_timer_keeps_polling_within_budget() {
        for working in [0, 2, 5] {
            let mut waits = 0;
            let mut stalls = 0;
            let mut checks = 0;
            let result = poll(50, || { checks += 1; Ok(false) }, || {
                waits += 1;
                waits <= working
            }, |duration| {
                assert_eq!(duration, Duration::from_millis(10));
                stalls += 1;
            });
            assert_eq!(result, Ok(false));
            assert_eq!(checks, 6);
            assert_eq!(stalls, 5 - working);
        }
        assert_eq!(poll(500, || Ok(true), || panic!(), |_| panic!()), Ok(true));
        assert_eq!(poll(500, || Err("USB"), || panic!(), |_| panic!()), Err("USB"));
    }

    #[test]
    fn calibrated_deadline_rejects_bad_clocks_and_limits_outliers() {
        assert!(Counter::calibrate(|| 1, |_| ()).is_err());
        let mut ticks = [0, 20_000_000, 30_000_000, 90_000_000, 100_000_000, 120_000_000, 130_000_000].into_iter();
        let deadline = Counter::calibrate(|| ticks.next().unwrap(), |_| ()).unwrap();
        assert!(!deadline.expired(60_129_999_999));
        assert!(deadline.expired(60_130_000_000));
        assert!(deadline.expired(0));
    }
}
