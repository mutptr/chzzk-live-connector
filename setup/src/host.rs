use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
};
use windows::Win32::Networking::WinSock::AF_INET;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};
use windows::core::PWSTR;
use windows_registry::CURRENT_USER;

const HOST_NAME: &str = "nliveconnector_1.0.0.0";
const CONNECTOR_EXE: &str = "chzzk-live-connector.exe";
const MANIFEST: &str = include_str!("../nliveconnector_1.0.0.0.json");
const BROWSERS: [&str; 3] = [
    r"Software\Google\Chrome\NativeMessagingHosts",
    r"Software\Microsoft\Edge\NativeMessagingHosts",
    r"Software\Naver\Whale\NativeMessagingHosts",
];
const PLUGOUT_PORT: u16 = 36528;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub type Result<T, E = Box<dyn std::error::Error + Send + Sync>> = std::result::Result<T, E>;

#[derive(Clone)]
pub struct Host {
    connector: PathBuf,
    manifest: String,
}

impl Host {
    pub fn locate() -> Self {
        let exe = std::env::current_exe().expect("current exe path");
        let dir = exe.parent().expect("exe directory");
        Self {
            connector: dir.join(CONNECTOR_EXE),
            manifest: dir
                .join(format!("{HOST_NAME}.json"))
                .to_string_lossy()
                .into_owned(),
        }
    }

    pub fn is_registered(&self) -> bool {
        Path::new(&self.manifest).is_file()
            && BROWSERS.iter().all(|base| {
                CURRENT_USER
                    .open(host_key(base))
                    .and_then(|key| key.get_string(""))
                    .is_ok_and(|path| path.eq_ignore_ascii_case(&self.manifest))
            })
    }

    pub fn is_server_running() -> bool {
        TcpStream::connect_timeout(&plugout_address(), Duration::from_millis(200)).is_ok()
    }

    pub fn enable(&self) -> Result<()> {
        if !self.connector.is_file() {
            return Err(format!("{CONNECTOR_EXE}가 같은 폴더에 없음").into());
        }
        std::fs::write(&self.manifest, MANIFEST)?;
        for base in BROWSERS {
            CURRENT_USER
                .create(host_key(base))?
                .set_string("", &self.manifest)?;
        }
        if !Self::is_server_running() {
            self.start_server()?;
        }
        Ok(())
    }

    pub fn disable(&self) -> Result<()> {
        for base in BROWSERS {
            let key = host_key(base);
            if CURRENT_USER.open(&key).is_ok() {
                CURRENT_USER.remove_tree(&key)?;
            }
        }
        match std::fs::remove_file(&self.manifest) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
        stop_server()
    }

    fn start_server(&self) -> Result<()> {
        let mut child = Command::new(&self.connector)
            .current_dir(self.connector.parent().expect("connector directory"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        for _ in 0..40 {
            if Self::is_server_running() {
                return Ok(());
            }
            if let Some(status) = child.try_wait()? {
                return Err(format!(
                    "커넥터가 바로 종료됨 ({status}). 포트 {PLUGOUT_PORT} 사용 중인지 확인"
                )
                .into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Err("커넥터 서버 시작 시간 초과".into())
    }
}

fn host_key(base: &str) -> String {
    format!(r"{base}\{HOST_NAME}")
}

fn plugout_address() -> SocketAddr {
    (Ipv4Addr::LOCALHOST, PLUGOUT_PORT).into()
}

fn stop_server() -> Result<()> {
    let Some(pid) = listener_pid(PLUGOUT_PORT)? else {
        return Ok(());
    };
    let process = OwnedHandle(unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE,
            false,
            pid,
        )?
    });
    let image = process_image(&process)?;
    let is_connector = Path::new(&image)
        .file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(CONNECTOR_EXE));
    if !is_connector {
        return Err(format!("포트 {PLUGOUT_PORT}를 다른 프로그램이 사용 중: {image}").into());
    }
    unsafe {
        TerminateProcess(process.0, 0)?;
        WaitForSingleObject(process.0, 3000);
    }
    Ok(())
}

fn listener_pid(port: u16) -> Result<Option<u32>> {
    let mut size = 0u32;
    unsafe {
        GetExtendedTcpTable(
            None,
            &mut size,
            false,
            AF_INET.0.into(),
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    let mut buffer = vec![0u32; (size as usize).div_ceil(size_of::<u32>())];
    let status = unsafe {
        GetExtendedTcpTable(
            Some(buffer.as_mut_ptr().cast()),
            &mut size,
            false,
            AF_INET.0.into(),
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if status != 0 {
        return Err(std::io::Error::from_raw_os_error(status as i32).into());
    }
    let table = buffer.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>();
    let rows: &[MIB_TCPROW_OWNER_PID] = unsafe {
        std::slice::from_raw_parts((*table).table.as_ptr(), (*table).dwNumEntries as usize)
    };
    Ok(rows
        .iter()
        .find(|row| u16::from_be(row.dwLocalPort as u16) == port)
        .map(|row| row.dwOwningPid))
}

fn process_image(process: &OwnedHandle) -> Result<String> {
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )?
    };
    Ok(String::from_utf16_lossy(&buffer[..len as usize]))
}

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
