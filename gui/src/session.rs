//! Pure session lifecycle logic. Integrate with the GUI event adapter before release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session { Disconnected, Connecting, Ready, Busy, Error }
impl Session {
    pub fn connect(self) -> Self { match self { Self::Disconnected | Self::Error => Self::Connecting, other => other } }
    pub fn connected(self) -> Self { match self { Self::Connecting => Self::Ready, other => other } }
    pub fn submit(self) -> Self { match self { Self::Ready => Self::Busy, other => other } }
    pub fn complete(self) -> Self { match self { Self::Busy => Self::Ready, other => other } }
    pub fn fail(self) -> Self { match self { Self::Disconnected => Self::Disconnected, _ => Self::Error } }
    pub fn disconnect(self) -> Self { Self::Disconnected }
    pub fn label(self) -> &'static str { match self { Self::Disconnected => "Offline", Self::Connecting => "Connecting", Self::Ready => "Connected", Self::Busy => "Busy", Self::Error => "Error" } }
    pub fn can_submit(self) -> bool { self == Self::Ready }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn labels_are_distinct(){let labels=[Session::Disconnected.label(),Session::Connecting.label(),Session::Ready.label(),Session::Busy.label(),Session::Error.label()];for (i,a) in labels.iter().enumerate(){assert!(!labels[..i].contains(a));}}
    #[test] fn normal_turn() {
        let s=Session::Disconnected.connect().connected();
        assert!(s.can_submit());
        assert!(!s.submit().can_submit());
        assert!(s.submit().complete().can_submit());
    }
    #[test] fn disconnected_cannot_send() {
        assert_eq!(Session::Disconnected.submit(), Session::Disconnected);
        assert_eq!(Session::Connecting.submit(), Session::Connecting);
    }
    #[test] fn duplicate_ready_does_not_unlock_busy_turn() { assert_eq!(Session::Busy.connected(), Session::Busy); assert_eq!(Session::Disconnected.connected(), Session::Disconnected); }
    #[test] fn duplicate_connect_is_idempotent(){assert_eq!(Session::Connecting.connect(),Session::Connecting);assert_eq!(Session::Ready.connect(),Session::Ready);assert_eq!(Session::Busy.connect(),Session::Busy);}
    #[test] fn error_can_retry_connection(){assert_eq!(Session::Error.connect(),Session::Connecting);assert_eq!(Session::Busy.fail(),Session::Error);}
    #[test] fn completion_cannot_promote_disconnected_or_connecting(){assert_eq!(Session::Disconnected.complete(),Session::Disconnected);assert_eq!(Session::Connecting.complete(),Session::Connecting);}
    #[test] fn disconnect_during_turn() {
        assert_eq!(Session::Busy.disconnect(), Session::Disconnected);
    }
}
