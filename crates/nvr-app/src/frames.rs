//! Buzón de "último cuadro" entre un hilo de sesión y la interfaz (research R6).

use std::sync::{Arc, Mutex};

use nvr_domain::ports::Frame;

/// Buzón de un solo cuadro: publicar sobre uno no consumido lo reemplaza.
#[derive(Clone, Default)]
pub struct FrameMailbox {
    slot: Arc<Mutex<Option<Frame>>>,
}

impl FrameMailbox {
    /// Publica un cuadro sin esperar a la interfaz; devuelve `true` si reemplazó a uno no consumido.
    pub fn publish(&self, frame: Frame) -> bool {
        self.slot.lock().unwrap().replace(frame).is_some()
    }

    pub fn take(&self) -> Option<Frame> {
        self.slot.lock().unwrap().take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(shade: u8) -> Frame {
        Frame {
            width: 1,
            height: 1,
            rgba: vec![shade; 4],
        }
    }

    #[test]
    fn the_mailbox_delivers_only_the_last_published_frame() {
        let mailbox = FrameMailbox::default();

        mailbox.publish(frame(1));
        mailbox.publish(frame(2));

        assert_eq!(mailbox.take(), Some(frame(2)));
    }

    #[test]
    fn after_taking_the_frame_the_mailbox_is_empty_until_the_next_one() {
        let mailbox = FrameMailbox::default();
        mailbox.publish(frame(1));
        assert_eq!(mailbox.take(), Some(frame(1)));

        assert_eq!(mailbox.take(), None);
        mailbox.publish(frame(2));
        assert_eq!(mailbox.take(), Some(frame(2)));
    }

    #[test]
    fn publishing_over_an_unconsumed_frame_replaces_it_without_blocking() {
        let mailbox = FrameMailbox::default();

        let replaced: Vec<bool> = (1..=3).map(|shade| mailbox.publish(frame(shade))).collect();

        assert_eq!(replaced, vec![false, true, true]);
        assert_eq!(mailbox.take(), Some(frame(3)));
        assert!(
            !mailbox.publish(frame(4)),
            "tras consumir no hay nada que reemplazar"
        );
    }
}
