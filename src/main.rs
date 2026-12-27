//! This example test the RP Pico on board LED.
//!
//! It does not work with the RP Pico W board. See wifi_blinky.rs.

#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_futures::select::{Either, select, select_array};
use embassy_rp::gpio::{Input, Level, Output, Pull};
use embassy_time::Timer;
use panic_probe as _;


enum Team {
    Team1,
    Team2,
}

impl Team {
    fn other(self) -> Self {
        match self {
            Team::Team1 => Team::Team2,
            Team::Team2 => Team::Team1,
        }
    }
}

#[embassy_executor::main(
    executor = "embassy_rp::executor::Executor",
    entry = "cortex_m_rt::entry"
)]
async fn main(_spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    let mut shift_register_serial = Output::new(p.PIN_21, Level::Low);
    let mut shift_register_clock = Output::new(p.PIN_22, Level::Low);
    let mut shift_register_latch = Output::new(p.PIN_26, Level::Low);

    let mut reset_button = Input::new(p.PIN_0, Pull::Up);

    // Order of definition is order of tie-break. Earlier wins
    let mut team_1_buttons = [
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
    ];
    let mut team_2_buttons = [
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

    // let mut next_tie_winner = Team::Team1;

    let mut led = Output::new(p.PIN_25, Level::Low);

    loop {
        let mut inputs = team_1_buttons.iter_mut().chain(team_2_buttons.iter_mut());
        let futures: [_; 20] = core::array::from_fn(|_| {
            inputs.next().unwrap().wait_for_falling_edge()
        });

        let (_, index) = select_array(futures).await;
        let button = if index < 10 {
            &mut team_1_buttons[index]
        } else {
            &mut team_2_buttons[index - 10]
        };

        Timer::after_millis(10).await;

        if button.is_low() {
            led.toggle();
            reset_button.wait_for_low().await;
            led.set_low();
            Timer::after_millis(20).await;
        }
    }
}
