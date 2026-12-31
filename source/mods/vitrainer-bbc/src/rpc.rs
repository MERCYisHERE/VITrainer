//! Own only the optional Discord companion launched by VITrainer. The game's
//! native telemetry script owns all settings; the worker performs file/process IO off the game thread.
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path,PathBuf};
use std::sync::{Mutex,atomic::{AtomicBool,AtomicI32,Ordering}};
use std::os::windows::process::CommandExt;
use std::os::windows::io::AsRawHandle;
use std::process::{Child, Command, Stdio};
use std::thread::{self,JoinHandle};
use std::time::{Duration,SystemTime};
use windows_sys::Win32::Foundation::{CloseHandle,HANDLE,INVALID_HANDLE_VALUE,WAIT_OBJECT_0,WAIT_ABANDONED};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot,Process32FirstW,Process32NextW,PROCESSENTRY32W,TH32CS_SNAPPROCESS};
use windows_sys::Win32::System::JobObjects::{CreateJobObjectW,SetInformationJobObject,AssignProcessToJobObject,JOBOBJECT_EXTENDED_LIMIT_INFORMATION,JobObjectExtendedLimitInformation,JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA,GetModuleFileNameW};
use windows_sys::Win32::System::Threading::{CreateMutexW,ReleaseMutex,WaitForSingleObject,CREATE_NO_WINDOW};

static STOP: AtomicBool=AtomicBool::new(false);
static STATUS: AtomicI32=AtomicI32::new(0); // Off, Running, External, Error
static WORKER: Mutex<Option<JoinHandle<()>>>=Mutex::new(None);

