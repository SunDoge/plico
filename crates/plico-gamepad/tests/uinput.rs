//! Linux virtual controller feeding the real gilrs/evdev backend.
#![cfg(target_os = "linux")]
use evdev::{
    AbsInfo, AbsoluteAxisCode as A, AbsoluteAxisEvent, AttributeSet, BusType, InputId,
    KeyCode as K, KeyEvent, UinputAbsSetup, uinput::VirtualDevice,
};
use plico_gamepad::{Axis, Button, Gamepads, State};
use std::time::{Duration, Instant};

fn device(name: &str, vendor: u16) -> VirtualDevice {
    let keys = [
        K::BTN_SOUTH,
        K::BTN_EAST,
        K::BTN_WEST,
        K::BTN_NORTH,
        K::BTN_SELECT,
        K::BTN_START,
        K::BTN_TL,
        K::BTN_TR,
        K::BTN_MODE,
        K::BTN_THUMBL,
        K::BTN_THUMBR,
    ]
    .into_iter()
    .collect::<AttributeSet<_>>();
    let mut build = VirtualDevice::builder()
        .unwrap()
        .name(name)
        .input_id(InputId::new(BusType::BUS_USB, vendor, 0x028e, 0x0114))
        .with_keys(&keys)
        .unwrap();
    for (code, min, max) in [
        (A::ABS_X, -32768, 32767),
        (A::ABS_Y, -32768, 32767),
        (A::ABS_RX, -32768, 32767),
        (A::ABS_RY, -32768, 32767),
        (A::ABS_Z, 0, 255),
        (A::ABS_RZ, 0, 255),
        (A::ABS_HAT0X, -1, 1),
        (A::ABS_HAT0Y, -1, 1),
    ] {
        build = build
            .with_absolute_axis(&UinputAbsSetup::new(
                code,
                AbsInfo::new(0, min, max, 0, 0, 0),
            ))
            .unwrap();
    }
    build.build().unwrap()
}

fn wait(mut condition: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(
            Instant::now() < end,
            "virtual controller did not reach expected state"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
#[ignore = "requires writable /dev/uinput and a running udev daemon"]
fn linux_kernel_hotplug_reads_real_axes_buttons_and_neutralizes_old_handles() {
    for vendor in [0x045e, 0xf123] {
        verify_mapping(vendor);
    }
}
fn verify_mapping(vendor: u16) {
    let mut gamepads = Gamepads::new().unwrap();
    gamepads.poll();
    let name = format!("Plico gamepad test {}-{vendor:x}", std::process::id());
    let mut dev = device(&name, vendor);
    wait(|| gamepads.poll().iter().any(|p| p.name() == name));
    let held = gamepads
        .poll()
        .iter()
        .find(|p| p.name() == name)
        .unwrap()
        .clone();
    let last = held.state();
    dev.emit(&[
        *KeyEvent::new(K::BTN_SOUTH, 1),
        *KeyEvent::new(K::BTN_NORTH, 1),
        *AbsoluteAxisEvent::new(A::ABS_Y, 20000),
        *AbsoluteAxisEvent::new(A::ABS_Z, 128),
        *AbsoluteAxisEvent::new(A::ABS_HAT0X, 1),
    ])
    .unwrap();
    wait(|| {
        gamepads.poll();
        held.state().pressed(Button::South)
    });
    let s = held.state();
    assert!(s.just_pressed(last, Button::South));
    assert!(s.axis(Axis::LeftY) > 0.5, "{s:?}");
    assert!(
        (0.49..0.52).contains(&s.value(Button::LeftTrigger)),
        "{s:?}"
    );
    assert!(s.pressed(Button::Right), "{s:?}");
    // Xbox's BTN_X and the standard Linux BTN_NORTH share a kernel code.
    assert_eq!(s.pressed(Button::West), vendor == 0x045e, "{s:?}");
    assert_eq!(s.pressed(Button::North), vendor != 0x045e, "{s:?}");
    dev.emit(&[*KeyEvent::new(K::BTN_SOUTH, 0)]).unwrap();
    wait(|| {
        gamepads.poll();
        held.state().just_released(s, Button::South)
    });
    drop(dev);
    wait(|| {
        gamepads.poll();
        !held.connected()
    });
    assert_eq!(held.state(), State::default());
    let _new = device(&name, vendor);
    wait(|| gamepads.poll().iter().any(|p| p.name() == name));
    assert!(!held.connected());
}
