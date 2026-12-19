## Ground rules (read before anything else)

These rules come from the project and override anything else in this prompt.

1. **Honesty about testing.** Say exactly what was tested on the physical device and what was only simulated, compiled or read in documentation. Never write "verified" for something not seen working on the real hardware. Community packages can never claim `verified`; maintainers set verification in the registry.
2. **Hardware safety.** Send only commands you have observed the official software send to this exact model, or that a trustworthy source documents for it. Never send guessed or "probe" packets that write. Never write firmware, bootloaders, flash or permanent device memory, and never send factory-reset commands. Live lighting must use volatile (non-persistent) commands. Reading device information is fine.
3. **Interoperability only.** You may study the official software's behaviour and USB traffic for interoperability. Do not copy, decompile into, or redistribute its code, binaries, images, fonts or other assets. Do not bypass licensing, authentication or firmware protection.
4. **Licences.** Peripheral Studio is Apache-2.0. Code from MIT/BSD/Apache projects may be adapted with their notice added to `THIRD_PARTY_NOTICES.md`. Facts (USB ids, packet layouts, LED orders) from GPL or non-commercial projects may be used as facts only, written in your own code; never copy their code.
5. **Privacy.** USB captures must be limited to the device being studied and to lighting traffic; stop the capture before typing anything private, and never commit captures, serial numbers, USB instance paths, user names or personal paths (`C:\Users\…`). VID:PID pairs of a model are fine.
6. **Design.** Peripheral Studio has one visual language (black and white, its own components in `app/src/components/` and tokens in `app/src/styles/app.css`). Reuse it; do not add new colours, gradients or component libraries.
7. **No regressions.** Run the existing tests before and after your change. The AULA F75, AULA F75 Max, Razer Naga Pro (including its independent side-panel, wheel and logo calibration) and the ASUS TUF A14 keyboard must keep working exactly as before.
8. **Ask before outward actions.** Ask the person you are working for before forking, pushing, opening a pull request, installing software or downloading large files.
