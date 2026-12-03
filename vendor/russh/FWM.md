# fwm changes to russh

The library sources come from the russh 0.65.4 crate at upstream commit
`4977b1afba8802137ac93f3e2c8bf916c35f437c`. The vendored manifest omits the
examples, benchmarks and standalone test targets. See [the upstream
tag](https://github.com/Eugeny/russh/tree/v0.65.4/russh) and
[license](LICENSE-APACHE).

The client integration in `src/client/forwarded_stream.rs` ties SSH window
adjustments to application reads. A paused TCP target retains at most its
advertised window of unread payload and other channels can continue using
the transport. The opt-in path is selected by fwm's reverse TCP, reverse
SOCKS and relay source handlers. The cipher module gates a compression
constant for builds without compression.

When updating the dependency, verify concurrent transfers, paused consumers,
half-close and listener recovery with fwm's OpenSSH smoke test.
