mod files;
mod io;
mod protocol;
mod worker;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod language_conformance;

#[cfg(test)]
use potoo_calango_interpreter as calango;
#[cfg(test)]
use potoo_portugol_interpreter as portugol;
#[cfg(test)]
use potoo_potigol_interpreter as potigol;
#[cfg(test)]
use potoo_visualg_interpreter as visualg;

pub(crate) use files::{open_regular_read, open_regular_write};
pub(crate) use io::WorkerIo;
pub(crate) use protocol::{
    ControlAction, DebugPauseReason, DebugSourceExcerpt, DebuggerSnapshot, DiagnosticKind,
    ExecutionDiagnostic, ExecutionEvent, HostRequest, InputPrompt, MAX_FILE_BYTES, RunningProgram,
    STOP_SENTINEL,
};
#[cfg(test)]
pub(crate) use worker::start;
pub(crate) use worker::start_shared;

pub(crate) use crate::language_api::HostValue;