fn wide(s:&std::ffi::OsStr)->Vec<u16>{s.encode_wide().chain(Some(0)).collect()}
pub(super) fn root()->Option<PathBuf>{
    let module=unsafe{GetModuleHandleA(c"vise_core.dll".as_ptr().cast())};
    if module.is_null(){return None;}
    let mut buf=[0u16;32768];
    let n=unsafe{GetModuleFileNameW(module,buf.as_mut_ptr(),buf.len() as u32)} as usize;
    if n==0||n>=buf.len(){return None;}
    PathBuf::from(std::ffi::OsString::from_wide(&buf[..n])).parent().map(Path::to_path_buf)
}
fn external_running()->bool{
    let snap=unsafe{CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS,0)};
    if snap==INVALID_HANDLE_VALUE {return true;} // avoid a duplicate when enumeration is unavailable
    let mut entry:PROCESSENTRY32W=unsafe{std::mem::zeroed()};
    entry.dwSize=std::mem::size_of::<PROCESSENTRY32W>() as u32;
    let mut ok=unsafe{Process32FirstW(snap,&mut entry)};
    let mut found=false;
    while ok!=0 {
        let end=entry.szExeFile.iter().position(|&x|x==0).unwrap_or(entry.szExeFile.len());
        if String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case("gta6_rpc.exe"){found=true;break;}
        ok=unsafe{Process32NextW(snap,&mut entry)};
    }
    unsafe{CloseHandle(snap)};
    found
}
fn configure(dir:&Path, snapshot:&Path)->Result<(),String>{
    let file=dir.join("config.json");
    let mut cfg:serde_json::Value=serde_json::from_slice(&std::fs::read(&file).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    cfg["paths"]["vise_json"]=serde_json::Value::String(snapshot.to_string_lossy().into_owned());
    cfg["prefer_ingame_menu_toggles"]=true.into();
    cfg["display"]["enabled"]=true.into();
    // The actual host executable can have a different name on every translation layer.
    if let Ok(exe) = bbc_mods::start::current_exe() {
        if let Some(name) = exe.file_name().and_then(|name| name.to_str()) {
            if let Some(names) = cfg["process_names"].as_array_mut() {
                if !names.iter().any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(name))) {
                    names.push(name.into());
                }
            }
        }
    }
    if let Some(data) = ["LARP_DATA_DIR", "SUSPECT_NATIVE_DATA_DIR", "SUSPECT_DATA_DIR"].into_iter().find_map(std::env::var_os) {
        if Path::new(&data).is_dir() {
            cfg["paths"]["larp_data_dir"] = data.to_string_lossy().into_owned().into();
        }
    }
    let tmp=file.with_extension("vitrainer.tmp");
    std::fs::write(&tmp,serde_json::to_vec_pretty(&cfg).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    std::fs::rename(tmp,file).map_err(|e|e.to_string())
}
struct OwnedRpc {
    job: HANDLE,
    process: Child,
}
impl OwnedRpc {
    fn alive(&mut self) -> bool { matches!(self.process.try_wait(), Ok(None)) }
}
impl Drop for OwnedRpc {
    fn drop(&mut self) {
        if !self.job.is_null() { unsafe { CloseHandle(self.job); } }
        // Also works on runners that disallow our nested process job.
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
fn launch_owned(dir: &Path) -> Result<OwnedRpc,String> {
    let exe = dir.join("gta6_rpc.exe");
    if !exe.is_file() { return Err("Discord RPC executable missing".into()); }
    let output = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("VITrainer-DiscordRPC.log"))
        .map_err(|e| format!("RPC log: {e}"))?;
    let errors = output.try_clone().map_err(|e| e.to_string())?;
    let mut command = Command::new(&exe);
    command.current_dir(dir).creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null()).stdout(Stdio::from(output)).stderr(Stdio::from(errors));
    let child = command.spawn().map_err(|e| format!("RPC process: {e}"))?;
    let mut job = unsafe { CreateJobObjectW(std::ptr::null(),std::ptr::null()) };
    if !job.is_null() {
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if unsafe { SetInformationJobObject(job, JobObjectExtendedLimitInformation,
            (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(), std::mem::size_of_val(&limits) as u32) } == 0
            || unsafe { AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE) } == 0 {
            tracing::warn!("Discord RPC: runner disallows a nested job; using the owned child process");
            unsafe { CloseHandle(job); }
            job = std::ptr::null_mut();
        }
    }
    Ok(OwnedRpc { job, process: child })
}
fn try_start(dir:&Path,snapshot:&Path)->Option<OwnedRpc>{
    let name=wide(std::ffi::OsStr::new("Local\\VITrainer-Discord-RPC-Launch"));
    let mutex=unsafe{CreateMutexW(std::ptr::null(),0,name.as_ptr())};
    if mutex.is_null(){STATUS.store(3,Ordering::Release);return None;}
    let wait=unsafe{WaitForSingleObject(mutex,1000)};
    if wait!=WAIT_OBJECT_0 && wait!=WAIT_ABANDONED{unsafe{CloseHandle(mutex)};return None;}
    let result=if external_running(){
        STATUS.store(2,Ordering::Release);
        None
    }else{
        match configure(dir,snapshot).and_then(|_|launch_owned(dir)){
            Ok(child)=>{STATUS.store(1,Ordering::Release);tracing::info!("Discord RPC companion started");Some(child)}
            Err(err)=>{STATUS.store(3,Ordering::Release);tracing::warn!("Discord RPC: {err}");None}
        }
    };
    unsafe{ReleaseMutex(mutex);CloseHandle(mutex);}
    result
}
fn run(root:PathBuf){
    let snapshot=root.join("scripts/.data/discord_rpc.json");
    let dir=root.join("tools/discord-rpc");
    let started=SystemTime::now();
    tracing::info!("Discord RPC: watching {}", snapshot.display());
    let mut prior_status = -1;
    let mut modified=None;
    let mut desired=false;
    let mut child:Option<OwnedRpc>=None;
    let mut next_start=std::time::Instant::now();
    while !STOP.load(Ordering::Acquire){
        let stamp=std::fs::metadata(&snapshot).and_then(|m|m.modified()).ok();
        if stamp!=modified {
            if stamp.is_some_and(|t| t >= started || started.duration_since(t).is_ok_and(|age| age < Duration::from_secs(15))) {
                if let Ok(data)=std::fs::read(&snapshot) {
                    if let Ok(json)=serde_json::from_slice::<serde_json::Value>(&data) {
                        modified=stamp;
                        desired=json.get("cfg_enabled").and_then(|v|v.as_bool())==Some(true) &&
                            json.get("live").and_then(|v|v.get("active")).and_then(|v|v.as_bool())==Some(true);
                    }
                }
            } else { desired=false; modified=stamp; }
        }
        if !desired{child.take();STATUS.store(0,Ordering::Release);}
        else{
            if child.as_mut().is_some_and(|p|!p.alive()){child.take();STATUS.store(3,Ordering::Release);}
            if child.is_none()&&std::time::Instant::now()>=next_start{
                next_start=std::time::Instant::now()+Duration::from_secs(5);
                child=try_start(&dir,&snapshot);
            }
        }
        let status = STATUS.load(Ordering::Acquire);
        if status != prior_status {
            prior_status = status;
            let label = match status {
                1 => "Companion running",
                2 => "External companion detected",
                3 => "Companion failed; check VITrainer-DiscordRPC.log",
                _ if modified.is_none() => "Waiting for game telemetry",
                _ => "Off or game not active",
            };
            tracing::info!("Discord RPC: {label}");
            let _ = std::fs::write(dir.join("VITrainer-DiscordRPC.status"), label);
        }
        for _ in 0..8{if STOP.load(Ordering::Acquire){break;}thread::sleep(Duration::from_millis(125));}
    }
}
pub fn start(){
    if let Some(root)=root(){
        if let Ok(mut slot)=WORKER.lock(){
            if slot.is_none(){STOP.store(false,Ordering::Release);*slot=thread::Builder::new().name("VITrainer-Discord-RPC".into()).spawn(move||run(root)).ok();}
        }
    }
}
pub fn stop(){
    STOP.store(true,Ordering::Release);
    if let Ok(mut slot)=WORKER.lock(){if let Some(worker)=slot.take(){let _=worker.join();}}
}
#[unsafe(no_mangle)]
pub extern "C" fn vitrainer_rpc_status()->i32{STATUS.load(Ordering::Acquire)}

