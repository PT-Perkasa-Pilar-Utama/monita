//! A request body that lets through only as many bytes as the reader asked for. The multipart
//! reader keeps whatever the network brings, so without a gate one request could hold a whole
//! form in memory before its ref ID is even checked.

use std::{
    pin::{Pin, pin},
    sync::{Arc, Mutex, MutexGuard},
    task::{Context, Poll, Waker, ready},
    time::Duration,
};

use axum::body::{Body, Bytes};
use http_body::Frame;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Stop {
    /// The read needs more bytes than it was given.
    Full,
    Late,
}

struct State {
    arrived: usize,
    /// The body waits once this many bytes arrived.
    open_to: usize,
    dropping: bool,
    waiting: Option<Waker>,
}

#[derive(Clone)]
pub(super) struct Gate {
    state: Arc<Mutex<State>>,
    max: usize,
}

struct Gated {
    body: Body,
    gate: Gate,
}

impl Gate {
    /// `body` behind a closed gate that never lets more than `max` bytes through.
    pub fn new(body: Body, max: usize) -> (Self, Body) {
        let gate = Self {
            state: Arc::new(Mutex::new(State {
                arrived: 0,
                open_to: 0,
                dropping: false,
                waiting: None,
            })),
            max,
        };
        let gated = Gated {
            body,
            gate: gate.clone(),
        };
        (gate, Body::new(gated))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // No code panics while it holds the lock, and the numbers stay usable if one did.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn open(&self, change: impl FnOnce(&mut State)) {
        let mut s = self.state();
        change(&mut s);
        if let Some(w) = s.waiting.take() {
            w.wake();
        }
    }

    /// Runs one read of the body, which may bring in `more` bytes and take `limit` of time. The
    /// last piece may carry it a little past. The gate closes again behind it.
    pub async fn read<T>(
        &self,
        more: usize,
        limit: Duration,
        read: impl Future<Output = T>,
    ) -> Result<T, Stop> {
        self.open(|s| s.open_to = s.arrived.saturating_add(more).min(self.max));
        let mut read = pin!(read);
        // A read that waits at a closed gate would wait forever.
        let gated = std::future::poll_fn(|cx| match read.as_mut().poll(cx) {
            Poll::Ready(v) => Poll::Ready(Ok(v)),
            Poll::Pending if self.closed() => Poll::Ready(Err(Stop::Full)),
            Poll::Pending => Poll::Pending,
        });
        let done = tokio::time::timeout(limit, gated)
            .await
            .unwrap_or(Err(Stop::Late));
        self.open(|s| s.open_to = 0);
        done
    }

    /// Opens the gate and drops what comes, so the sender can finish.
    pub fn discard(&self) {
        self.open(|s| s.dropping = true);
    }

    fn closed(&self) -> bool {
        let s = self.state();
        !s.dropping && s.arrived >= s.open_to
    }
}

impl http_body::Body for Gated {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        loop {
            {
                let mut s = self.gate.state();
                if !s.dropping && s.arrived >= s.open_to {
                    s.waiting = Some(cx.waker().clone());
                    return Poll::Pending;
                }
            }
            let Some(frame) = ready!(Pin::new(&mut self.body).poll_frame(cx)?) else {
                return Poll::Ready(None);
            };
            let mut s = self.gate.state();
            s.arrived += frame.data_ref().map_or(0, Bytes::len);
            if s.dropping {
                // Past the form's own limit the sender is not worth waiting for.
                if s.arrived > self.gate.max {
                    return Poll::Ready(None);
                }
                continue;
            }
            drop(s);
            return Poll::Ready(Some(Ok(frame)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_millis(50);

    /// A body of 1 KB pieces that counts how many were taken.
    struct Pieces(usize, Arc<Mutex<usize>>);

    impl http_body::Body for Pieces {
        type Data = Bytes;
        type Error = axum::Error;

        fn poll_frame(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
        ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
            if self.0 == 0 {
                return Poll::Ready(None);
            }
            self.0 -= 1;
            *self.1.lock().unwrap() += 1;
            Poll::Ready(Some(Ok(Frame::data(Bytes::from_static(&[0; 1024])))))
        }
    }

    fn gated(pieces: usize, max: usize) -> (Gate, Body, Arc<Mutex<usize>>) {
        let taken = Arc::default();
        let (gate, body) = Gate::new(Body::new(Pieces(pieces, Arc::clone(&taken))), max);
        (gate, body, taken)
    }

    /// As the multipart reader does: everything there is, until the body has to wait.
    async fn take_all(body: &mut Body) {
        while std::future::poll_fn(|cx| http_body::Body::poll_frame(Pin::new(&mut *body), cx))
            .await
            .is_some()
        {}
    }

    #[tokio::test]
    async fn a_read_gets_the_bytes_it_was_given_and_then_stops_at_once() {
        let (gate, mut body, taken) = gated(100, 1_000_000);
        let read = gate.read(4096, SOON, take_all(&mut body)).await;
        assert_eq!((read, *taken.lock().unwrap()), (Err(Stop::Full), 4));
        let read = gate.read(2048, SOON, take_all(&mut body)).await;
        assert_eq!((read, *taken.lock().unwrap()), (Err(Stop::Full), 6));
        let read = gate.read(1_000_000, SOON, take_all(&mut body)).await;
        assert_eq!((read, *taken.lock().unwrap()), (Ok(()), 100));
    }

    #[tokio::test]
    async fn no_read_passes_the_limit_of_the_whole_form() {
        let (gate, mut body, taken) = gated(100, 10 * 1024);
        let read = gate.read(usize::MAX, SOON, take_all(&mut body)).await;
        assert_eq!((read, *taken.lock().unwrap()), (Err(Stop::Full), 10));
        gate.discard();
        take_all(&mut body).await;
        assert_eq!(*taken.lock().unwrap(), 11, "nor does a discarded rest");
    }

    #[tokio::test]
    async fn a_silent_sender_is_late() {
        let (gate, _body) = Gate::new(Body::empty(), 1024);
        let read = gate.read(1024, SOON, std::future::pending::<()>()).await;
        assert_eq!(read, Err(Stop::Late));
    }
}
