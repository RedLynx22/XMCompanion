//! Sony MDR control-channel transport over the WinSock Bluetooth RFCOMM stack.
//!
//! Windows only exposes RFCOMM services that appear in its SDP cache, and the
//! Sony control service (`96CC203E-…`) is deliberately not advertised there, so
//! `BluetoothDevice::GetRfcommServicesAsync()` never lists it and WinRT cannot
//! name it either (`0x80070002`). Addressing the service directly through the
//! WinSock Bluetooth transport (`AF_BTH`, protocol `BTPROTO_RFCOMM`) is the path
//! that works, and is what the reference implementations use.

use async_trait::async_trait;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use thiserror::Error;
use windows::core::GUID;
use windows::Win32::Networking::WinSock::{
    closesocket, connect, ioctlsocket, recv, send, socket, WSACleanup, WSAGetLastError, WSAStartup,
    FIONBIO, SEND_RECV_FLAGS, SOCKADDR, SOCKET, WINSOCK_SOCKET_TYPE, WSADATA,
};
use xmcompanion_core::transport::{Transport, TransportError};

#[derive(Error, Debug)]
pub enum WinSockError {
    #[error("WinSock socket() failed (WSA error {0})")]
    SocketFailed(i32),
    #[error("Connect to the Sony control channel failed (WSA error {0})")]
    ConnectFailed(i32),
    #[error("Socket is closed")]
    Closed,
}

/// MDR v1 control service (WH-1000XM3 / XM4): the service the headset answers on.
pub const SONY_CONTROL_SERVICE_V1: GUID = GUID::from_u128(0x96cc203e_5068_46ad_b32d_e316f5e069ba);
/// MDR v2 control service (WH-1000XM5 / WF-1000XM5).
pub const SONY_CONTROL_SERVICE_V2: GUID = GUID::from_u128(0x956c7b26_d49a_4ba8_b03f_b17d393cb6e2);

const AF_BTH: i32 = 32;
const BTPROTO_RFCOMM: i32 = 3;
/// WSAEWOULDBLOCK: a non-blocking read found nothing pending.
const WSAEWOULDBLOCK: i32 = 10035;

/// Last WinSock error as a plain integer, for diagnostics and control flow.
fn wsa_last_error() -> i32 {
    unsafe { WSAGetLastError().0 as i32 }
}

/// SOCKADDR_BTH is packed and 30 bytes long:
/// `family(2) | bluetooth address(8) | service class id(16) | port(4)`.
#[repr(C, align(8))]
struct SockAddrBth {
    family: u16,
    address: [u8; 8],
    service: [u8; 16],
    port: [u8; 4],
}

impl SockAddrBth {
    fn new(mac_address: u64, service: &GUID) -> Self {
        Self {
            family: AF_BTH as u16,
            address: mac_address.to_le_bytes(),
            service: guid_bytes(service),
            port: [0; 4],
        }
    }

    fn as_sockaddr(&self) -> *const SOCKADDR {
        (self as *const SockAddrBth).cast::<SOCKADDR>()
    }
}

/// GUID in the byte order WinSock expects (data1/2/3 little-endian, data4 as-is),
/// which is the same order as `System.Guid::ToByteArray()`.
fn guid_bytes(guid: &GUID) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&guid.data1.to_le_bytes());
    out[4..6].copy_from_slice(&guid.data2.to_le_bytes());
    out[6..8].copy_from_slice(&guid.data3.to_le_bytes());
    out[8..16].copy_from_slice(&guid.data4);
    out
}

fn winsock_startup() -> Result<(), WinSockError> {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.load(Ordering::SeqCst) {
        return Ok(());
    }
    let rc = unsafe {
        let mut data: WSADATA = std::mem::zeroed();
        WSAStartup(0x0202, &mut data)
    };
    if rc == 0 {
        STARTED.store(true, Ordering::SeqCst);
        Ok(())
    } else {
        Err(WinSockError::SocketFailed(rc))
    }
}

/// Release WinSock for the whole process (call once on shutdown).
pub fn winsock_cleanup() {
    unsafe {
        let _ = WSACleanup();
    }
}

/// Blocking WinSock socket connected to a Sony headphone control service.
///
/// The raw socket handle is safe to use from several threads (one reader, one
/// writer), which is how the app drives the MDR session.
pub struct SonyControlSocket {
    fd: SOCKET,
    mac_address: u64,
    service: GUID,
    open: AtomicBool,
}

unsafe impl Send for SonyControlSocket {}
unsafe impl Sync for SonyControlSocket {}

impl SonyControlSocket {
    /// Open the RFCOMM control channel of `mac_address` for the given service UUID.
    pub fn connect(mac_address: u64, service: GUID) -> Result<Self, WinSockError> {
        winsock_startup()?;

        let fd = unsafe { socket(AF_BTH, WINSOCK_SOCKET_TYPE(1), BTPROTO_RFCOMM) }
            .map_err(|_| WinSockError::SocketFailed(wsa_last_error()))?;

        let addr = SockAddrBth::new(mac_address, &service);
        let rc = unsafe {
            connect(
                fd,
                addr.as_sockaddr(),
                std::mem::size_of::<SockAddrBth>() as i32,
            )
        };
        if rc != 0 {
            let err = wsa_last_error();
            unsafe {
                let _ = closesocket(fd);
            }
            return Err(WinSockError::ConnectFailed(err));
        }

        // Non-blocking receive: the reader thread polls so it can observe the
        // stop flag instead of blocking forever on a silent channel.
        let mut nonblocking: u32 = 1;
        unsafe {
            let _ = ioctlsocket(fd, FIONBIO, &mut nonblocking);
        }

        Ok(Self {
            fd,
            mac_address,
            service,
            open: AtomicBool::new(true),
        })
    }

