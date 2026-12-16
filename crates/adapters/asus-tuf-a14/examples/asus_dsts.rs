//! READ-ONLY: DSTS on the keyboard-related ATK device ids G-Helper defines. Sends no DEVS.
#[cfg(windows)]
use asus_tuf_a14::acpi::{Acpi, AtkAcpi, METHOD_DSTS};
#[cfg(not(windows))]
fn main() {
    eprintln!("This diagnostic talks to the Windows ATK ACPI driver and only runs on Windows.");
}

#[cfg(windows)]
fn main() {
    let mut atk = AtkAcpi::open().expect("open");
    for (id, name) in [(0x0005_0021u32, "TUF_KB_BRIGHTNESS"), (0x0005_002F, "KBD_BACKLIGHT_OOBE"), (0x0010_0056, "TUF_KB"), (0x0010_005A, "TUF_KB2"), (0x0010_0057, "TUF_KB_STATE")] {
        let mut args = [0u8; 8];
        args[..4].copy_from_slice(&id.to_le_bytes());
        match atk.call(METHOD_DSTS, &args) {
            Ok(v) => println!("{name:<20} {id:#010X} = {v:#010X}"),
            Err(e) => println!("{name:<20} {id:#010X} error {e}"),
        }
    }
}
