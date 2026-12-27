//! This example test the RP Pico on board LED.
//!
//! It does not work with the RP Pico W board. See wifi_blinky.rs.

#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_futures::select::{Either, select, select_array};
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::Timer;
use panic_probe as _;

const NUM_BUTTONS: usize = 20;
const NUM_BUTTONS_PER_TEAM: usize = NUM_BUTTONS / 2;
const BUZZER_LENGTH_MS: u64 = 200;

// Signal to start a buzz. A CriticalSectionRawMutex is just a mutex
// whose signalling code is hardware-ensured to never be interrupted
static BUZZ: Signal<CriticalSectionRawMutex, ()> = Signal::new();

enum Team {
    Team1,
    Team2,
}

impl Team {
    fn other(&self) -> Self {
        match self {
            Team::Team1 => Team::Team2,
            Team::Team2 => Team::Team1,
        }
    }
}

fn shift_register_write(value: u32, serial: &mut Output, clock: &mut Output, latch: &mut Output) {
    for i in (0..NUM_BUTTONS).rev() {
        if (value >> i) & 1 == 1 {
            serial.set_high();
        } else {
            serial.set_low();
        }

        clock.set_high();
        clock.set_low();
    }

    latch.set_high();
    latch.set_low();
}

fn resolve_conflict(pressed_buttons: [bool; NUM_BUTTONS], next_tie_winner: &mut Team) -> usize {
    let mut team_range = match *next_tie_winner {
        Team::Team1 => 0..NUM_BUTTONS_PER_TEAM,
        Team::Team2 => NUM_BUTTONS_PER_TEAM..NUM_BUTTONS,
    };

    *next_tie_winner = next_tie_winner.other();

    // Only called when both teams have pressed, so this always finds one
    team_range.find(|&i| pressed_buttons[i]).unwrap()
}

#[embassy_executor::task]
async fn run_buzzer(mut buzzer: Output<'static>) {
    BUZZ.wait().await; // idle until first requested

    loop {
        let work = async {
            buzzer.set_high();
            Timer::after_millis(BUZZER_LENGTH_MS).await;
            buzzer.set_low();
        };

        if let Either::First(()) = select(work, BUZZ.wait()).await {
            BUZZ.wait().await; // finished, so wait for the next request
        }
        // otherwise it was interrupted, so loop and start over
    }
}

#[embassy_executor::main(
    executor = "embassy_rp::executor::Executor",
    entry = "cortex_m_rt::entry"
)]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    let mut led_shift_register_serial = Output::new(p.PIN_21, Level::Low);
    let mut led_shift_register_clock = Output::new(p.PIN_22, Level::Low);
    let mut led_shift_register_latch = Output::new(p.PIN_26, Level::Low);

    let buzzer = Output::new(p.PIN_27, Level::Low);
    spawner.spawn(run_buzzer(buzzer).expect("We only spawn run_buzzer once"));

    let mut reset_button = Input::new(p.PIN_0, Pull::Up);

    // Order of definition is order of intra-team tie-break. Earlier wins
    let mut buttons: [Input; NUM_BUTTONS] = [
        Input::new(p.PIN_1, Pull::Up),
        Input::new(p.PIN_2, Pull::Up),
        Input::new(p.PIN_3, Pull::Up),
        Input::new(p.PIN_4, Pull::Up),
        Input::new(p.PIN_5, Pull::Up),
        Input::new(p.PIN_6, Pull::Up),
        Input::new(p.PIN_7, Pull::Up),
        Input::new(p.PIN_8, Pull::Up),
        Input::new(p.PIN_9, Pull::Up),
        Input::new(p.PIN_10, Pull::Up),
        // -- TEAM SPLIT AT HALF --
        Input::new(p.PIN_11, Pull::Up),
        Input::new(p.PIN_12, Pull::Up),
        Input::new(p.PIN_13, Pull::Up),
        Input::new(p.PIN_14, Pull::Up),
        Input::new(p.PIN_15, Pull::Up),
        Input::new(p.PIN_16, Pull::Up),
        Input::new(p.PIN_17, Pull::Up),
        Input::new(p.PIN_18, Pull::Up),
        Input::new(p.PIN_19, Pull::Up),
        Input::new(p.PIN_20, Pull::Up),
    ];

    // Swaps every tie
    let mut next_tie_winner = Team::Team1;

    // Reset LEDs on startup
    shift_register_write(
        0,
        &mut led_shift_register_serial,
        &mut led_shift_register_clock,
        &mut led_shift_register_latch,
    );

    loop {
        // Buttons already held down can't take part in this round's tie
        let held = buttons.each_ref().map(|b| b.is_low());

        // interrupt_index is the index of the button that triggered the hardware interrupt which woke the
        // device. This is typically, but not always, the button we should consider to have won
        let (_, interrupt_index) =
            select_array(buttons.each_mut().map(|b| b.wait_for_falling_edge())).await;

        let pressed: [bool; NUM_BUTTONS] =
            core::array::from_fn(|i| buttons[i].is_low() && !held[i]);

        let team_1_pressed = pressed[..NUM_BUTTONS_PER_TEAM].contains(&true);
        let team_2_pressed = pressed[NUM_BUTTONS_PER_TEAM..].contains(&true);

        let chosen_button_index = if team_1_pressed && team_2_pressed {
            resolve_conflict(pressed, &mut next_tie_winner)
        } else {
            interrupt_index
        };

        if pressed[chosen_button_index] {
            shift_register_write(
                1 << chosen_button_index,
                &mut led_shift_register_serial,
                &mut led_shift_register_clock,
                &mut led_shift_register_latch,
            );

            BUZZ.signal(());
            reset_button.wait_for_low().await;

            shift_register_write(
                0,
                &mut led_shift_register_serial,
                &mut led_shift_register_clock,
                &mut led_shift_register_latch,
            );

            Timer::after_millis(20).await;
        }
    }
}
