fwm v0.2.4 fixes a stall that could interrupt all connections on a reverse SSH forward when one TCP target was slow to read.

- Each forwarded TCP channel now receives more SSH window credit as its application reads data. Other connections on the same session can continue transferring while one target is paused. This covers reverse TCP, reverse SOCKS5, and the source side of relay forwards.
- The SSH library is based on russh 0.65.4, which also corrects send-window accounting. The release includes fwm's receive-window changes and the corresponding license notice.

Prebuilt archives are available for macOS (Apple Silicon and Intel), Linux (ARM64 and x86_64, musl), and Windows x64. `SHA256SUMS` covers all five archives and the installer.

To install on macOS or Linux, run

```sh
curl -fsSL https://github.com/Golden-Pigeon/fwm/releases/latest/download/install.sh | bash
```

The installer restarts the daemon. Active TCP connections disconnect during the restart, and enabled listeners are re-established. Use `--no-start` to defer the restart. On Windows, extract the zip and add the executable's directory to PATH.
