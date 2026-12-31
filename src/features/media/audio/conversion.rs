use crate::language_api::HostValue;

use crate::features::media::audio::{AudioCommand, AudioResponse};

pub(crate) fn command(function: &str, arguments: &[HostValue]) -> Result<AudioCommand, String> {
    let command = match function {
        "carregar_som" | "carregar_musica" => AudioCommand::Load {
            path: string_argument(arguments, 0)?,
            cache_by_path: function == "carregar_som",
        },
        "liberar_som" => AudioCommand::Release {
            handle: integer_argument(arguments, 0)?,
        },
        "reproduzir_som" => AudioCommand::Play {
            handle: integer_argument(arguments, 0)?,
            repeat: logical_argument(arguments, 1)?,
        },
        "pausar_som" => AudioCommand::Pause {
            handle: integer_argument(arguments, 0)?,
        },
        "continuar_som" => AudioCommand::Resume {
            handle: integer_argument(arguments, 0)?,
        },
        "som_tocando" => AudioCommand::IsPlaying {
            handle: integer_argument(arguments, 0)?,
        },
        "musica_pausada" => AudioCommand::IsPaused {
            handle: integer_argument(arguments, 0)?,
        },
        "interromper_som" => AudioCommand::Stop {
            handle: integer_argument(arguments, 0)?,
        },
        "obter_tamanho_musica" => AudioCommand::Duration {
            handle: integer_argument(arguments, 0)?,
        },
        "obter_posicao_atual_musica" => AudioCommand::Position {
            handle: integer_argument(arguments, 0)?,
        },
        "definir_posicao_atual_musica" => AudioCommand::Seek {
            handle: integer_argument(arguments, 0)?,
            milliseconds: integer_argument(arguments, 1)?,
        },
        "definir_volume_reproducao" => AudioCommand::SetPlaybackVolume {
            handle: integer_argument(arguments, 0)?,
            percent: integer_argument(arguments, 1)?,
        },
        "definir_volume" => AudioCommand::SetMasterVolume {
            percent: integer_argument(arguments, 0)?,
        },
        "obter_volume" => AudioCommand::GetMasterVolume,
        "obter_volume_reproducao" => AudioCommand::GetPlaybackVolume {
            handle: integer_argument(arguments, 0)?,
        },
        _ => return Err(format!("função de áudio desconhecida: {function}")),
    };
    Ok(command)
}

pub(crate) fn response(response: AudioResponse) -> HostValue {
    match response {
        AudioResponse::Unit => HostValue::Null,
        AudioResponse::Handle(handle) | AudioResponse::Integer(handle) => {
            HostValue::Integer(handle)
        }
        AudioResponse::Logical(value) => HostValue::Logical(value),
    }
}

fn integer_argument(arguments: &[HostValue], index: usize) -> Result<i64, String> {
    match arguments.get(index) {
        Some(HostValue::Integer(value)) => Ok(*value),
        _ => Err(format!("argumento {} deve ser inteiro", index + 1)),
    }
}

fn logical_argument(arguments: &[HostValue], index: usize) -> Result<bool, String> {
    match arguments.get(index) {
        Some(HostValue::Logical(value)) => Ok(*value),
        _ => Err(format!("argumento {} deve ser lógico", index + 1)),
    }
}

fn string_argument(arguments: &[HostValue], index: usize) -> Result<String, String> {
    match arguments.get(index) {
        Some(HostValue::String(value)) => Ok(value.clone()),
        _ => Err(format!(
            "argumento {} deve ser cadeia de caracteres",
            index + 1
        )),
    }
}
