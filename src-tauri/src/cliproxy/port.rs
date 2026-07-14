use std::io;
use std::net::{Ipv4Addr, SocketAddrV4, TcpListener};

#[derive(Debug)]
pub enum PortStatus {
    Available,
    InUse,
    CheckFailed(io::Error),
}

impl PartialEq for PortStatus {
    fn eq(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Self::Available, Self::Available)
                | (Self::InUse, Self::InUse)
                | (Self::CheckFailed(_), Self::CheckFailed(_))
        )
    }
}

/// Checks whether a loopback TCP port can be bound. This is a preflight hint,
/// not a reservation; the process launcher must still handle bind races.
pub fn check_local_port(port: u16) -> PortStatus {
    let address = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    match TcpListener::bind(address) {
        Ok(listener) => {
            drop(listener);
            PortStatus::Available
        }
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => PortStatus::InUse,
        Err(error) => PortStatus::CheckFailed(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_a_listener_on_loopback() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        assert_eq!(check_local_port(port), PortStatus::InUse);
    }

    #[test]
    fn reports_port_available_after_listener_is_dropped() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        assert_eq!(check_local_port(port), PortStatus::Available);
    }
}
