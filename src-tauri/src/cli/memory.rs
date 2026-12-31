//! Teto de memória do agente e de tudo que ele abre.
//!
//! No Windows, o processo da CLI entra num Job Object com limite de memória.
//! Os programas que o agente inicia (o app que ele acabou de criar, um `npm run dev`…)
//! herdam o job, então a soma de todos não passa do teto: quem tentar alocar além
//! recebe erro de falta de memória e cai sozinho, em vez de travar o computador.
//! Fechar o job (fim da execução ou Parar) encerra a árvore inteira.

use std::process::Child;

/// Teto padrão: esta fração da RAM física.
const DEFAULT_FRACTION: f64 = 0.5;
/// Teto mínimo, para a própria CLI conseguir rodar.
const MIN_LIMIT_MB: u64 = 1024;
const MB: u64 = 1024 * 1024;

/// `None` = automático (metade da RAM), `Some(0)` = sem limite, `Some(n)` = n MB.
pub fn limit_bytes(setting_mb: Option<u64>) -> Option<u64> {
    match setting_mb {
        Some(0) => None,
        Some(mb) => Some(mb.max(MIN_LIMIT_MB) * MB),
        None => total_ram().map(|t| ((t as f64 * DEFAULT_FRACTION) as u64).max(MIN_LIMIT_MB * MB)),
    }
}

/// Parte de cada execução quando `n` rodam ao mesmo tempo: a soma fica no teto configurado
/// (menos quando a parte ficaria abaixo do mínimo da CLI).
pub fn share(limit: u64, n: usize) -> u64 {
    (limit / n.max(1) as u64).max(MIN_LIMIT_MB * MB)
}

pub fn format_gb(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / (1024.0 * MB as f64))
}

#[cfg(windows)]
mod imp {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
        JOB_OBJECT_LIMIT_JOB_MEMORY, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
    };
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    /// Job Object do Windows. O handle fica como `isize` para o `Job` poder ir para o estado do Tauri.
    pub struct Job {
        handle: isize,
        pub limit: u64,
    }

    impl Job {
        fn h(&self) -> HANDLE {
            self.handle as HANDLE
        }

        /// Cria o job com o teto e põe `child` dentro dele.
        pub fn attach(child: &Child, limit: u64) -> Result<Job, String> {
            unsafe {
                let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if h.is_null() {
                    return Err(std::io::Error::last_os_error().to_string());
                }
                let job = Job { handle: h as isize, limit };
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_JOB_MEMORY
                    | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
                    | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
                info.JobMemoryLimit = limit as usize;
                let ok = SetInformationJobObject(
                    h,
                    JobObjectExtendedLimitInformation,
                    &info as *const _ as *const _,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                if ok == 0 {
                    return Err(std::io::Error::last_os_error().to_string());
                }
                if AssignProcessToJobObject(h, child.as_raw_handle() as HANDLE) == 0 {
                    return Err(std::io::Error::last_os_error().to_string());
                }
                Ok(job)
            }
        }

        /// Maior uso de memória somado do job até agora, em bytes.
        pub fn peak(&self) -> u64 {
            unsafe {
                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                let ok = QueryInformationJobObject(
                    self.h(),
                    JobObjectExtendedLimitInformation,
                    &mut info as *mut _ as *mut _,
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                    std::ptr::null_mut(),
                );
                if ok == 0 { 0 } else { info.PeakJobMemoryUsed as u64 }
            }
        }

        /// Encerra a CLI e todos os processos que ela abriu.
        pub fn terminate(&self) {
            unsafe {
                TerminateJobObject(self.h(), 1);
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // KILL_ON_JOB_CLOSE: o que sobrou rodando morre junto.
            unsafe {
                CloseHandle(self.h());
            }
        }
    }

    pub fn total_ram() -> Option<u64> {
        unsafe {
            let mut st: MEMORYSTATUSEX = std::mem::zeroed();
            st.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            (GlobalMemoryStatusEx(&mut st) != 0).then_some(st.ullTotalPhys)
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::process::Child;

    /// Fora do Windows ainda não há teto: o job não faz nada.
    pub struct Job {
        pub limit: u64,
    }

    impl Job {
        pub fn attach(_child: &Child, _limit: u64) -> Result<Job, String> {
            Err("limite de memória só existe no Windows por enquanto".into())
        }
        pub fn peak(&self) -> u64 {
            0
        }
        pub fn terminate(&self) {}
    }

    pub fn total_ram() -> Option<u64> {
        None
    }
}

pub use imp::Job;
use imp::total_ram;

/// Põe `child` sob o teto. Sem teto ou se o Windows recusar, segue sem job.
pub fn attach(child: &Child, limit: Option<u64>) -> Option<Job> {
    let limit = limit?;
    match Job::attach(child, limit) {
        Ok(job) => Some(job),
        Err(e) => {
            eprintln!("terra: não foi possível limitar a memória do agente: {e}");
            None
        }
    }
}

/// O job chegou perto do teto: provavelmente algo foi derrubado por falta de memória.
pub fn hit_limit(job: &Job) -> bool {
    job.peak() as f64 >= job.limit as f64 * 0.97
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_desliga_o_limite() {
        assert_eq!(limit_bytes(Some(0)), None);
    }

    #[test]
    fn limite_manual_tem_piso() {
        assert_eq!(limit_bytes(Some(4096)), Some(4096 * MB));
        assert_eq!(limit_bytes(Some(10)), Some(MIN_LIMIT_MB * MB));
    }

    #[cfg(windows)]
    #[test]
    fn automatico_usa_metade_da_ram() {
        let total = total_ram().unwrap();
        let l = limit_bytes(None).unwrap();
        assert!(l <= total && l >= MIN_LIMIT_MB * MB);
    }

    /// Um neto (powershell → powershell) tentando alocar 1,5 GB sob teto de 1 GB cai sozinho.
    #[cfg(windows)]
    #[test]
    fn neto_que_passa_do_teto_cai() {
        use std::process::{Command, Stdio};
        // O neto só nasce depois de 1 s, já dentro do job.
        let inner = "$ErrorActionPreference = ''Stop''; $a = [byte[]]::new(1500MB); exit 0";
        let outer = format!("Start-Sleep 1; powershell -NoProfile -Command '{inner}'; exit $LASTEXITCODE");
        let run = || {
            Command::new("powershell")
                .args(["-NoProfile", "-Command", &outer])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap()
        };
        // Sem job, a mesma alocação passa: a falha abaixo vem do teto.
        assert!(run().wait().unwrap().success(), "sem job a alocação deveria passar");

        let mut child = run();
        let job = attach(&child, limit_bytes(Some(1024))).expect("job");
        let status = child.wait().unwrap();
        assert!(!status.success(), "a alocação deveria falhar dentro do job");
        assert!(hit_limit(&job), "o aviso de limite atingido deveria aparecer");
    }
}