    pub fn mac_address(&self) -> u64 {
        self.mac_address
    }

    pub fn service(&self) -> GUID {
        self.service
    }

    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::SeqCst)
    }

    /// Send every byte of `data`; returns the number of bytes accepted.
    pub fn send(&self, data: &[u8]) -> Result<usize, WinSockError> {
        if !self.is_open() {
            return Err(WinSockError::Closed);
        }
        let mut sent = 0usize;
        while sent < data.len() {
            let n = unsafe { send(self.fd, &data[sent..], SEND_RECV_FLAGS(0)) };
            if n <= 0 {
                if sent > 0 {
                    return Ok(sent);
                }
                return Err(WinSockError::Closed);
            }
            sent += n as usize;
        }
        Ok(sent)
    }

    /// Non-blocking read. Returns `Ok(0)` when no data is pending right now.
    pub fn try_receive(&self, buf: &mut [u8]) -> Result<usize, WinSockError> {
        if !self.is_open() {
            return Err(WinSockError::Closed);
        }
        let n = unsafe { recv(self.fd, buf, SEND_RECV_FLAGS(0)) };
        if n > 0 {
            return Ok(n as usize);
        }
        if n == 0 {
            return Err(WinSockError::Closed);
        }
        let err = wsa_last_error();
        if err == WSAEWOULDBLOCK {
            Ok(0)
        } else {
            Err(WinSockError::Closed)
        }
    }

    pub fn close(&self) {
        if self.open.swap(false, Ordering::SeqCst) {
            unsafe {
                let _ = closesocket(self.fd);
            }
        }
    }
}

impl Drop for SonyControlSocket {
    fn drop(&mut self) {
        self.close();
    }
}

/// Handle to an open control channel, shared between the reader thread and the
/// command senders.
pub type ControlChannel = Arc<SonyControlSocket>;

/// Open the MDR control channel, trying the v1 service first and then v2
/// (reversed when the model is known to speak v2).
pub fn open_control_channel(
    mac_address: u64,
    prefer_v2: bool,
) -> Result<ControlChannel, WinSockError> {
    let (first, second) = if prefer_v2 {
        (SONY_CONTROL_SERVICE_V2, SONY_CONTROL_SERVICE_V1)
    } else {
        (SONY_CONTROL_SERVICE_V1, SONY_CONTROL_SERVICE_V2)
    };

    match SonyControlSocket::connect(mac_address, first) {
        Ok(socket) => Ok(Arc::new(socket)),
        Err(first_err) => SonyControlSocket::connect(mac_address, second)
            .map(Arc::new)
            .map_err(|_| first_err),
    }
}

/// `Transport` adapter so the core state machine and tests keep working with the
/// real socket. Blocking WinSock calls run on the blocking pool.
pub struct WinSockRfcommTransport {
    device_name: String,
    channel: Option<ControlChannel>,
}

impl WinSockRfcommTransport {
    pub fn new(device_name: impl Into<String>) -> Self {
        Self {
            device_name: device_name.into(),
            channel: None,
        }
    }

    pub fn channel(&self) -> Option<ControlChannel> {
        self.channel.clone()
    }

    pub fn attach(&mut self, channel: ControlChannel) {
        self.channel = Some(channel);
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }
}

#[async_trait]
impl Transport for WinSockRfcommTransport {
    async fn send(&mut self, data: &[u8]) -> Result<(), TransportError> {
        let channel = self.channel.clone().ok_or(TransportError::NotConnected)?;
        let payload = data.to_vec();
        tokio::task::spawn_blocking(move || channel.send(&payload))
            .await
            .map_err(|e| TransportError::Io(e.to_string()))?
            .map_err(|e| TransportError::Io(e.to_string()))?;
        Ok(())
    }

    async fn receive(&mut self, buf: &mut [u8]) -> Result<usize, TransportError> {
        let channel = self.channel.clone().ok_or(TransportError::NotConnected)?;
        let size = buf.len();
        let (read, buffer) = tokio::task::spawn_blocking(move || {
            let mut buffer = vec![0u8; size];
            let mut read = 0usize;
            for _ in 0..50 {
                match channel.try_receive(&mut buffer) {
                    Ok(0) => std::thread::sleep(std::time::Duration::from_millis(20)),
                    Ok(n) => {
                        read = n;
                        break;
                    }
                    Err(e) => return Err(e),
                }
            }
            Ok((read, buffer))
        })
        .await
        .map_err(|e| TransportError::Io(e.to_string()))?
        .map_err(|e| TransportError::Io(e.to_string()))?;

        let len = read.min(buf.len());
        buf[..len].copy_from_slice(&buffer[..len]);
        Ok(len)
    }

    fn is_connected(&self) -> bool {
        self.channel.as_ref().map(|c| c.is_open()).unwrap_or(false)
    }

    async fn disconnect(&mut self) -> Result<(), TransportError> {
        if let Some(channel) = self.channel.take() {
            channel.close();
        }
        Ok(())
    }
}
