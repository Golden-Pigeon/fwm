// fwm modification, licensed under Apache-2.0.
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use ssh_encoding::Encode;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt, DuplexStream, ReadBuf};
use tokio::sync::mpsc::UnboundedSender;

use super::{Msg, Session};
use crate::{Channel, ChannelId, Error, msg};

impl Session {
    /// Convert a newly accepted forwarded TCP channel to a byte stream. Its
    /// advertised receive window tracks application reads, independently of
    /// every other channel sharing the transport.
    pub fn forwarded_tcpip_stream(
        &mut self,
        mut channel: Channel<Msg>,
    ) -> impl AsyncRead + AsyncWrite + Unpin + Send + use<> {
        let id = channel.id();
        let window = self.common.config.window_size;
        let (input, reader) = tokio::io::duplex(window as usize);
        self.forwarded_inputs.insert(id, input);
        // DATA uses the byte buffer. Ignore other channel notifications as a
        // byte stream would; retain ChannelStream's writer and close-on-drop.
        channel.read_half.receiver.close();
        tokio::io::join(
            ForwardedReader {
                reader,
                id,
                consumed: 0,
                threshold: (window / 2).max(1),
                session: self.priority_sender.clone(),
            },
            channel.into_stream(),
        )
    }

    pub(super) async fn receive_forwarded(
        &mut self,
        id: ChannelId,
        data: &[u8],
        extended: bool,
    ) -> Result<(), Error> {
        let channel = self
            .common
            .encrypted
            .as_mut()
            .and_then(|enc| enc.channels.get_mut(&id))
            .ok_or(Error::Inconsistent)?;
        let len = u32::try_from(data.len()).map_err(|_| Error::Inconsistent)?;
        channel.sender_window_size = channel
            .sender_window_size
            .checked_sub(len)
            .ok_or(Error::Inconsistent)?;
        if extended {
            // Byte streams ignore extended data, which consumes wire credit too.
            return self.credit_forwarded(id, len);
        }
        // The peer can only send bytes for which there is already room.
        // A dropped reader has already scheduled the ordinary channel close.
        if let Some(input) = self.forwarded_inputs.get_mut(&id) {
            match input.write_all(data).await {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }

    pub(super) fn credit_forwarded(&mut self, id: ChannelId, amount: u32) -> Result<(), Error> {
        if amount == 0 || !self.forwarded_inputs.contains_key(&id) {
            return Ok(());
        }
        let enc = self.common.encrypted.as_mut().ok_or(Error::Inconsistent)?;
        let Some(channel) = enc.channels.get_mut(&id) else {
            // Reader progress can race with channel close.
            return Ok(());
        };
        channel.sender_window_size = channel
            .sender_window_size
            .checked_add(amount)
            .filter(|size| *size <= self.common.config.window_size)
            .ok_or(Error::Inconsistent)?;
        push_packet!(enc.write, {
            msg::CHANNEL_WINDOW_ADJUST.encode(&mut enc.write)?;
            channel.recipient_channel.encode(&mut enc.write)?;
            amount.encode(&mut enc.write)?;
        });
        Ok(())
    }
}

struct ForwardedReader {
    reader: DuplexStream,
    id: ChannelId,
    session: UnboundedSender<Msg>,
    consumed: u32,
    threshold: u32,
}

impl AsyncRead for ForwardedReader {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let start = buf.filled().len();
        ready!(Pin::new(&mut self.reader).poll_read(cx, buf))?;
        self.consumed += (buf.filled().len() - start) as u32;
        if self.consumed >= self.threshold {
            let amount = std::mem::take(&mut self.consumed);
            let _ = self.session.send(Msg::ForwardedConsumed(self.id, amount));
        }
        Poll::Ready(Ok(()))
    }
}
