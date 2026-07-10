#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_time::Timer;

use embassy_rp::bind_interrupts;
use embassy_rp::peripherals::{DMA_CH0, PIO0};
use embassy_rp::pio::{InterruptHandler, Pio};
use embassy_rp::gpio::{Level, Output};

use cyw43_pio::{DEFAULT_CLOCK_DIVIDER, PioSpi};

use static_cell::StaticCell;

{% if defmt -%}
// defmt Logging
use defmt::{info, unwrap};
use defmt_rtt as _;

use panic_probe as _;
{% else -%}
use panic_halt as _;
{% endif %}
bind_interrupts!(struct Irqs {
    PIO0_IRQ_0 => InterruptHandler<PIO0>;
});

#[embassy_executor::task]
async fn cyw43_task(
    runner: cyw43::Runner<'static, Output<'static>, PioSpi<'static, PIO0, 0, DMA_CH0>>,
) -> ! {
    runner.run().await
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    {% if defmt %}
    info!("Initializing the program");
    {% endif %}

    let fw: &[u8] = include_bytes!("../firmware/43439A0.bin");
    let clm: &[u8] = include_bytes!("../firmware/43439A0_clm.bin");

    let pwr = Output::new(p.PIN_23, Level::Low);
    let cs = Output::new(p.PIN_25, Level::High);
    let mut pio = Pio::new(p.PIO0, Irqs);
    let spi = PioSpi::new(
        &mut pio.common,
        pio.sm0,
        DEFAULT_CLOCK_DIVIDER,
        pio.irq0,
        cs,
        p.PIN_24,
        p.PIN_29,
        p.DMA_CH0,
    );

    static STATE: StaticCell<cyw43::State> = StaticCell::new();
    let state = STATE.init(cyw43::State::new());
    let (_net_device, mut control, runner) = cyw43::new(state, pwr, spi, fw).await;

    {% if defmt -%}
    unwrap!(spawner.spawn(cyw43_task(runner)));
    {% else -%}
    spawner.spawn(cyw43_task(runner)).unwrap();
    {%- endif %}
    control.init(clm).await;
    control
        .set_power_management(cyw43::PowerManagementMode::PowerSave)
        .await;

    loop {
        Timer::after_secs(1).await;
    }
}
